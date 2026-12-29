use super::{
    Failure,
    identity::{Access, Binding, Target},
    plan::{Layout, Plan, Run},
    probe::{Reader, Stats},
    watch::{self, Monitor, Probe},
};
use std::{
    sync::{
        Condvar, Mutex,
        atomic::{AtomicUsize, Ordering::SeqCst},
        mpsc,
    },
    time::Duration,
};

const WAIT: Duration = Duration::from_secs(5);
const ID: Binding = Binding {
    volume: (1 << 80) + 7,
    target: Target::Volume(81),
};

fn watch() -> (Monitor, Probe) {
    let (monitor, probe) = watch::watch();
    monitor.heartbeat();
    (monitor, probe)
}

fn fragmented(n: u64) -> Plan {
    let runs: Vec<_> = (0..n)
        .map(|vcn| Run {
            vcn,
            lcn: 2 * (n - vcn),
            clusters: 1,
        })
        .collect();
    Plan::new(
        Layout {
            binding: ID,
            cluster: 1024,
            record: 1024,
            valid: n * 1024,
            volume_len: (2 * n + 1) * 1024,
        },
        &runs,
    )
    .unwrap()
}

struct Fake<F>(F);
type Unopened = Fake<fn(u64, &mut [u8]) -> Result<usize, u32>>;

impl<F: FnMut(u64, &mut [u8]) -> Result<usize, u32>> Reader for Fake<F> {
    fn access(&self) -> Access {
        Access {
            observed: Some(ID),
            granted: true,
        }
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, u32> {
        self.0(offset, buf)
    }
}

#[test]
fn sixteen_independent_readers_overlap_and_cover_each_block_once() {
    let (_monitor, probe) = watch();
    let (active, ready) = (Mutex::new(0), Condvar::new());
    let calls = Mutex::new(Vec::new());
    let result = probe
        .run(
            &fragmented(257),
            16,
            |worker| {
                let (active, ready, calls) = (&active, &ready, &calls);
                let mut first = true;
                let owner = std::thread::current().id();
                Ok(Fake(move |offset, buf: &mut [u8]| {
                    assert_eq!(owner, std::thread::current().id());
                    if first {
                        first = false;
                        let mut count = active.lock().unwrap();
                        *count += 1;
                        ready.notify_all();
                        let (count, _) =
                            ready.wait_timeout_while(count, WAIT, |n| *n < 16).unwrap();
                        if *count != 16 {
                            return Err(1460);
                        }
                    }
                    calls.lock().unwrap().push((offset, worker));
                    buf[..4].copy_from_slice(b"FILE");
                    Ok(buf.len())
                }))
            },
            |_| {},
        )
        .unwrap();
    assert_eq!(
        result,
        Stats {
            bytes: 257 * 1024,
            signatures: 257
        }
    );
    let mut seen = calls.into_inner().unwrap();
    seen.sort_unstable();
    assert_eq!(
        seen.iter().map(|p| p.0).collect::<Vec<_>>(),
        (1..=257).map(|i| i * 2048).collect::<Vec<_>>()
    );
    for i in 0..16 {
        assert!(seen.iter().any(|p| p.1 == i));
    }
}

#[test]
fn short_reads_resume_at_the_exact_byte_and_count_only_complete_records() {
    let (_monitor, probe) = watch();
    let data = [b"FILE".as_slice(), &[0; 1020]].concat();
    let result = probe
        .run(
            &fragmented(1),
            8,
            |_| {
                Ok(Fake(|offset: u64, buf: &mut [u8]| {
                    let pos = (offset - 2048) as usize;
                    assert_eq!(pos + buf.len(), 1024);
                    let n = buf.len().min(3);
                    buf[..n].copy_from_slice(&data[pos..pos + n]);
                    Ok(n)
                }))
            },
            |_| {},
        )
        .unwrap();
    assert_eq!(
        result,
        Stats {
            bytes: 1024,
            signatures: 1
        }
    );
}

#[test]
fn first_error_is_reported_before_join_and_survives_a_second_error() {
    let (monitor, probe) = watch();
    let (entered, waiting) = mpsc::channel();
    let (resume, release) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    let release = Mutex::new(release);
    let returned = AtomicUsize::new(0);
    let mut notified = None;
    let result = probe.run(
        &fragmented(8),
        2,
        |worker| {
            let (entered, waiting, release, returned, monitor) =
                (&entered, &waiting, &release, &returned, &monitor);
            Ok(Fake(move |_, _: &mut [u8]| {
                if worker == 0 {
                    entered.send(()).unwrap();
                    release.lock().unwrap().recv_timeout(WAIT).unwrap();
                    returned.fetch_add(1, SeqCst);
                    Err(55)
                } else {
                    waiting.lock().unwrap().recv_timeout(WAIT).unwrap();
                    monitor.heartbeat();
                    Err(23)
                }
            }))
        },
        |failure| {
            notified = Some(failure);
            assert_eq!(returned.load(SeqCst), 0);
            resume.send(()).unwrap();
        },
    );
    assert_eq!(notified, Some(Failure::Read(23)));
    assert_eq!(result, Err(Failure::Read(23)));
    assert_eq!(returned.load(SeqCst), 1);
}

#[test]
fn cleanup_cannot_mask_a_read_failure() {
    struct ReaderWithCleanup<'a>(&'a Monitor);

