//! No target or path arguments. A single child receives the supervisor's
//! pinned identity and can start only after its first live heartbeat.
use crate::{Failure, Scenario, records::engine::volume, watch::Probe, worker};
use std::{
    env,
    io::{self, Write},
    process::ExitCode,
    sync::{
        Mutex,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};
use system_events::lab::{Binding, signal};

pub const READY: &str = "READY vhdx record=0";
pub const DONE: &str = "DONE vhdx record=0 bytes=1024 opens=2 short=333";
pub const STAMP: &str = "ARGUS_LAB_BINDING";
pub const PARENT: &str = "ARGUS_LAB_PARENT";

// Parent observations only. No paths, identifiers or raw event payloads.
static TRACE: Mutex<Vec<(Instant, &'static str)>> = Mutex::new(Vec::new());

pub fn mark(step: &'static str) {
    let mut trace = TRACE.lock().unwrap();
    if trace.len() < 32 && !trace.iter().any(|(_, name)| *name == step) {
        trace.push((Instant::now(), step));
    }
}

pub fn timeline() -> String {
    let trace = TRACE.lock().unwrap();
    trace
        .iter()
        .map(|(at, name)| format!("{name}={}", at.duration_since(trace[0].0).as_micros()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Sample,
    Pause,
    Revoke,
    Event,
    Stuck,
    Tail,
    Loss,
    Gap,
    GapPending,
    GapTail,
    Unbind,
    Remount,
    Reuse,
    LossRead,
}
impl Case {
    const ALL: [Self; 14] = [
        Self::Sample,
        Self::Pause,
        Self::Revoke,
        Self::Event,
        Self::Stuck,
        Self::Tail,
        Self::Loss,
        Self::Gap,
        Self::GapPending,
        Self::GapTail,
        Self::Unbind,
        Self::Remount,
        Self::Reuse,
        Self::LossRead,
    ];
    pub fn parse(arg: Option<&str>) -> Result<Self, Failure> {
        Self::ALL
            .into_iter()
            .find(|c| Some(c.name()) == arg)
            .ok_or(Failure::Arguments)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Sample => "sample",
            Self::Pause => "pause",
            Self::Revoke => "revoke",
            Self::Event => "event",
            Self::Stuck => "stuck",
            Self::Tail => "tail",
            Self::Loss => "loss",
            Self::Gap => "gap",
            Self::GapPending => "gap-pending",
            Self::GapTail => "gap-tail",
            Self::Unbind => "unbind",
            Self::Remount => "remount",
            Self::Reuse => "reuse",
            Self::LossRead => "loss-read",
        }
    }

    pub fn during_short(self) -> bool {
        matches!(
            self,
            Self::Gap
                | Self::GapPending
                | Self::Unbind
                | Self::Remount
                | Self::Reuse
                | Self::LossRead
        )
    }

    pub fn omit_marker(self) -> bool {
        matches!(self, Self::Gap | Self::GapPending | Self::GapTail)
    }
}

pub fn signal_gap(marker: &str) -> Result<(), u32> {
    signal(775, marker)?;
    signal(776, marker)
}

#[test]
fn trial_names_have_distinct_short_read_and_marker_policies() {
    for case in Case::ALL {
        assert_eq!(Case::parse(Some(case.name())), Ok(case));
    }
    for case in [Case::Remount, Case::Reuse, Case::LossRead] {
        assert!(case.during_short());
        assert!(!case.omit_marker());
    }
    assert_eq!(Case::parse(Some("reused")), Err(Failure::Arguments));
    assert_eq!(Case::parse(None), Err(Failure::Arguments));
}

pub struct Lease<'a> {
    pub binding: Binding,
    probe: &'a Probe,
    case: Case,
    resume: Mutex<Receiver<()>>,
    parent: u32,
}

impl Lease<'_> {
    pub fn check(&self) -> Result<(), u32> {
        self.probe.0.check().map_err(|_| 995u32)?;
        self.binding.verify()?;
        self.probe.0.check().map_err(|_| 995u32)
    }
    pub fn failure(&self, code: u32) -> Failure {
        match code {
            995 => self.probe.0.check().err().unwrap_or(Failure::Cancelled),
            1167 => Failure::WrongVolume,
            5 => Failure::Denied,
            _ => Failure::Read(code),
        }
    }
    pub fn checkpoint(&self) -> Result<(), u32> {
        self.check()?;
        if self.case.during_short() {
            return Ok(());
        }
        println!("{READY}");
        io::stdout().flush().map_err(|_| 31u32)?;
        match self.case {
            Case::Event | Case::Stuck => {
                signal(772, &self.binding.marker(self.parent))?;
                if self.case == Case::Stuck {
                    // No pending I/O: intentionally stop cooperating after
                    // the first real read so only the parent can reap us.
                    loop {
                        thread::park();
                    }
                }
            }
            Case::Revoke | Case::Pause => {}
            _ => return Ok(()),
        }
        loop {
            self.check()?;
            if self.case == Case::Pause && self.resume.lock().unwrap().try_recv().is_ok() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    // Called inside read_at, after the first short copy on the second handle.
    // No further disk read is allowed while waiting for the fault.
    pub fn after_short(&self, bytes: usize) -> Result<(), u32> {
        if !self.case.during_short() {
            return Ok(());
        }
        if bytes != 333 {
            return Err(13);
        }
        let ready = || {
            println!("{READY}");
            io::stdout().flush()?;
            if self.case.omit_marker() {
                signal_gap(&self.binding.marker(self.parent)).map_err(|_| io::ErrorKind::Other)?;
            } else if self.case == Case::LossRead {
                signal(777, &self.binding.marker(self.parent)).map_err(|_| io::ErrorKind::Other)?;
            }
            Ok(())
        };
        if self.case == Case::GapPending {
            return system_events::pending_read(ready).map_err(|_| 31);
        }
        ready().map_err(|_| 31u32)?;
        loop {
            self.check()?;
            thread::sleep(Duration::from_millis(10));
        }
    }
}

pub fn worker(case: Case) -> Result<ExitCode, Failure> {
    let parent = env::var(PARENT)
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|&pid| pid != 0)
        .ok_or(Failure::Denied)?;
    let stamp = env::var(STAMP).map_err(|_| Failure::Denied)?;
    let (tx, rx) = mpsc::channel();
    let (_monitor, probe) =
        worker::connection(Scenario::Normal, (case == Case::Pause).then_some(tx))?;
    let binding = Binding::for_read().map_err(Failure::Open)?;
    if binding.stamp() != stamp {
        return Err(Failure::WrongVolume);
    }
    let lease = Lease {
        binding,
        probe: &probe,
        case,
        resume: Mutex::new(rx),
        parent,
    };
    if volume::sample(&lease).is_err() {
        return Ok(ExitCode::FAILURE);
    }
    lease.check().map_err(|e| lease.failure(e))?;
    println!("{DONE}");
    Ok(ExitCode::SUCCESS)
}
