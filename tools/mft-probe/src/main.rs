#![cfg_attr(not(all(windows, feature = "vhdx-lab")), forbid(unsafe_code))]
#![deny(unsafe_code)]

use std::{
    io::{self, Write},
    process::ExitCode,
    sync::{Arc, Once},
};

use identity::{Access, Binding, Target};
use plan::{Layout, Plan, Run};
use probe::Reader;
use watch::Monitor;

mod events;
mod identity;
#[cfg(all(windows, feature = "vhdx-lab"))]
mod lab;
mod plan;
mod probe;
mod records;
mod supervise;
mod watch;
mod worker;

#[cfg(test)]
mod tests;

// Shared by the guarded rehearsal and its memory worker. Neither side accepts
// an externally supplied binding, path, device or authorization.
const SAMPLE: Binding = Binding {
    volume: 0xABCD_1234_0000_0001,
    target: Target::Disk(8),
};
const MIB: usize = 1 << 20;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scenario {
    Normal,
    Short,
    Cancel,
    ReadError,
    Eof,
    Panic,
    Denied,
    WrongVolume,
    Slow,
    Hang,
    ErrorHang,
    Silent,
    Crash,
    Records,
    Torn,
    Blocked,
    Unbound,
    Gap,
    #[cfg(windows)]
    Pending,
}

impl Scenario {
    fn is_record_scan(self) -> bool {
        match self {
            Self::Records | Self::Torn | Self::Blocked | Self::Unbound | Self::Gap => true,
            #[cfg(windows)]
            Self::Pending => true,
            _ => false,
        }
    }

    fn parse(arg: &str, supervised: bool) -> Result<Self, Failure> {
        match arg {
            "normal" => Ok(Self::Normal),
            "short" => Ok(Self::Short),
            "cancel" => Ok(Self::Cancel),
            "read-error" => Ok(Self::ReadError),
            "eof" => Ok(Self::Eof),
            "panic" => Ok(Self::Panic),
            "denied" => Ok(Self::Denied),
            "wrong-volume" => Ok(Self::WrongVolume),
            "slow" if supervised => Ok(Self::Slow),
            "hang" if supervised => Ok(Self::Hang),
            "error-hang" if supervised => Ok(Self::ErrorHang),
            "silent" if supervised => Ok(Self::Silent),
            "crash" if supervised => Ok(Self::Crash),
            "records" if supervised => Ok(Self::Records),
            "records-torn" if supervised => Ok(Self::Torn),
            "records-blocked" if supervised => Ok(Self::Blocked),
            "records-unbound" if supervised => Ok(Self::Unbound),
            "records-gap" if supervised => Ok(Self::Gap),
            #[cfg(windows)]
            "records-pending" if supervised => Ok(Self::Pending),
            _ => Err(Failure::Arguments),
        }
    }
}

struct MemoryReader<'a> {
    data: &'a [u8],
    monitor: &'a Monitor,
    scenario: Scenario,
    entered: &'a Once,
}

impl Reader for MemoryReader<'_> {
    fn access(&self) -> Access {
        Access {
            observed: Some(if self.scenario == Scenario::WrongVolume {
                Binding {
                    volume: 1,
                    ..SAMPLE
                }
            } else {
                SAMPLE
            }),
            granted: self.scenario != Scenario::Denied,
        }
    }

    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<usize, u32> {
        let n = match self.scenario {
            Scenario::Cancel => {
                self.monitor.cancel();
                return Err(995);
            }
            Scenario::ReadError => return Err(23),
            Scenario::Eof => return Ok(0),
            Scenario::Panic => panic!("synthetic worker failure"),
            Scenario::Short => buf.len().min(4093),
            Scenario::Slow | Scenario::Hang | Scenario::ErrorHang | Scenario::Crash => {
                worker::simulate(self.scenario, self.entered, buf.len())?
            }
            _ => buf.len(),
        };
        let start = usize::try_from(offset).map_err(|_| 13u32)?;
        let bytes = self
            .data
            .get(start..)
            .and_then(|b| b.get(..n))
            .ok_or(13u32)?;
        buf[..n].copy_from_slice(bytes);
        Ok(n)
    }
}

fn run() -> Result<ExitCode, Failure> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().unwrap_or_else(|| "normal".into());
    let first = first.to_str().ok_or(Failure::Arguments)?;
    let second = args.next();
    #[cfg(all(windows, feature = "vhdx-lab"))]
    if first == "vhdx-window" && second.is_none() {
        events::lab::window()?;
        println!("WINDOW vhdx replay=775 live=776");
        return Ok(ExitCode::SUCCESS);
    }
    #[cfg(all(windows, feature = "vhdx-lab"))]
    if first == "vhdx-detached" && second.is_none() {
        system_events::lab::Binding::detached().map_err(Failure::Open)?;
        println!("DETACHED vhdx offline image creation");
        return Ok(ExitCode::SUCCESS);
    }
    #[cfg(all(windows, feature = "vhdx-lab"))]
    if first == "vhdx-pin" && second.is_none() {
        system_events::lab::Binding::pin().map_err(Failure::Open)?;
        let binding = system_events::lab::Binding::capture().map_err(Failure::Open)?;
        events::Feed::bound(binding, lab::Case::Sample)?.finish(|| false)?;
        println!("PIN vhdx image disk partition guid serial device drive ntfs=98 marker=771");
        return Ok(ExitCode::SUCCESS);
    }
    #[cfg(all(windows, feature = "vhdx-lab"))]
    if first == "vhdx-check" && second.is_none() {
        system_events::lab::Binding::for_read().map_err(Failure::Open)?;
        println!("MATCH vhdx");
        return Ok(ExitCode::SUCCESS);
    }
    #[cfg(all(windows, feature = "vhdx-lab"))]
    if matches!(first, "vhdx-lab" | "--vhdx-worker") {
        if args.next().is_some() {
            return Err(Failure::Arguments);
        }
        let case = lab::Case::parse(second.as_deref().and_then(|s| s.to_str()))?;
        return if first == "vhdx-lab" {
            supervise::lab(case)
        } else {
            lab::worker(case)
        };
    }
    if first == "monitor" && second.as_deref() == Some("windows-events".as_ref()) {
        let target = args.next().ok_or(Failure::Arguments)?;
        if args.next().is_some() {
            return Err(Failure::Arguments);
        }
        return supervise::windows(Target::parse(target.to_str().ok_or(Failure::Arguments)?)?);
    }
    if args.next().is_some() {
        return Err(Failure::Arguments);
    }
    let name = match &second {
        Some(arg) => arg.to_str().ok_or(Failure::Arguments)?,
        None => "normal",
    };
    match first {
        "monitor" => supervise::run(name),
        "--worker" if second.is_some() => sample(Scenario::parse(name, true)?, true),
        _ if second.is_none() => sample(Scenario::parse(first, false)?, false),
        _ => Err(Failure::Arguments),
    }
}