    impl Reader for ReaderWithCleanup<'_> {
        fn access(&self) -> Access {
            Access {
                observed: Some(ID),
                granted: true,
            }
        }

        fn read_at(&mut self, _: u64, _: &mut [u8]) -> Result<usize, u32> {
            Err(23)
        }
    }

    impl Drop for ReaderWithCleanup<'_> {
        fn drop(&mut self) {
            self.0.cancel();
        }
    }

    let (monitor, probe) = watch();
    let mut report = None;
    let result = probe.run(
        &fragmented(1),
        1,
        |_| Ok(ReaderWithCleanup(&monitor)),
        |failure| report = Some(failure),
    );
    assert_eq!(report, Some(Failure::Read(23)));
    assert_eq!(result, Err(Failure::Read(23)));
}

#[test]
fn cancellation_during_a_short_read_stops_before_retry() {
    let (monitor, probe) = watch();
    let calls = AtomicUsize::new(0);
    let result = probe.run(
        &fragmented(4),
        1,
        |_| {
            Ok(Fake(|_, _: &mut [u8]| {
                calls.fetch_add(1, SeqCst);
                monitor.cancel();
                Ok(1)
            }))
        },
        |_| {},
    );
    assert_eq!(result, Err(Failure::Cancelled));
    assert_eq!(calls.load(SeqCst), 1);
}

#[test]
fn parallel_short_reads_match_serial_reference_with_nonstandard_records() {
    let blocks = 97;
    let layout = Layout {
        binding: ID,
        cluster: 8192,
        record: 2048,
        valid: blocks * 8192 - 2048,
        volume_len: blocks * 8192,
    };
    let runs: Vec<_> = (0..blocks)
        .map(|vcn| Run {
            vcn,
            lcn: vcn * 41 % blocks,
            clusters: 1,
        })
        .collect();
    let plan = Plan::new(layout, &runs).unwrap();
    let mut image = vec![0u8; layout.volume_len as usize];
    let mut signatures = 0;
    for (i, record) in image.chunks_exact_mut(layout.record).enumerate() {
        if i % 3 != 0 {
            record[..4].copy_from_slice(b"FILE");
        }
        record[1024..1028].copy_from_slice(b"FILE");
    }
    for logical in (0..layout.valid).step_by(layout.record) {
        let run = runs[(logical / layout.cluster) as usize];
        let start = (run.lcn * layout.cluster + logical % layout.cluster) as usize;
        signatures += u64::from(image[start..].starts_with(b"FILE"));
    }
    for workers in [1, 2, 4, 8, 16, 32, 64] {
        let (_monitor, probe) = watch();
        let result = probe
            .run(
                &plan,
                workers,
                |_| {
                    Ok(Fake(|offset: u64, buf: &mut [u8]| {
                        let n = buf.len().min((offset as usize % 997) + 1);
                        buf[..n].copy_from_slice(&image[offset as usize..][..n]);
                        Ok(n)
                    }))
                },
                |_| {},
            )
            .unwrap();
        assert_eq!(
            result,
            Stats {
                bytes: layout.valid,
                signatures
            }
        );
    }
}

