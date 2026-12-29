//! The default binary uses memory only. Even the hosted VHDX trial has no
//! application or service dependency. Core tests use the real row types.
#[cfg(all(windows, feature = "vhdx-lab"))]
use system_events::lab::{Drive, Volume, code};
type Result<T> = std::result::Result<T, u32>;
struct Item {
    id: u64,
    parent: u64,
    name: String,
    dir: bool,
    logical: u64,
    allocated: u64,
}
#[derive(Debug, Default)]
struct Counts {
    aliases: u64,
    skipped: u64,
}

pub const DONE: &str = "DONE offline records=21 files=5 directories=1 logical=25978 allocated=22568 skipped=1 aliases=1";

pub mod engine {
    include!("../../../crates/argus-core/src/space/mft/shared.rs");
    #[cfg(all(windows, feature = "vhdx-lab"))]
    #[allow(unsafe_code)]
    pub(crate) mod volume {
        include!("../../../crates/argus-core/src/space/mft/volume.rs");
        include!("sample.rs");
    }
    use crate::{Failure, SAMPLE, Scenario, identity::Access, watch::Probe};
    use fixture::{GEO, at, id};
    #[test]
    fn partial_cluster_tail_is_covered_by_the_last_cluster() {
        let (geo, bytes) = fixture::wide();
        let source = Memory {
            bytes: &bytes,
            block: None,
            after_short: None,
            geo,
        };
        let control = device::Control {
            error: 0.into(),
            guard: &|| Ok(()),
            notify: &|_| {},
        };
        let mut reader = device::Reader {
            io: source,
            geo,
            control: &control,
        };
        let mut tail = [0; 1024];
        reader
            .mapped(
                &[runs::Run {
                    vcn: 0,
                    lcn: Some(8),
                    len: 2049,
                }],
                geo.valid - 1024,
                &mut tail,
            )
            .unwrap();
        assert_eq!(
            record::parse(&mut tail, 8192, geo).unwrap().unwrap().id,
            id(8192)
        );
    }
    use std::{
        process::ExitCode,
        sync::atomic::{AtomicBool, Ordering::SeqCst},
        thread,
    };

