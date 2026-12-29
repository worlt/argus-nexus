use super::*;
use std::{sync::atomic::AtomicUsize, time::Instant};

#[derive(Clone, Copy, Default)]
enum Behavior {
    #[default]
    Normal,
    Ignore,
    Reject,
    Repeat,
    Outside,
    DiskError,
}

#[derive(Default)]
struct Fixture {
    records: u64,
    position: u64,
    behavior: Behavior,
    buffer: Vec<u8>,
}

fn reference(n: u64) -> u64 {
    n | ((n % 17 + 1) << 48)
}

impl Source for Fixture {
    fn request(
        &mut self,
        query: Option<&QUERY_FILE_LAYOUT_INPUT>,
        connected: &mut impl FnMut() -> bool,
    ) -> Result<&[u8]> {
        if !connected() {
            return Err(995);
        }
        let b = &mut self.buffer;
        let Some(q) = query else {
            b.resize(96, 0);
            b[48..52].copy_from_slice(&1024u32.to_le_bytes());
            b[56..64].copy_from_slice(&(self.records * 1024).to_le_bytes());
            return Ok(b);
        };
        if b.len() == 96 {
            b.clear();
        }
        let mut bounds = 0..self.records;
        if q.FilterType == QUERY_FILE_LAYOUT_FILTER_TYPE_FILEID {
            assert_eq!(unsafe { q.Anonymous.FilterEntryCount }, 1);
            let filter = unsafe { q.Filter.FileReferenceRanges[0] };
            match self.behavior {
                Behavior::Reject => return Err(87),
                Behavior::Ignore => (),
                _ => {
                    bounds =
                        filter.StartingFileReferenceNumber..filter.EndingFileReferenceNumber + 1
                }
            }
        }
        if q.Flags & QUERY_FILE_LAYOUT_RESTART != 0 {
            self.position = bounds.start;
        }
        if bounds.start == WINDOW && matches!(self.behavior, Behavior::DiskError) {
            return Err(1117);
        }
        // A completely free window between two populated windows.
        if (2 * WINDOW..3 * WINDOW).contains(&self.position) {
            self.position = 3 * WINDOW;
        }
        let mut end = bounds.end.min(self.position + 2048);
        if self.position < 2 * WINDOW {
            end = end.min(2 * WINDOW);
        }
        if self.position >= end {
            return Ok(&[]);
        }
        let count = (end - self.position) as usize;
        b.resize(16 + count * 120, 0);
        b[..4].copy_from_slice(&(count as u32).to_le_bytes());
        b[4] = 16;
        for (i, entry) in b[16..].as_chunks_mut::<120>().0.iter_mut().enumerate() {
            let mut n = self.position + i as u64;
            if bounds.start == WINDOW && matches!(self.behavior, Behavior::Outside) {
                n += WINDOW;
            }
            entry[0] = 1;
            entry[4] = 120;
            entry[16..24].copy_from_slice(&reference(n).to_le_bytes());
            entry[24] = 40;
            entry[28] = 72;
            entry[48] = 5;
            entry[56] = 2;
            entry[64] = b'x';
            entry[72] = 2;
            entry[88..96].copy_from_slice(&4096u64.to_le_bytes());
            entry[96..104].copy_from_slice(&n.to_le_bytes());
            entry[108] = 128;
        }
        if bounds.start != WINDOW || !matches!(self.behavior, Behavior::Repeat) {
            self.position = end;
        }
        Ok(b)
    }
}

#[test]
fn ordered_ranges_and_unsupported_filters_match_the_full_sequence() {
    for behavior in [Behavior::Normal, Behavior::Ignore, Behavior::Reject] {
        for records in [51, 4 * WINDOW, 5 * WINDOW + 1, 8 * WINDOW - 1] {
            let opens = AtomicUsize::new(0);
            let open = || {
                opens.fetch_add(1, Ordering::Relaxed);
                Ok(Fixture {
                    records,
                    behavior,
                    ..Default::default()
                })
            };
            let mut actual = Vec::new();
            let (counts, width) = run(
                open().unwrap(),
                open,
                4,
                || true,
                |rows| {
                    for i in rows {
                        assert_eq!(
                            (i.id, i.parent, i.allocated),
                            (reference(i.logical), 0, 4096)
                        );
                        actual.push(i.logical);
                    }
                    Ok(())
                },
            )
            .unwrap();
            let expected: Vec<_> = (0..records)
                .filter(|&n| n != 5 && !(2 * WINDOW..3 * WINDOW).contains(&n))
                .collect();
            assert_eq!(actual, expected);
            assert_eq!(counts.aliases + counts.skipped, 0);
            let ranged = matches!(behavior, Behavior::Normal) && records >= 4 * WINDOW;
            assert_eq!(width, if ranged { 4 } else { 1 });
            assert_eq!(opens.load(Ordering::Relaxed), if ranged { 4 } else { 1 });
        }
    }
}

#[test]
fn no_partial_success_or_restart_on_bad_data_or_io_failure() {
    for (behavior, code) in [
        (Behavior::Repeat, 13),
        (Behavior::Outside, 13),
        (Behavior::DiskError, 1117),
    ] {
        let open = || {
            Ok(Fixture {
                records: 8 * WINDOW,
                behavior,
                ..Default::default()
            })
        };
        let result = run(open().unwrap(), open, 4, || true, |_| Ok(()));
        assert_eq!(result.unwrap_err(), code);
    }
}

#[test]
fn disconnect_and_consumer_error_release_waiting_readers() {
    let open = || {
        Ok(Fixture {
            records: 20 * WINDOW,
            ..Default::default()
        })
    };
    let connected = std::cell::Cell::new(true);
    let result = run(
        open().unwrap(),
        open,
        4,
        || connected.get(),
        |_| {
            assert!(connected.replace(false));
            Ok(())
        },
    );
    assert_eq!(result.unwrap_err(), 995);
    let error = run(open().unwrap(), open, 4, || true, |_| Err(5));
    assert_eq!(error.unwrap_err(), 5);
    let changed = run(open().unwrap(), || Err(1167), 4, || true, |_| panic!());
    assert_eq!(changed.unwrap_err(), 1167);
}

#[test]
#[ignore = "timing only, synthetic layout pages without device access"]
fn compare_layout_readers() {
    let records = 128 * WINDOW;
    let open = || {
        Ok(Fixture {
            records,
            ..Default::default()
        })
    };
    for round in 0..9 {
        for parallel in [round % 2 == 0, round % 2 != 0] {
            let mut count = 0;
            let mut checksum = 0u64;
            let mut consume = |rows: Vec<Item>| {
                count += rows.len() as u64;
                for row in rows {
                    checksum = checksum.wrapping_mul(31).wrapping_add(row.id);
                }
                Ok(())
            };
            let start = Instant::now();
            if parallel {
                run(open().unwrap(), open, 4, || true, consume).unwrap();
            } else {
                let mut scan = Scan::new(open().unwrap(), 0, 1, None);
                while let Some(page) = scan.read(|| true).unwrap() {
                    consume(page.items).unwrap();
                }
            }
            let elapsed = start.elapsed().as_micros();
            assert_eq!(count, records - WINDOW - 1);
            assert_eq!(
                checksum,
                (0..records)
                    .filter(|&n| n != 5 && !(2 * WINDOW..3 * WINDOW).contains(&n))
                    .fold(0u64, |sum, n| sum
                        .wrapping_mul(31)
                        .wrapping_add(reference(n)))
            );
            eprintln!("layout round={round} parallel={parallel} us={elapsed}");
        }
    }
}