#[test]
fn bad_reads_and_panics_are_terminal_and_reported_once() {
    for (read, expected) in [
        (Some(0), Failure::UnexpectedEof),
        (Some(1025), Failure::InvalidRead),
        (None, Failure::Panic),
    ] {
        let (_monitor, probe) = watch();
        let mut notice = None;
        let result = probe.run(
            &fragmented(4),
            2,
            |_| Ok(Fake(|_, _: &mut [u8]| Ok(read.unwrap()))),
            |failure| notice = Some(failure),
        );
        assert_eq!(result, Err(expected));
        assert_eq!(notice, Some(expected));
    }
}

#[test]
fn revoked_grant_or_changed_identity_blocks_the_next_read() {
    struct Changing {
        reads: usize,
        revoked: bool,
    }
    impl Reader for Changing {
        fn access(&self) -> Access {
            Access {
                granted: !self.revoked || self.reads == 0,
                observed: Some(if self.reads == 0 {
                    ID
                } else {
                    Binding { volume: 7, ..ID }
                }),
            }
        }
        fn read_at(&mut self, _: u64, _: &mut [u8]) -> Result<usize, u32> {
            assert_eq!(self.reads, 0);
            self.reads += 1;
            Ok(1)
        }
    }
    for (revoked, expected) in [(true, Failure::Denied), (false, Failure::WrongVolume)] {
        let (_monitor, probe) = watch();
        let result = probe.run(
            &fragmented(1),
            1,
            |_| Ok(Changing { reads: 0, revoked }),
            |_| {},
        );
        assert_eq!(result, Err(expected));
    }
}

#[test]
fn the_last_full_read_is_discarded_on_revoke_lost_binding_or_target_change() {
    struct Changed {
        read: bool,
        granted: bool,
        after: Option<Binding>,
    }
    impl Reader for Changed {
        fn access(&self) -> Access {
            Access {
                granted: !self.read || self.granted,
                observed: if self.read { self.after } else { Some(ID) },
            }
        }

        fn read_at(&mut self, _: u64, buf: &mut [u8]) -> Result<usize, u32> {
            self.read = true;
            Ok(buf.len())
        }
    }
    for (granted, after, expected) in [
        (false, Some(ID), Failure::Denied),
        (true, None, Failure::WrongVolume),
        (
            true,
            Some(Binding {
                target: Target::Disk(81),
                ..ID
            }),
            Failure::WrongVolume,
        ),
        (
            true,
            Some(Binding {
                target: Target::Volume(82),
                ..ID
            }),
            Failure::WrongVolume,
        ),
    ] {
        let (_monitor, probe) = watch();
        let mut notice = None;
        let result = probe.run(
            &fragmented(1),
            1,
            |_| {
                Ok(Changed {
                    read: false,
                    granted,
                    after,
                })
            },
            |reason| notice = Some(reason),
        );
        assert_eq!(notice, Some(expected));
        assert_eq!(result, Err(expected));
    }
}

#[test]
fn no_open_before_heartbeat_or_after_stop() {
    for (m, p, expected) in [
        {
            let (m, p) = watch::watch();
            (Some(m), p, Failure::Heartbeat)
        },
        {
            let (m, p) = watch();
            m.cancel();
            (Some(m), p, Failure::Cancelled)
        },
        {
            let (_, p) = watch();
            (None, p, Failure::Disconnected)
        },
    ] {
        let result = p.run(
            &fragmented(1),
            1,
            |_| -> Result<Unopened, u32> { panic!("unexpected open") },
            |_| {},
        );
        assert_eq!(result, Err(expected));
        drop(m);
    }
}

