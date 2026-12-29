//! Each lane reads every Nth window. A rendezvous keeps a slow pipe or a
//! paused foreground from accumulating windows, even if lane zero stalls.
use super::{Counts, Item, Result};
use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc::{RecvTimeoutError, sync_channel},
    },
    thread,
    time::Duration,
};

#[derive(Default)]
pub(super) struct Page {
    pub items: Vec<Item>,
    pub counts: Counts,
}

pub(super) fn run<T: Send>(
    lanes: Vec<T>,
    read: impl Fn(&mut T, &AtomicU32) -> Result<Option<Page>> + Sync,
    mut connected: impl FnMut() -> bool,
    mut deliver: impl FnMut(Vec<Item>) -> Result<()>,
) -> Result<Counts> {
    if lanes.is_empty() || !connected() {
        return Err(995);
    }
    let failure = AtomicU32::new(0);
    let stop = |code| {
        let _ = failure.compare_exchange(0, code, Ordering::Relaxed, Ordering::Relaxed);
    };
    thread::scope(|scope| {
        let mut receivers = Vec::with_capacity(lanes.len());
        let mut workers = Vec::with_capacity(lanes.len());
        for mut lane in lanes {
            let (tx, rx) = sync_channel(0);
            let (failure, read, stop) = (&failure, &read, &stop);
            let task = thread::Builder::new()
                .name("ntfs-layout-reader".into())
                .spawn_scoped(scope, move || {
                    while failure.load(Ordering::Relaxed) == 0 {
                        let page = match read(&mut lane, failure) {
                            Ok(page) => page,
                            Err(e) => {
                                stop(e);
                                break;
                            }
                        };
                        let end = page.is_none();
                        if tx.send(page).is_err() || end {
                            break;
                        }
                    }
                });
            match task {
                Ok(worker) => {
                    receivers.push(rx);
                    workers.push(worker);
                }
                Err(_) => {
                    stop(8);
                    break;
                }
            }
        }
        let mut total = Counts::default();
        let mut delivered = false;
        let mut ended = 0;
        'drain: while failure.load(Ordering::Relaxed) == 0 && !receivers.is_empty() {
            for rx in &receivers {
                let next = loop {
                    if failure.load(Ordering::Relaxed) != 0 {
                        break 'drain;
                    }
                    if !connected() {
                        stop(995);
                        break 'drain;
                    }
                    match rx.recv_timeout(Duration::from_millis(100)) {
                        Ok(value) => break value,
                        Err(RecvTimeoutError::Timeout) => continue,
                        Err(RecvTimeoutError::Disconnected) => {
                            stop(31);
                            break 'drain;
                        }
                    }
                };
                // Once one lane ends, the remaining lanes must be at EOF.
                // Never discard a late page as a successful shorter scan.
                let Some(page) = next else {
                    ended += 1;
                    if ended == receivers.len() {
                        break 'drain;
                    }
                    continue;
                };
                if ended != 0 {
                    stop(13);
                    break 'drain;
                }
                if failure.load(Ordering::Relaxed) != 0 {
                    break 'drain;
                }
                total.skipped += page.counts.skipped;
                total.aliases += page.counts.aliases;
                if !page.items.is_empty() {
                    if let Err(e) = deliver(page.items) {
                        stop(e);
                        break 'drain;
                    }
                    delivered = true;
                }
            }
        }
        // Release blocked senders before joining. On failure an outstanding
        // overlapped query observes the same stop code at its next wait.
        drop(receivers);
        for worker in workers {
            if worker.join().is_err() {
                stop(31);
            }
        }
        match failure.load(Ordering::Relaxed) {
            0 if !delivered => Err(50),
            0 => Ok(total),
            code => Err(code),
        }
    })
}