fn sample(scenario: Scenario, supervised: bool) -> Result<ExitCode, Failure> {
    let (monitor, probe) = if supervised {
        worker::connect(scenario)?
    } else {
        let (monitor, probe) = watch::watch();
        monitor.heartbeat();
        (Arc::new(monitor), probe)
    };
    if scenario.is_record_scan() {
        return records::engine::run(scenario, probe);
    }
    let layout = Layout {
        binding: SAMPLE,
        cluster: 4096,
        record: 1024,
        valid: (8 * MIB) as u64,
        volume_len: (9 * MIB) as u64,
    };
    let runs = [
        Run {
            vcn: 0,
            lcn: 2048,
            clusters: 256,
        },
        Run {
            vcn: 256,
            lcn: 0,
            clusters: 1792,
        },
    ];
    let plan = Plan::new(layout, &runs)?;
    let mut data = vec![0; layout.volume_len as usize];
    for (i, record) in data.chunks_exact_mut(layout.record).enumerate() {
        if !(7 * MIB..8 * MIB).contains(&(i * layout.record)) {
            record[..4].copy_from_slice(b"FILE");
        }
    }
    let entered = Once::new();
    let result = probe.run(
        &plan,
        3,
        |_| {
            Ok(MemoryReader {
                data: &data,
                monitor: &monitor,
                scenario,
                entered: &entered,
            })
        },
        Failure::report,
    );
    let Ok(stats) = result else {
        // The supervisor has already emitted STOP before joining workers.
        return Ok(ExitCode::FAILURE);
    };
    println!(
        "DONE offline bytes={} signatures={} blocks={}",
        stats.bytes,
        stats.signatures,
        plan.blocks.len()
    );
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    // Never forward panic payloads, OS messages, input strings or backtraces.
    std::panic::set_hook(Box::new(|_| {}));
    match std::panic::catch_unwind(run) {
        Ok(Ok(code)) => return code,
        Ok(Err(error)) => error.report(),
        Err(_) => Failure::Panic.report(),
    }
    ExitCode::FAILURE
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    Arguments,
    InvalidPlan,
    InvalidWorkers,
    Open(u32),
    Denied,
    WrongVolume,
    Read(u32),
    UnexpectedEof,
    InvalidRead,
    Spawn,
    Panic,
    Cancelled,
    Disconnected,
    Heartbeat,
    Timeout,
    Incomplete,
    Protocol,
    SupervisorPanic,
    ChildExit,
    Reap,
    StorageEvent(u32),
    EventSourceLost,
    JournalGap,
}

impl Failure {
    fn line(self) -> String {
        let (stage, reason, code) = match self {
            Self::Arguments => ("setup", "arguments", 87),
            Self::InvalidPlan => ("plan", "invalid", 13),
            Self::InvalidWorkers => ("setup", "workers", 87),
            Self::Open(code) => ("open", "io", code),
            Self::Denied => ("access", "denied", 5),
            Self::WrongVolume => ("access", "identity", 1167),
            Self::Read(code) => ("read", "io", code),
            Self::UnexpectedEof => ("read", "eof", 38),
            Self::InvalidRead => ("read", "length", 13),
            Self::Spawn => ("worker", "spawn", 31),
            Self::Panic => ("worker", "panic", 31),
            Self::Cancelled => ("monitor", "requested", 995),
            Self::Disconnected => ("monitor", "disconnected", 995),
            Self::Heartbeat => ("monitor", "heartbeat", 995),
            Self::Timeout => ("monitor", "timeout", 1460),
            Self::Incomplete => ("finish", "incomplete", 13),
            Self::Protocol => ("monitor", "protocol", 13),
            Self::SupervisorPanic => ("monitor", "panic", 31),
            Self::ChildExit => ("monitor", "exit", 31),
            Self::Reap => ("monitor", "unconfirmed", 1460),
            Self::StorageEvent(code) => ("event", "storage", code),
            Self::EventSourceLost => ("event", "source-lost", 995),
            Self::JournalGap => ("event", "gap", 15011),
        };
        format!("STOP offline stage={stage} reason={reason} code={code}")
    }

    fn report(self) {
        let mut out = io::stdout().lock();
        let _ = writeln!(out, "{}", self.line());
        let _ = out.flush();
    }
}
