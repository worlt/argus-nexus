use super::{
    super::{Builder, Counts, Item},
    device::{Control, Device},
    fixture::*,
    scan::scan,
    *,
};
use std::{
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    },
    thread,
    time::Duration,
};

struct Memory<'a> {
    disk: &'a [u8],
    limit: usize,
    thread: thread::ThreadId,
    closed: &'a AtomicUsize,
    hook: &'a (dyn Fn(u64) -> Result<()> + Sync),
    geo: Geometry,
}

fn attr(disk: &[u8], n: usize, index: usize) -> usize {
    let mut p = 56;
    for _ in 0..index {
        let i = at(n, p + 4);
        p += u32::from_le_bytes(disk[i..i + 4].try_into().unwrap()) as usize;
    }
    p
}

impl Device for Memory<'_> {
    fn geometry(&mut self) -> Result<Geometry> {
        Ok(self.geo)
    }
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize> {
        assert_eq!(self.thread, thread::current().id());
        (self.hook)(offset)?;
        let src = &self.disk[offset as usize..];
        let n = buf.len().min(src.len()).min(self.limit);
        buf[..n].copy_from_slice(&src[..n]);
        Ok(n)
    }
}

impl Drop for Memory<'_> {
    fn drop(&mut self) {
        self.closed.fetch_add(1, SeqCst);
    }
}

fn control() -> Control<'static> {
    Control {
        error: 0.into(),
        guard: &|| Ok(()),
        notify: &|_| {},
    }
}

struct Harness {
    disk: Vec<u8>,
    opened: AtomicUsize,
    closed: AtomicUsize,
}
impl Harness {
    fn new() -> Self {
        Self {
            disk: image(),
            opened: 0.into(),
            closed: 0.into(),
        }
    }
    fn open<'a>(
        &'a self,
        limit: usize,
        hook: &'a (dyn Fn(u64) -> Result<()> + Sync),
    ) -> Result<Memory<'a>> {
        self.opened.fetch_add(1, SeqCst);
        Ok(Memory {
            disk: &self.disk,
            limit,
            thread: thread::current().id(),
            closed: &self.closed,
            hook,
            geo: GEO,
        })
    }
    fn read(&self, width: usize, records: usize, short: usize) -> Result<(Vec<Item>, Counts)> {
        let mut items = Vec::new();
        let (counts, threads) = scan(
            &control(),
            || self.open(short, &|_| Ok(())),
            width,
            (records * R) as u64,
            |page| {
                assert!(!page.is_empty() && page.len() <= 512);
                items.extend(page);
                Ok(())
            },
        )?;
        assert_eq!(self.opened.load(SeqCst), threads + 1);
        Ok((items, counts))
    }
}
impl Drop for Harness {
    fn drop(&mut self) {
        if !thread::panicking() {
            assert_eq!(self.opened.load(SeqCst), self.closed.load(SeqCst));
        }
    }
}

#[test]
fn parallel_short_reads_match_known_rows_index_and_preview() {
    let mut reference = None;
    for width in [1, 2, 4, 8, 64] {
        for (window, short) in [(1, 1), (2, 257), (4, 511), (8, 513), (32, usize::MAX)] {
            let (items, counts) = Harness::new().read(width, window, short).unwrap();
            assert_eq!(
                (counts.skipped, counts.aliases, counts.limited),
                (1, 1, false)
            );
            let bytes = serde_json::to_vec(&items).unwrap();
            assert_eq!(reference.get_or_insert_with(|| bytes.clone()), &bytes);
            let rows: Vec<_> = items
                .iter()
                .map(|i| {
                    (
                        i.id,
                        i.parent,
                        i.name.as_str(),
                        i.dir,
                        i.logical,
                        i.allocated,
                    )
                })
                .collect();
            assert_eq!(
                rows,
                [
                    (id(0), 0, "$MFT", false, GEO.valid, GEO.valid),
                    (id(3), id(18), "alpha📚.bin", false, 12, 24),
                    (id(4), 0, "sparse", false, 2500, 1024),
                    (id(18), 0, "late", true, 0, 0),
                    (id(19), 0, "extended", false, 12, 16),
                    (id(20), 0, "tail", false, 1950, 0),
                ]
            );
            let mut b = Builder::new("T:\\".into(), usize::MAX);
            b.track_progress();
            for i in items {
                assert!(b.add(i));
            }
            assert!(b.preview().is_some());
            let idx = b.finish(counts, || Ok(())).unwrap();
            assert_eq!(idx.file_count, 5);
            assert_eq!(
                (idx.nodes[0].logical, idx.nodes[0].allocated),
                (25978, 22568)
            );
            assert_eq!(idx.path(2).to_str(), Some("T:\\late\\alpha📚.bin"));
        }
    }
}

