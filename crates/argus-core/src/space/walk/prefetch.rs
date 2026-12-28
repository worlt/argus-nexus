//! Read ahead on the existing DFS stack. Only the scanner commits entries:
//! the first hard link, budget cutoff and previews keep their traversal order.
use super::{Entry, HANDLE, Index, Path, PathBuf, Result, background, code, entries};
use crate::util::OwnedHandle;
use std::{
    collections::HashMap,
    os::windows::io::AsRawHandle,
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError},
    thread::{self, JoinHandle},
    time::Duration,
};
use windows::Win32::{
    Foundation::ERROR_NO_TOKEN,
    Security::TOKEN_IMPERSONATE,
    System::{
        IO::CancelSynchronousIo,
        Threading::{GetCurrentThread, OpenThreadToken, SetThreadToken},
    },
};

const BATCH: usize = 128;
const LOOKAHEAD: usize = 12;
const MAX_READERS: usize = 4;
const MIN_SIBLINGS: usize = 7;

struct Batch {
    entries: Vec<Entry>,
    end: Option<Result<()>>,
}
struct Task {
    path: PathBuf,
    reply: SyncSender<Batch>,
}
struct Worker {
    send: SyncSender<Task>,
    thread: JoinHandle<()>,
}

impl Worker {
    fn start() -> Option<Self> {
        // A thread created by an impersonating host would otherwise use the
        // host's process token. Never read a path if the token cannot follow.
        let mut handle = HANDLE::default();
        let token = match unsafe {
            OpenThreadToken(GetCurrentThread(), TOKEN_IMPERSONATE, true, &mut handle)
        }
        .map_err(code)
        {
            Ok(()) => Some(OwnedHandle(handle)),
            Err(e) if e == ERROR_NO_TOKEN.0 => None,
            Err(_) => return None,
        };
        // No queued jobs behind a reader blocked on a later sibling's reply.
        let (send, tasks) = mpsc::sync_channel::<Task>(0);
        let thread = thread::Builder::new()
            .name("space-reader".into())
            .spawn(move || {
                if let Some(token) = token
                    && unsafe { SetThreadToken(None, Some(token.0)) }.is_err()
                {
                    return;
                }
                background();
                let mut buffer = vec![0u64; 8192];
                for task in tasks {
                    let mut batch = Vec::new();
                    let status = entries(&task.path, &mut buffer, |entry| {
                        if batch.len() == BATCH {
                            task.reply
                                .send(Batch {
                                    entries: std::mem::take(&mut batch),
                                    end: None,
                                })
                                .map_err(|_| 995u32)?;
                        }
                        batch.push(entry);
                        Ok(())
                    });
                    let _ = task.reply.send(Batch {
                        entries: batch,
                        end: Some(status),
                    });
                }
            })
            .ok()?;
        Some(Self { send, thread })
    }
}

#[derive(Default)]
pub(super) struct Readers {
    started: bool,
    workers: Vec<Worker>,
    pending: HashMap<u32, Receiver<Batch>>,
}

impl Readers {
    pub(super) fn schedule(&mut self, current: u32, dirs: &[(u32, u64)], index: &Index) {
        // A newly discovered subtree takes priority over the next sibling.
        // Only start reading ahead once we know we are staying on this level.
        let parent = index.nodes[current as usize].parent;
        let siblings = dirs
            .iter()
            .rev()
            .take_while(|(id, _)| index.nodes[*id as usize].parent == parent);
        if !self.started && siblings.clone().nth(MIN_SIBLINGS - 1).is_some() {
            self.started = true;
            let count = thread::available_parallelism().map_or(1, usize::from);
            self.workers = (0..count.saturating_sub(1).min(MAX_READERS))
                .filter_map(|_| Worker::start())
                .collect();
        }
        if self.workers.is_empty() {
            return;
        }
        for &(node, _) in siblings.take(self.workers.len()) {
            if self.pending.len() == LOOKAHEAD {
                break;
            }
            if self.pending.contains_key(&node) {
                continue;
            }
            let (reply, rx) = mpsc::sync_channel(1);
            let mut task = Task {
                path: index.path(node),
                reply,
            };
            let mut idle = self.workers.iter();
            loop {
                let Some(worker) = idle.next() else { return };
                match worker.send.try_send(task) {
                    Ok(()) => {
                        self.pending.insert(node, rx);
                        break;
                    }
                    Err(TrySendError::Full(t) | TrySendError::Disconnected(t)) => task = t,
                }
            }
        }
    }

    pub(super) fn visit(
        &mut self,
        node: u32,
        path: &Path,
        buffer: &mut [u64],
        mut emit: impl FnMut(Option<Entry>) -> Result<()>,
    ) -> Result<()> {
        let Some(rx) = self.pending.remove(&node) else {
            return entries(path, buffer, |entry| emit(Some(entry)));
        };
        loop {
            match rx.recv_timeout(Duration::from_millis(25)) {
                Ok(batch) => {
                    for entry in batch.entries {
                        emit(Some(entry))?;
                    }
                    if let Some(status) = batch.end {
                        return status;
                    }
                }
                Err(RecvTimeoutError::Timeout) => emit(None)?,
                Err(RecvTimeoutError::Disconnected) => return Err(995),
            }
        }
    }
}

impl Drop for Readers {
    fn drop(&mut self) {
        // Release blocked senders before cancelling synchronous reads. A
        // reader can otherwise be waiting for us to consume its next batch.
        self.pending.clear();
        for worker in &self.workers {
            unsafe {
                let _ = CancelSynchronousIo(HANDLE(worker.thread.as_raw_handle()));
            }
        }
        for worker in self.workers.drain(..) {
            drop(worker.send);
            let _ = worker.thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Security::{
        ImpersonateSelf, RevertToSelf, SecurityImpersonation, TOKEN_QUERY,
    };

    #[test]
    fn reader_keeps_the_callers_thread_token_and_stops_with_a_full_queue() {
        let dir = std::env::temp_dir().join(format!("agn-reader-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let total = 2 * BATCH + 1;
        for i in 0..total {
            std::fs::write(dir.join(i.to_string()), []).unwrap();
        }
        // Exercise the same thread-token path without elevated access.
        unsafe { ImpersonateSelf(SecurityImpersonation) }.unwrap();
        let worker = Worker::start();
        unsafe { RevertToSelf() }.unwrap();
        let worker = worker.unwrap();
        let task = || {
            let (reply, rx) = mpsc::sync_channel(1);
            worker
                .send
                .send(Task {
                    path: dir.clone(),
                    reply,
                })
                .unwrap();
            rx
        };
        let rx = task();
        let mut token = HANDLE::default();
        unsafe {
            OpenThreadToken(
                HANDLE(worker.thread.as_raw_handle()),
                TOKEN_QUERY,
                true,
                &mut token,
            )
        }
        .unwrap();
        let _token = OwnedHandle(token);
        let mut readers = Readers::default();
        readers.pending.insert(1, rx);
        let mut count = 0;
        readers
            .visit(1, &dir, &mut [], |entry| {
                count += usize::from(entry.is_some());
                Ok(())
            })
            .unwrap();
        let rx = task();
        // Leave the last reply unconsumed just as an early budget cutoff can.
        let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        readers.pending.insert(2, rx);
        readers.workers.push(worker);
        drop(readers);
        for i in 0..total {
            std::fs::remove_file(dir.join(i.to_string())).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
        assert_eq!(count, total);
        assert_eq!(first.entries.len(), BATCH);
        assert_eq!(first.end, None);
    }
}