#[test]
fn open_errors_and_invalid_worker_counts_are_reported() {
    for (workers, expected) in [
        (0, Failure::InvalidWorkers),
        (999, Failure::InvalidWorkers),
        (1, Failure::Open(5)),
    ] {
        let (_monitor, probe) = watch();
        let mut report = None;
        let result = probe.run(
            &fragmented(1),
            workers,
            |_| Err::<Unopened, _>(5),
            |failure| report = Some(failure),
        );
        assert_eq!(result, Err(expected));
        assert_eq!(report, Some(expected));
    }
}

#[test]
fn monitor_timeout_notifies_while_read_is_blocked_and_late_pulse_cannot_restart_it() {
    let brief = Duration::from_millis(250);
    for (interval, limit, expected) in [
        (brief, WAIT, Failure::Heartbeat),
        (WAIT, brief, Failure::Timeout),
    ] {
        let (monitor, probe) = watch::with_limits(interval, limit);
        let (release, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let calls = AtomicUsize::new(0);
        let mut report = None;
        monitor.heartbeat();
        let result = probe.run(
            &fragmented(2),
            1,
            |_| {
                Ok(Fake(|_, buf: &mut [u8]| {
                    calls.fetch_add(1, SeqCst);
                    wait.lock().unwrap().recv_timeout(WAIT).unwrap();
                    monitor.heartbeat();
                    Ok(buf.len())
                }))
            },
            |failure| {
                report = Some(failure);
                release.send(()).unwrap();
            },
        );
        assert_eq!(report, Some(expected));
        assert_eq!(result, Err(expected));
        assert_eq!(calls.load(SeqCst), 1);
    }
}

#[test]
fn external_stop_joins_all_in_flight_readers_and_discards_partial_success() {
    struct Held<'a> {
        entered: &'a mpsc::Sender<()>,
        released: &'a (Mutex<bool>, Condvar),
        closed: &'a AtomicUsize,
    }
    impl Reader for Held<'_> {
        fn access(&self) -> Access {
            Access {
                observed: Some(ID),
                granted: true,
            }
        }
        fn read_at(&mut self, _: u64, buf: &mut [u8]) -> Result<usize, u32> {
            self.entered.send(()).unwrap();
            let (lock, signal) = self.released;
            let (released, _) = signal
                .wait_timeout_while(lock.lock().unwrap(), WAIT, |flag| !*flag)
                .unwrap();
            assert!(*released);
            Ok(buf.len())
        }
    }
    impl Drop for Held<'_> {
        fn drop(&mut self) {
            self.closed.fetch_add(1, SeqCst);
        }
    }

    for expected in [Failure::Cancelled, Failure::Disconnected] {
        let (monitor, probe) = watch();
        let (entered, waiting) = mpsc::channel();
        let released = (Mutex::new(false), Condvar::new());
        let closed = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            scope.spawn(move || {
                for _ in 0..16 {
                    waiting.recv_timeout(WAIT).unwrap();
                }
                if expected == Failure::Cancelled {
                    monitor.cancel();
                }
                drop(monitor);
            });
            let mut report = None;
            let result = probe.run(
                &fragmented(64),
                16,
                |_| {
                    Ok(Held {
                        entered: &entered,
                        released: &released,
                        closed: &closed,
                    })
                },
                |failure| {
                    report = Some(failure);
                    *released.0.lock().unwrap() = true;
                    released.1.notify_all();
                },
            );
            assert_eq!(result, Err(expected));
            assert_eq!(report, Some(expected));
            assert_eq!(closed.load(SeqCst), 16);
        });
    }
}

pub(super) fn fault_orders<T: Copy>([a, b, c]: [T; 3]) -> [[T; 3]; 6] {
    [
        [a, b, c],
        [a, c, b],
        [b, a, c],
        [b, c, a],
        [c, a, b],
        [c, b, a],
    ]
}