#[test]
fn damaged_record_or_unverified_extension_never_completes() {
    let disk = image();
    let a = |n, i, off| at(n, attr(&disk, n, i) + off);
    for (pos, xor) in [
        (at(3, 0), 1),
        (at(3, 4), 1),
        (at(3, 6), 1),
        (at(3, 510), 1),
        (at(3, 1022), 1),
        (at(3, 44), 1),
        (at(3, 16), 4),
        (at(3, 20), 1),
        (at(3, 24), 1),
        (at(3, 28), 1),
        (at(3, 22), 1),
        (at(3, 18), 8),
        (a(3, 1, 4), 1),
        (a(3, 1, 20), 1),
        (a(3, 1, 24 + 64), 1),
        (a(3, 1, 24 + 65), 4),
        (a(3, 1, 24 + 66), 0x61),
        (a(3, 1, 24 + 6), 1),
        (a(3, 2, 24 + 6), 1),
        (a(3, 3, 24 + 6), 1),
        (a(3, 5, 10), 1),
        (a(3, 5, 16), 255),
        (a(4, 2, 64), 1),
        (a(4, 2, 73), 1),
        // Change the last delta from -2 to zero, overlapping the first run.
        (a(4, 2, 72 + 7), 254),
        (a(4, 2, 32), 1),
        (a(20, 2, 12 + 1), 128),
        (a(0, 3, 64 + 2), 1),
        (a(0, 3, 56), 1),
        (a(0, 3, 64), 0x10),
        // The bitmap must not overlap the first DATA extent.
        (a(0, 4, 66), 190 ^ 100),
        (a(1, 0, 16), 1),
        (a(1, 0, 66), 80),
        (at(1, 32 + 6), 1),
        (a(0, 1, 24 + 4), 1),
        (at(17, 16), 1),
        (at(17, 32 + 6), 1),
        (195 * 512 + 24, 1),
        (190 * 512, 4),
        (190 * 512 + 2, 16),
        (at(2, 1), 1),
        (at(6, 510), 1),
    ] {
        let mut h = Harness::new();
        h.disk[pos] ^= xor;
        assert!(matches!(h.read(4, 4, 333), Err(BAD)), "corruption at {pos}");
    }
}

#[test]
fn stale_root_parent_file_parent_and_cycles_fail() {
    for (n, parent) in [
        (4, id(5) ^ (1 << 48)),
        (4, id(3)),
        (18, id(18)),
        (18, id(10)),
    ] {
        let mut h = Harness::new();
        let pos = at(n, attr(&h.disk, n, 1) + 24);
        put(&mut h.disk, pos, parent.to_le_bytes());
        assert!(matches!(h.read(4, 2, 512), Err(BAD)));
    }
}

#[test]
fn eof_open_failure_rebind_disconnect_and_panic_fail_closed() {
    assert!(matches!(Harness::new().read(3, 2, 0), Err(38)));
    for reason in [5, 1167, 995, 31, 23] {
        let h = Harness::new();
        let first = AtomicBool::new(true);
        let hook = |_: u64| match reason {
            31 => panic!("simulated reader failure"),
            23 => Err(23),
            _ => Ok(()),
        };
        let open = || {
            if first.swap(false, SeqCst) {
                return h.open(512, &|_| Ok(()));
            }
            if reason == 5 {
                return Err(5);
            }
            let mut d = h.open(512, &hook)?;
            if reason == 1167 {
                d.geo.serial += 1;
            }
            Ok(d)
        };
        assert_eq!(
            scan(&control(), open, 4, 2048, |_| Err(995)).unwrap_err(),
            reason
        );
    }
}

#[test]
fn later_lane_notifies_before_blocked_first_lane_can_close() {
    let h = Harness::new();
    let first = AtomicBool::new(true);
    let state = Mutex::new((false, 0));
    let changed = Condvar::new();
    let wait = |entered: bool| {
        let guard = state.lock().unwrap();
        let (mut guard, t) = changed
            .wait_timeout_while(guard, Duration::from_secs(3), |s| {
                if entered { !s.0 } else { s.1 == 0 }
            })
            .unwrap();
        assert!(!t.timed_out());
        guard.0 = true;
    };
    let hook = |offset: u64| {
        if offset == at(0, 0) as u64 {
            state.lock().unwrap().0 = true;
            changed.notify_all();
            wait(false);
        } else if offset == at(2, 0) as u64 {
            wait(true);
            return Err(23);
        }
        Ok(())
    };
    let notify = |e| {
        state.lock().unwrap().1 = e;
        changed.notify_all();
    };
    let c = Control {
        notify: &notify,
        ..control()
    };
    let open = || {
        if first.swap(false, SeqCst) {
            h.open(usize::MAX, &|_| Ok(()))
        } else {
            h.open(usize::MAX, &hook)
        }
    };
    assert_eq!(scan(&c, open, 2, 2048, |_| panic!()).unwrap_err(), 23);
    assert_eq!(*state.lock().unwrap(), (true, 23));
    assert_eq!(h.closed.load(SeqCst), 3);
}

