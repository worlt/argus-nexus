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
const MAX_READERS: usize = 8;
const MIN_BACKLOG: usize = 7;

/// Sample the first reply only. Later replies include time spent blocked
/// on the scanner (indexing, preview or pause), not just directory I/O.
#[derive(Default)]
struct Concurrency {
    width: usize,
    max: usize,
    samples: u8,
    waits: u8,
    stalls: u8,
}

impl Concurrency {
    fn new(max: usize) -> Self {
        Self {
            width: max.min(4),
            max,
            ..Self::default()
        }
    }

    fn observe(&mut self, waited: bool, stalled: bool) {
        // Give short waits more parallelism, but repeated 25 ms stalls
        // take priority over ramping up. Drain existing jobs in DFS order.
        self.samples += 1;
        self.waits += u8::from(waited);
        self.stalls += u8::from(stalled);
        if self.stalls >= 2 {
            self.width = self.width.div_ceil(2);
        } else if self.samples < 16 {
            return;
        } else if self.waits >= 3 {
            self.width = (self.width + 1).min(self.max);
        } else if self.waits == 0 && self.width > 2 {
            self.width -= 1;
        }
        self.samples = 0;
        self.waits = 0;
        self.stalls = 0;
    }
}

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
    concurrency: Concurrency,
}

impl Readers {
    pub(super) fn schedule(
        &mut self,
        current: u32,
        dirs: &[(u32, u64)],
        pending: usize,
        index: &Index,
    ) {
        // On descent, read the first child locally alongside a small sibling
        // group. Don't fill the queue with branches of a wide parent.
        let (parent, candidates) = match dirs.len() - pending {
            0 => (index.nodes[current as usize].parent, dirs),
            1 => return,
            n if n <= LOOKAHEAD - MAX_READERS => (current, &dirs[..dirs.len() - 1]),
            _ => return,
        };
        let siblings = candidates
            .iter()
            .rev()
            .take_while(|(id, _)| index.nodes[*id as usize].parent == parent);
        // A deep tree may have plenty of work but only a few siblings per
        // folder. Count the backlog across levels, still dispatch siblings only.
        if !self.started && dirs.len() >= MIN_BACKLOG && siblings.clone().next().is_some() {
            self.started = true;
            let count = thread::available_parallelism().map_or(1, usize::from);
            self.concurrency = Concurrency::new(count.saturating_sub(1).min(MAX_READERS));
        }
        while self.workers.len() < self.concurrency.width {
            let Some(worker) = Worker::start() else {
                self.concurrency = Concurrency::new(self.workers.len());
                break;
            };
            self.workers.push(worker);
        }
        let width = self.concurrency.width;
        for &(node, _) in siblings.take(width) {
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
            let mut idle = self.workers[..width].iter();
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
        let mut first = true;
        let mut stalled = false;
        loop {
            let ready = rx.try_recv().ok();
            let waited = ready.is_none();
            match ready.map_or_else(|| rx.recv_timeout(Duration::from_millis(25)), Ok) {
                Ok(batch) => {
                    if first {
                        self.concurrency.observe(waited || stalled, stalled);
                        first = false;
                    }
                    for entry in batch.entries {
                        emit(Some(entry))?;
                    }
                    if let Some(status) = batch.end {
                        return status;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    stalled = true;
                    emit(None)?;
                }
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
        // Only the first of the three replies contributes a sample.
        assert_eq!(readers.concurrency.samples, 1);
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

    #[test]
    fn concurrency_tracks_demand_and_backs_off_on_stalls() {
        let mut c = Concurrency::new(6);
        assert_eq!(c.width, 4);
        for _ in 0..64 {
            c.observe(true, false);
        }
        assert_eq!(c.width, 6);
        c.observe(true, true);
        c.observe(true, true);
        assert_eq!(c.width, 3);
        for _ in 0..64 {
            c.observe(false, false);
        }
        assert_eq!(c.width, 2);
        for _ in 0..6 {
            c.observe(true, true);
        }
        assert_eq!(c.width, 1);
        for _ in 0..16 {
            c.observe(true, false);
        }
        assert_eq!(c.width, 2);
        assert_eq!(Concurrency::new(0).width, 0);
        assert_eq!(Concurrency::new(1).width, 1);
    }
}
