use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use crate::{
    Failure,
    plan::Plan,
    watch::{Control, Probe},
};

pub struct Access {
    pub volume: u128,
    pub granted: bool,
}

pub trait Reader {
    fn access(&self) -> Access;
    fn read_at(&mut self, offset: u64, buffer: &mut [u8]) -> Result<usize, u32>;
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub bytes: u64,
    pub signatures: u64,
}

impl Probe {
    pub fn run<R: Reader>(
        self,
        plan: &Plan,
        workers: usize,
        open: impl Fn(usize) -> Result<R, u32> + Sync,
        notify: impl FnOnce(Failure),
    ) -> Result<Stats, Failure> {
        let control = &*self.0;
        if !(1..=64).contains(&workers) {
            control.stop(Failure::InvalidWorkers);
        }
        let workers = workers.min(plan.blocks.len());
        let next = AtomicUsize::new(0);
        let totals = Mutex::new(Stats::default());
        thread::scope(|scope| {
            for id in 0..workers {
                if control.check().is_err() {
                    break;
                }
                let (open, next, totals) = (&open, &next, &totals);
                let spawn = thread::Builder::new().spawn_scoped(scope, move || {
                    // Keep the reader alive across unwinding so even a failing
                    // cleanup cannot delay or replace the first notification.
                    let mut reader = None;
                    let outcome = catch_unwind(AssertUnwindSafe(|| {
                        control.check()?;
                        let reader = reader.insert(open(id).map_err(Failure::Open)?);
                        read_blocks(reader, plan, next, control)
                    }))
                    .unwrap_or(Err(Failure::Panic));
                    match outcome {
                        Err(error) => control.stop(error),
                        Ok(done) => {
                            let mut totals = totals.lock().unwrap();
                            totals.bytes += done.bytes;
                            totals.signatures += done.signatures;
                        }
                    }
                    if catch_unwind(AssertUnwindSafe(|| drop(reader))).is_err() {
                        control.stop(Failure::Panic);
                    }
                    control.finished();
                });
                if spawn.is_err() {
                    control.stop(Failure::Spawn);
                    break;
                }
            }
            // Publish the first failure before the scope joins outstanding workers.
            let result = control.wait(workers).and_then(|()| {
                let stats = std::mem::take(&mut *totals.lock().unwrap());
                if stats.bytes != plan.layout.valid {
                    return Err(Failure::Incomplete);
                }
                Ok(stats)
            });
            if let Err(reason) = result {
                notify(reason);
            }
            result
        })
    }
}

fn verify(reader: &impl Reader, plan: &Plan) -> Result<(), Failure> {
    let access = reader.access();
    if !access.granted {
        return Err(Failure::Denied);
    }
    if access.volume != plan.layout.volume {
        return Err(Failure::WrongVolume);
    }
    Ok(())
}

fn read_blocks(
    reader: &mut impl Reader,
    plan: &Plan,
    next: &AtomicUsize,
    control: &Control,
) -> Result<Stats, Failure> {
    verify(reader, plan)?;
    let mut stats = Stats::default();
    let mut buffer = Vec::new();
    loop {
        control.check()?;
        let Some(block) = plan.blocks.get(next.fetch_add(1, Ordering::Relaxed)) else {
            return Ok(stats);
        };
        buffer.resize(block.len, 0);
        let mut filled = 0;
        while filled < block.len {
            control.check()?;
            verify(reader, plan)?;
            control.check()?;
            let count = reader
                .read_at(block.physical + filled as u64, &mut buffer[filled..])
                .map_err(Failure::Read)?;
            if count == 0 {
                return Err(Failure::UnexpectedEof);
            }
            if count > block.len - filled {
                return Err(Failure::InvalidRead);
            }
            filled += count;
        }
        control.check()?;
        stats.signatures += buffer
            .chunks_exact(plan.layout.record)
            .filter(|record| record.starts_with(b"FILE"))
            .count() as u64;
        stats.bytes += block.len as u64;
    }
}
