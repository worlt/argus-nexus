use std::{
    io::{self, Read, Write},
    sync::{Arc, Once, mpsc},
    thread,
    time::Duration,
};

use crate::{
    Failure, Scenario,
    watch::{self, Monitor, Probe},
};

const LEASE: Duration = Duration::from_millis(800);
const BACKSTOP: Duration = Duration::from_secs(2);
pub const READY: &str = "READY offline";

pub fn connect(scenario: Scenario) -> Result<(Arc<Monitor>, Probe), Failure> {
    connection(scenario, None)
}

pub(super) fn connection(
    scenario: Scenario,
    mut resume: Option<mpsc::Sender<()>>,
) -> Result<(Arc<Monitor>, Probe), Failure> {
    let (monitor, probe) = watch::with_limits(LEASE, Duration::from_secs(8));
    let monitor = Arc::new(monitor);
    let control = monitor.clone();
    let (start, first) = mpsc::channel();
    // Never join a thread blocked on stdin. The worker owns no subprocesses.
    thread::Builder::new()
        .spawn(move || {
            let mut input = io::stdin().lock();
            let mut start = Some(start);
            loop {
                let mut cmd = [0];
                if input.read_exact(&mut cmd).is_err() {
                    control.disconnect();
                    break;
                }
                match cmd[0] {
                    b'H' => {
                        control.heartbeat();
                        if let Some(tx) = start.take() {
                            let _ = tx.send(());
                        }
                    }
                    b'C' => {
                        control.cancel();
                        break;
                    }
                    b'R' if resume.is_some() => {
                        let _ = resume.take().unwrap().send(());
                    }
                    _ => {
                        control.disconnect();
                        break;
                    }
                }
            }
            if let Some(tx) = start {
                let _ = tx.send(());
            }
        })
        .map_err(|_| Failure::Spawn)?;
    first
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| Failure::Heartbeat)?;
    probe.0.check()?;

    // If the parent itself disappears, a stuck reader cannot keep this
    // synthetic process alive indefinitely. Normally the parent reaps first.
    let guard = monitor.clone();
    thread::Builder::new()
        .spawn(move || {
            guard.wait_for_stop();
            thread::sleep(BACKSTOP);
            std::process::exit(2);
        })
        .map_err(|_| Failure::Spawn)?;
    if scenario == Scenario::Silent {
        // Simulate a supervisor stuck before it can publish even a STOP.
        hang();
    }
    Ok((monitor, probe))
}

fn hang() -> ! {
    loop {
        thread::park();
    }
}

pub fn simulate(scenario: Scenario, entered: &Once, len: usize) -> Result<usize, u32> {
    let mut first = false;
    entered.call_once(|| {
        first = true;
        println!("{READY}");
        let _ = io::stdout().flush();
    });
    match scenario {
        Scenario::Slow => {
            // 32 short reads for the largest block, spanning multiple leases.
            thread::sleep(Duration::from_millis(60));
            Ok(len.min(128 * 1024))
        }
        Scenario::ErrorHang if !first => Err(23),
        Scenario::ErrorHang | Scenario::Hang => hang(),
        Scenario::Crash if first => std::process::exit(23),
        Scenario::Crash => hang(),
        _ => unreachable!(),
    }
}