#[test]
fn revoke_during_last_read_overrides_an_otherwise_complete_scan() {
    let h = Harness::new();
    let ok = AtomicBool::new(true);
    let hook = |offset| {
        if offset == at(20, 0) as u64 {
            ok.store(false, SeqCst);
        }
        Ok(())
    };
    let guard = || if ok.load(SeqCst) { Ok(()) } else { Err(5) };
    let c = Control {
        guard: &guard,
        ..control()
    };
    assert_eq!(
        scan(&c, || h.open(1024, &hook), 1, 1024, |_| Ok(())).unwrap_err(),
        5
    );
}

#[test]
fn full_windows_use_bounded_frames_and_propagate_backpressure() {
    let (g, disk) = wide();
    let h = Harness {
        disk,
        opened: 0.into(),
        closed: 0.into(),
    };
    for abort in [false, true] {
        let mut frames = 0;
        let mut expected = 0;
        let reads = AtomicUsize::new(0);
        let hook = |offset: u64| {
            if (8 * 4096..2080 * 4096).contains(&offset) {
                reads.fetch_add(1, SeqCst);
            }
            Ok(())
        };
        let open = || {
            let mut d = h.open(usize::MAX, &hook)?;
            d.geo = g;
            Ok(d)
        };
        let result = scan(&control(), open, 2, 2 << 20, |page| {
            assert!(page.len() <= 512);
            frames += 1;
            if abort {
                thread::sleep(Duration::from_millis(30));
                // Bootstrap, one page handed off, at most two pending.
                assert!(reads.load(SeqCst) <= 4);
                return Err(995);
            }
            for item in page {
                assert_eq!(item.id, id(expected));
                expected = if expected == 0 { 16 } else { expected + 1 };
            }
            Ok(())
        });
        if abort {
            assert_eq!(result.unwrap_err(), 995);
            assert_eq!(frames, 1);
        } else {
            assert_eq!(result.unwrap().1, 2);
            assert_eq!((frames, expected), (17, 8193));
        }
    }
}

#[test]
fn cancellation_and_monitor_loss_stop_before_the_next_io() {
    for code in [995, 1460] {
        let h = Harness::new();
        let reads = AtomicUsize::new(0);
        let notify = AtomicUsize::new(0);
        let hook = |_| {
            reads.fetch_add(1, SeqCst);
            Ok(())
        };
        let guard = || {
            if reads.load(SeqCst) >= 2 {
                Err(code)
            } else {
                Ok(())
            }
        };
        let fail = |e| {
            assert_eq!(e, code);
            notify.fetch_add(1, SeqCst);
        };
        let c = Control {
            guard: &guard,
            notify: &fail,
            ..control()
        };
        assert_eq!(
            scan(&c, || h.open(128, &hook), 4, 1024, |_| panic!()).unwrap_err(),
            code
        );
        assert_eq!((reads.load(SeqCst), notify.load(SeqCst)), (2, 1));
    }
}

#[test]
fn directory_cycle_does_not_become_a_successful_orphan() {
    let mut h = Harness::new();
    put(&mut h.disk, at(4, 22), 3u16.to_le_bytes());
    for (n, parent) in [(4, 18), (18, 4)] {
        let offset = at(n, attr(&h.disk, n, 1) + 24);
        put(&mut h.disk, offset, id(parent).to_le_bytes());
    }
    assert!(matches!(h.read(4, 2, 512), Err(BAD)));
}

#[test]
fn changes_after_delivery_cannot_publish_a_final_report() {
    let h = Harness::new();
    let delivered = AtomicBool::new(false);
    let bootstrap = AtomicBool::new(true);
    let hook = |pos| {
        if pos == at(0, 0) as u64 && delivered.load(SeqCst) {
            return Err(1167);
        }
        Ok(())
    };
    let open = || {
        if bootstrap.swap(false, SeqCst) {
            h.open(512, &hook)
        } else {
            h.open(512, &|_| Ok(()))
        }
    };
    let result = scan(&control(), open, 4, 2048, |_| {
        delivered.store(true, SeqCst);
        Ok(())
    });
    assert!(delivered.load(SeqCst));
    assert_eq!(result.unwrap_err(), 1167);
}
