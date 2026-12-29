#![forbid(unsafe_code)]

use std::{
    io::{self, Write},
    process::ExitCode,
};

use plan::{Layout, Plan, Run};
use probe::{Access, Reader};
use watch::Monitor;

mod plan;
mod probe;
mod watch;

#[cfg(test)]
mod tests;

const VOLUME: u128 = 0xABCD_1234_0000_0001;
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
}

impl Scenario {
    fn parse() -> Result<Self, Failure> {
        let mut args = std::env::args_os().skip(1);
        let Some(arg) = args.next() else {
            return Ok(Self::Normal);
        };
        if args.next().is_some() {
            return Err(Failure::Arguments);
        }
        match arg.to_str() {
            Some("short") => Ok(Self::Short),
            Some("cancel") => Ok(Self::Cancel),
            Some("read-error") => Ok(Self::ReadError),
            Some("eof") => Ok(Self::Eof),
            Some("panic") => Ok(Self::Panic),
            Some("denied") => Ok(Self::Denied),
            Some("wrong-volume") => Ok(Self::WrongVolume),
            _ => Err(Failure::Arguments),
        }
    }
}

struct MemoryReader<'a> {
    data: &'a [u8],
    monitor: &'a Monitor,
    scenario: Scenario,
}

impl Reader for MemoryReader<'_> {
    fn access(&self) -> Access {
        Access {
            volume: if self.scenario == Scenario::WrongVolume {
                1
            } else {
                VOLUME
            },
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
    let scenario = Scenario::parse()?;
    let layout = Layout {
        volume: VOLUME,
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
    let (monitor, probe) = watch::watch();
    monitor.heartbeat();
    let result = probe.run(
        &plan,
        3,
        |_| {
            Ok(MemoryReader {
                data: &data,
                monitor: &monitor,
                scenario,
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
}

impl Failure {
    fn report(self) {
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
        };
        let mut out = io::stdout().lock();
        let _ = writeln!(
            out,
            "STOP offline stage={stage} reason={reason} code={code}"
        );
        let _ = out.flush();
    }
}
