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
    time::Duration,
};
use system_events::lab::{Binding, signal};

pub const READY: &str = "READY vhdx record=0";
pub const DONE: &str = "DONE vhdx record=0 bytes=1024 opens=2 short=333";
pub const STAMP: &str = "ARGUS_LAB_BINDING";
pub const PARENT: &str = "ARGUS_LAB_PARENT";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Sample,
    Pause,
    Revoke,
    Event,
    Stuck,
    Tail,
    Loss,
}
impl Case {
    const ALL: [Self; 7] = [
        Self::Sample,
        Self::Pause,
        Self::Revoke,
        Self::Event,
        Self::Stuck,
        Self::Tail,
        Self::Loss,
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
        }
    }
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
    let binding = Binding::capture().map_err(Failure::Open)?;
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