    struct Memory<'a> {
        geo: Geometry,
        bytes: &'a [u8],
        block: Option<&'a AtomicBool>,
        after_short: Option<&'a (dyn Fn() -> Result<()> + Sync)>,
    }

    impl device::Device for Memory<'_> {
        fn geometry(&mut self) -> Result<Geometry> {
            Ok(self.geo)
        }
        fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize> {
            if let Some(entered) = self.block {
                if offset == at(0, 0) as u64 {
                    entered.store(true, SeqCst);
                    loop {
                        thread::park();
                    }
                }
                if offset == at(2, 0) as u64 {
                    while !entered.load(SeqCst) {
                        thread::yield_now();
                    }
                    return Err(23);
                }
            }
            let src = self.bytes.get(offset as usize..).ok_or(BAD)?;
            let n = src.len().min(out.len()).min(333);
            out[..n].copy_from_slice(&src[..n]);
            if let Some(hook) = self.after_short.take() {
                require(offset == at(0, 0) as u64 && n == 333)?;
                hook()?;
            }
            Ok(n)
        }
    }

    #[test]
    fn short_record_faults_stop_once_even_if_the_old_binding_returns() {
        use std::sync::{Mutex, atomic::AtomicU32};

        // Exercise the shared exact reader, including a fault during the last
        // copy. Never let a complete buffer or a later good check revive it.
        struct Interrupted<'a> {
            inner: Memory<'a>,
            calls: usize,
            fail_at: usize,
            fault: &'a AtomicU32,
            first: u32,
        }
        impl device::Device for Interrupted<'_> {
            fn geometry(&mut self) -> Result<Geometry> {
                Ok(self.inner.geo)
            }
            fn read_at(&mut self, offset: u64, out: &mut [u8]) -> Result<usize> {
                self.calls += 1;
                let n = self.inner.read_at(offset, out)?;
                if self.calls == self.fail_at {
                    self.fault.store(self.first, SeqCst);
                }
                Ok(n)
            }
        }

        let bytes = fixture::image();
        for [first, next, last] in crate::tests::fault_orders([1167, 15011, 995]) {
            for fail_at in 1..=4 {
                let fault = AtomicU32::new(0);
                let notices = Mutex::new(Vec::new());
                let control = device::Control {
                    error: 0.into(),
                    guard: &|| match fault.load(SeqCst) {
                        0 => Ok(()),
                        code => Err(code),
                    },
                    notify: &|code| notices.lock().unwrap().push(code),
                };
                let mut reader = device::Reader {
                    io: Interrupted {
                        inner: Memory {
                            geo: GEO,
                            bytes: &bytes,
                            block: None,
                            after_short: None,
                        },
                        calls: 0,
                        fail_at,
                        fault: &fault,
                        first,
                    },
                    geo: GEO,
                    control: &control,
                };
                let mut record = [0; 1024];
                let pos = at(0, 0) as u64;
                assert_eq!(reader.exact(pos, &mut record), Err(first));
                for code in [next, last] {
                    assert_eq!(control.stop(code), first);
                }
                fault.store(0, SeqCst);
                assert_eq!(reader.exact(pos, &mut record), Err(first));
                assert_eq!(reader.io.calls, fail_at);
                assert_eq!(notices.into_inner().unwrap(), [first]);
            }
        }
    }

    pub(crate) fn run(scenario: Scenario, probe: Probe) -> std::result::Result<ExitCode, Failure> {
        let mut bytes = fixture::image();
        if scenario == Scenario::Torn {
            bytes[at(20, 510)] ^= 1;
        }
        let bound = AtomicBool::new(true);
        let guard = || {
            probe.0.check().map_err(|_| 995u32)?;
            Access {
                granted: true,
                observed: bound.load(SeqCst).then_some(SAMPLE),
            }
            .verify(SAMPLE)
            .map_err(|_| 1167u32)
        };
        let notify = |e| {
            match e {
                23 => Failure::Read(23),
                1167 => Failure::WrongVolume,
                995 => probe.0.check().err().unwrap_or(Failure::Cancelled),
                31 => Failure::Panic,
                _ => Failure::Incomplete,
            }
            .report()
        };
        let control = device::Control {
            error: 0.into(),
            guard: &guard,
            notify: &notify,
        };
        let first = AtomicBool::new(true);
        let blocked = AtomicBool::new(false);
        let after_short = || {
            use std::io::{self, Write};
            let ready = || {
                writeln!(io::stdout().lock(), "{}", crate::worker::READY)
                    .and_then(|_| io::stdout().flush())
            };
            match scenario {
                Scenario::Unbound => bound.store(false, SeqCst),
                Scenario::Gap => {
                    ready().map_err(|_| 31u32)?;
                    while probe.0.check().is_ok() {
                        thread::sleep(std::time::Duration::from_millis(10));
                    }
                }
                #[cfg(windows)]
                Scenario::Pending => system_events::pending_read(ready).map_err(|_| 31u32)?,
                _ => {}
            }
            Ok(())
        };
        let open = || {
            let worker = !first.swap(false, SeqCst);
            Ok(Memory {
                geo: GEO,
                bytes: &bytes,
                block: (worker && scenario == Scenario::Blocked).then_some(&blocked),
                after_short: (!worker).then_some(&after_short),
            })
        };
        let mut rows = Vec::new();
        let Ok((counts, threads)) = scan::scan(&control, open, 4, 2048, |batch| {
            rows.extend(batch);
            Ok(())
        }) else {
            // STOP has already been sent by the first failing reader.
            return Ok(ExitCode::FAILURE);
        };
        probe.0.check()?;
        let files = rows.iter().filter(|r| !r.dir).count();
        let logical = rows.iter().map(|r| r.logical).sum::<u64>();
        let allocated = rows.iter().map(|r| r.allocated).sum::<u64>();
        if threads != 4
            || !rows.iter().map(|r| r.id).eq([0, 3, 4, 18, 19, 20].map(id))
            || rows[1].name != "alpha📚.bin"
            || rows[1].parent != id(18)
            || !rows[3].dir
        {
            return Err(Failure::Incomplete);
        }
        println!(
            "DONE offline records={} files={files} directories={} logical={logical} allocated={allocated} skipped={} aliases={}",
            GEO.valid / GEO.record,
            rows.len() - files,
            counts.skipped,
            counts.aliases
        );
        Ok(ExitCode::SUCCESS)
    }
}
