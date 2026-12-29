use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    process::{Child, Command, ExitCode, ExitStatus, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

use crate::events::{Feed, Fixture, Rehearsal};
use crate::identity::Target;
#[cfg(all(windows, feature = "vhdx-lab"))]
use crate::lab::{self, Case};
use crate::{Failure, Scenario};
use pipe::{DONE, Event};

mod pipe;

const TOTAL: Duration = Duration::from_secs(4);
const PULSE: Duration = Duration::from_millis(100);
const GRACE: Duration = Duration::from_millis(400);
const REAP: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Run,
    #[cfg(all(windows, feature = "vhdx-lab"))]
    Lab(Case),
    Cancel,
    Disconnect,
    MissHeartbeat,
    SupervisorPanic,
    Inject(Fixture),
}

pub fn windows(target: Target) -> Result<ExitCode, Failure> {
    // The target never reaches the worker. Its only input is the slow memory sample.
    monitor("slow", Action::Run, Some(Feed::subscribe(target)?))
}

pub fn run(name: &str) -> Result<ExitCode, Failure> {
    if name.starts_with("records") {
        if name == "records-loss" {
            return monitor("records-gap", Action::Inject(Fixture::LogLost), None);
        }
        #[cfg(windows)]
        if name == "records-loss-pending" {
            return monitor("records-pending", Action::Inject(Fixture::LogLost), None);
        }
        if matches!(name, "records-gap" | "records-pending") {
            return monitor(name, Action::Inject(Fixture::LogGap), None);
        }
        let (fixture, guard) = match name {
            "records" | "records-torn" | "records-blocked" | "records-unbound" => {
                (name, Rehearsal::Clean)
            }
            "records-tail" => ("records", Rehearsal::TailFault),
            "records-lost" => ("records", Rehearsal::TailLoss),
            _ => return Err(Failure::Arguments),
        };
        return monitor(fixture, Action::Run, Some(guard.prepare()?));
    }
    if let Some(case) = name.strip_prefix("guard-") {
        let rehearsal = match case {
            "clean" => Rehearsal::Clean,
            "denied" => Rehearsal::Denied,
            "unbound" => Rehearsal::Unbound,
            "mismatch" => Rehearsal::Mismatch,
            "initial-fault" => Rehearsal::InitialFault,
            "initial-loss" => Rehearsal::InitialLoss,
            "tail-fault" => Rehearsal::TailFault,
            "tail-loss" => Rehearsal::TailLoss,
            "tail-stall" => Rehearsal::TailStall,
            _ => return Err(Failure::Arguments),
        };
        return monitor("normal", Action::Run, Some(rehearsal.prepare()?));
    }
    let (fixture, action) = match name {
        "cancel" => ("slow", Action::Cancel),
        "cancel-hang" => ("hang", Action::Cancel),
        "disconnect" => ("slow", Action::Disconnect),
        "miss-heartbeat" => ("slow", Action::MissHeartbeat),
        "monitor-panic" => ("hang", Action::SupervisorPanic),
        "storage-event" => ("hang", Action::Inject(Fixture::StorageEvent)),
        "event-source-lost" => ("hang", Action::Inject(Fixture::EventSourceLost)),
        "event-noise" => ("slow", Action::Inject(Fixture::EventNoise)),
        "log-fault" => ("hang", Action::Inject(Fixture::LogFault)),
        "log-volume" => ("hang", Action::Inject(Fixture::LogVolume)),
        "log-lost" => ("hang", Action::Inject(Fixture::LogLost)),
        "log-stall" => ("hang", Action::Inject(Fixture::LogStall)),
        "log-noise" => ("slow", Action::Inject(Fixture::LogNoise)),
        "log-template" => ("hang", Action::Inject(Fixture::LogTemplate)),
        "log-missing-identity" => ("slow", Action::Inject(Fixture::LogMissingIdentity)),
        "log-delayed-fault" => ("hang", Action::Inject(Fixture::LogDelayedFault)),
        "log-cooperative" => ("slow", Action::Inject(Fixture::LogFault)),
        "log-burst-fault" => ("hang", Action::Inject(Fixture::LogBurstFault)),
        "log-corrupt" => ("hang", Action::Inject(Fixture::LogCorrupt)),
        "log-mixed-noise" => ("slow", Action::Inject(Fixture::LogMixedNoise)),
        _ => (name, Action::Run),
    };
    monitor(fixture, action, None)
}

fn monitor(fixture: &str, action: Action, feed: Option<Feed>) -> Result<ExitCode, Failure> {
    let done = if Scenario::parse(fixture, true)?.is_record_scan() {
        crate::records::DONE
    } else {
        DONE
    };
    let mut command = Command::new(std::env::current_exe().map_err(|_| Failure::Spawn)?);
    command.args(["--worker", fixture]);
    launch(command, action, feed, done)
}

#[cfg(all(windows, feature = "vhdx-lab"))]
pub fn lab(case: Case) -> Result<ExitCode, Failure> {
    lab::mark("start");
    let binding = system_events::lab::Binding::for_read().map_err(Failure::Open)?;
    binding.require_notice().map_err(Failure::Open)?;
    let mut feed = Feed::bound(binding.clone(), case)?;
    binding.verify().map_err(Failure::Open)?;
    feed.poll()?;
    lab::mark("bound");
    println!("BOUND vhdx image disk partition guid serial device drive ntfs=98 marker=771");
    let mut command = Command::new(std::env::current_exe().map_err(|_| Failure::Spawn)?);
    command
        .args(["--vhdx-worker", case.name()])
        .env(lab::STAMP, binding.stamp())
        .env(lab::PARENT, std::process::id().to_string());
    launch(command, Action::Lab(case), Some(feed), lab::DONE)
}

fn launch(
    mut command: Command,
    action: Action,
    feed: Option<Feed>,
    done: &'static str,
) -> Result<ExitCode, Failure> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::Spawn)?;
    let (input, events) = match pipe::connect(&mut child, done) {
        Ok(pipes) => pipes,
        Err(_) => {
            let _ = child.kill();
            if reap_until(&mut child, Instant::now() + REAP).is_none() {
                Failure::Reap.report();
                return Ok(ExitCode::from(2));
            }
            return Err(Failure::Spawn);
        }
    };
    let mut session = Session::new(action, input, feed);
    // Dropping Child during unwinding would abandon the worker. Keep the
    // handle outside the unwind boundary and avoid re-entering a failed loop.
    let status = catch_unwind(AssertUnwindSafe(|| session.watch(&mut child, &events)))
        .unwrap_or_else(|_| {
            session.fail(Failure::SupervisorPanic);
            reap_until(&mut child, session.deadline).or_else(|| session.force(&mut child))
        });
    if session.complete(status)
        && let Some(feed) = session.feed.take()
        && let Err(reason) = feed.finish(|| matches!(events.try_recv(), Ok(Event::Cancel)))
    {
        session.fail(reason);
    }
    Ok(session.report(status, done))
}

fn reap_until(child: &mut Child, until: Instant) -> Option<ExitStatus> {
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        let left = until.checked_duration_since(Instant::now())?;
        thread::sleep(POLL.min(left));
    }
}

struct Session {
    action: Action,
    input: Option<Sender<u8>>,
    feed: Option<Feed>,
    pulse: Option<Instant>,
    deadline: Instant,
    ready: bool,
    closed: bool,
    terminal: Option<Result<(), Failure>>,
    failure: Option<Failure>,
    forced: bool,
    #[cfg(all(windows, feature = "vhdx-lab"))]
    resume: Option<Instant>,
}

impl Session {
    fn mark(&self, _step: &'static str) {
        #[cfg(all(windows, feature = "vhdx-lab"))]
        if matches!(self.action, Action::Lab(_)) {
            lab::mark(_step);
        }
    }

    fn new(action: Action, input: Sender<u8>, feed: Option<Feed>) -> Self {
        let now = Instant::now();
        Self {
            action,
            input: Some(input),
            feed,
            pulse: Some(now),
            deadline: now + TOTAL,
            ready: false,
            closed: false,
            terminal: None,
            failure: None,
            forced: false,
            #[cfg(all(windows, feature = "vhdx-lab"))]
            resume: None,
        }
    }

    // Closing the only sender also closes the worker's stdin. A STOP or
    // another cancel cannot restart the grace period.
    fn stop(&mut self, cancel: bool) {
        if let Some(input) = self.input.take() {
            if cancel {
                self.mark("stop-request");
                let _ = input.send(b'C');
            }
            self.pulse = None;
            self.deadline = Instant::now() + GRACE;
        }
    }

    fn handle(&mut self, event: Event) {
        match event {
            Event::Ready if !self.ready && self.terminal.is_none() => {
                self.ready = true;
                match self.action {
                    Action::Run => {}
                    #[cfg(all(windows, feature = "vhdx-lab"))]
                    Action::Lab(case) => match case {
                        Case::Revoke => self.fail(Failure::Cancelled),
                        Case::Pause => self.resume = Some(Instant::now() + Duration::from_secs(1)),
                        case if case.during_short() => {
                            use std::io::{self, Write};
                            self.mark("short");
                            println!(
                                "SHORT vhdx record=0 bytes=333 pending={}",
                                case == Case::GapPending
                            );
                            if io::stdout().flush().is_err() {
                                self.fail(Failure::Disconnected);
                            }
                        }
                        _ => {}
                    },
                    Action::Cancel => self.handle(Event::Cancel),
                    Action::Disconnect => self.stop(false),
                    Action::MissHeartbeat => self.pulse = None,
                    Action::SupervisorPanic => panic!("synthetic monitor failure"),
                    Action::Inject(script) => match script.start() {
                        Ok(feed) => self.feed = Some(feed),
                        Err(reason) => self.fail(reason),
                    },
                }
            }
            Event::Cancel => self.fail(Failure::Cancelled),
            Event::Terminal(result) if self.terminal.is_none() => {
                #[cfg(all(windows, feature = "vhdx-lab"))]
                if matches!(self.action, Action::Lab(_))
                    && result.is_ok()
                    && (!self.ready || self.resume.is_some())
                {
                    self.fail(Failure::Protocol);
                }
                self.terminal = Some(result);
                if let Err(reason) = result {
                    self.mark("notified");
                    self.mark("fault-observed");
                    self.failure.get_or_insert(reason);
                } else {
                    self.mark("done");
                }
                self.stop(false);
            }
            Event::Closed => {
                self.closed = true;
                if self.terminal.is_none() {
                    self.failure.get_or_insert(Failure::ChildExit);
                }
                self.stop(false);
            }
            _ => self.fail(Failure::Protocol),
        }
    }

    fn fail(&mut self, reason: Failure) {
        self.mark("fault-observed");
        self.failure.get_or_insert(reason);
        self.stop(true);
    }

    fn force(&mut self, child: &mut Child) -> Option<ExitStatus> {
        self.mark("kill-request");
        self.forced = child.kill().is_ok();
        self.mark(if self.forced {
            "kill-accepted"
        } else {
            "kill-failed"
        });
        let status = reap_until(child, Instant::now() + REAP);
        if status.is_some() {
            self.mark("exit-confirmed");
        }
        status
    }

    fn check_work_deadline(&mut self) {
        if self.input.is_some() && Instant::now() >= self.deadline {
            self.fail(Failure::Timeout);
        }
    }

    fn poll(&mut self, events: &Receiver<Event>) {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        let event = events.recv_timeout(POLL.min(remaining));
        // A late DONE cannot replace the work deadline with a fresh grace period.
        self.check_work_deadline();
        match event {
            Ok(event) => self.handle(event),
            Err(RecvTimeoutError::Disconnected) => {
                if !self.closed {
                    self.handle(Event::Invalid);
                }
                thread::sleep(POLL);
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }

    fn watch(&mut self, child: &mut Child, events: &Receiver<Event>) -> Option<ExitStatus> {
        let mut exited = None;
        loop {
            if let Some(feed) = &mut self.feed
                && let Err(reason) = feed.poll()
            {
                self.fail(reason);
                self.feed = None;
            }
            if exited.is_none() {
                match child.try_wait() {
                    Ok(status) => {
                        if status.is_some() {
                            self.mark("exit-confirmed");
                        }
                        exited = status;
                    }
                    Err(_) => self.fail(Failure::ChildExit),
                }
            }
            // Never emit another heartbeat after the absolute work deadline.
            self.check_work_deadline();
            let now = Instant::now();
            if self.input.is_none() && now >= self.deadline {
                if exited.is_some() {
                    self.failure.get_or_insert(if self.closed {
                        Failure::Timeout
                    } else {
                        Failure::Protocol
                    });
                    return exited;
                }
                self.failure.get_or_insert(Failure::Timeout);
                return self.force(child);
            }
            if exited.is_some() && self.closed {
                return exited;
            }
            #[cfg(all(windows, feature = "vhdx-lab"))]
            if self.resume.is_some_and(|due| now >= due)
                && let Some(input) = &self.input
            {
                self.resume = None;
                if input.send(b'R').is_err() {
                    self.fail(Failure::Disconnected);
                }
            }
            if self.pulse.is_some_and(|due| now >= due)
                && let Some(input) = &self.input
            {
                let _ = input.send(b'H');
                self.pulse = Some(now + PULSE);
            }
            self.poll(events);
        }
    }

    fn complete(&self, status: Option<ExitStatus>) -> bool {
        let allowed = match self.action {
            #[cfg(all(windows, feature = "vhdx-lab"))]
            Action::Lab(Case::Sample | Case::Pause | Case::Tail | Case::Loss | Case::GapTail) => {
                self.ready && self.resume.is_none()
            }
            _ => self.action == Action::Run,
        };
        (allowed
            || (self.ready
                && matches!(
                    self.action,
                    Action::Inject(
                        Fixture::EventNoise
                            | Fixture::LogNoise
                            | Fixture::LogMissingIdentity
                            | Fixture::LogMixedNoise,
                    )
                )))
            && self.failure.is_none()
            && self.terminal == Some(Ok(()))
            && self.closed
            && status.is_some_and(|s| s.success())
    }

    fn report(self, status: Option<ExitStatus>, done: &str) -> ExitCode {
        let success = self.complete(status);
        let line = if success {
            done.to_owned()
        } else {
            self.failure.unwrap_or(Failure::ChildExit).line()
        };
        #[cfg(all(windows, feature = "vhdx-lab"))]
        let line = if matches!(self.action, Action::Lab(_)) {
            if status.is_some() {
                self.mark("exit-confirmed");
            }
            println!("TRACE us {}", lab::timeline());
            line.replace("STOP offline", "STOP vhdx")
        } else {
            line
        };
        println!(
            "{line} notified={} {}",
            matches!(self.terminal, Some(Err(_))),
            exit_fields(self.forced, status),
        );
        self.exit_code(status)
    }

    fn exit_code(&self, status: Option<ExitStatus>) -> ExitCode {
        if status.is_none() {
            ExitCode::from(2)
        } else if self.complete(status) {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

fn exit_fields(forced: bool, status: Option<ExitStatus>) -> String {
    let exit = status
        .and_then(|s| s.code())
        .map_or_else(|| "unknown".to_owned(), |code| code.to_string());
    format!("forced={forced} exited={} child={exit}", status.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn an_unconfirmed_exit_is_distinct_from_a_successful_kill_request() {
        let (input, _) = mpsc::channel();
        let mut session = Session::new(Action::Run, input, None);
        session.fail(Failure::StorageEvent(51));
        for forced in [false, true] {
            session.forced = forced;
            assert_eq!(session.exit_code(None), ExitCode::from(2));
            assert_eq!(
                session.exit_code(Some(ExitStatus::default())),
                ExitCode::FAILURE
            );
            assert_eq!(session.failure, Some(Failure::StorageEvent(51)));
        }
    }

    #[test]
    fn binding_change_gap_and_subscription_loss_keep_first_error_and_one_stop_request() {
        for [first, next, last] in crate::tests::fault_orders([
            Failure::WrongVolume,
            Failure::JournalGap,
            Failure::EventSourceLost,
        ]) {
            for terminal in [None, Some(Ok(())), Some(Err(last))] {
                let (input, commands) = mpsc::channel();
                let mut session = Session::new(Action::Run, input, None);
                session.fail(first);
                let grace = session.deadline;
                session.fail(next);
                session.fail(last);
                if let Some(result) = terminal {
                    session.handle(Event::Terminal(result));
                }
                session.handle(Event::Closed);
                assert_eq!(commands.try_iter().collect::<Vec<_>>(), [b'C']);
                assert!(session.pulse.is_none());
                assert_eq!(session.failure, Some(first));
                assert_eq!(session.deadline, grace);
                for forced in [false, true] {
                    session.forced = forced;
                    assert_eq!(session.exit_code(None), ExitCode::from(2));
                    assert_eq!(
                        session.exit_code(Some(ExitStatus::default())),
                        ExitCode::FAILURE
                    );
                }
            }
        }
    }

    #[test]
    fn report_separates_termination_request_from_confirmed_exit() {
        assert_eq!(
            exit_fields(true, None),
            "forced=true exited=false child=unknown"
        );
        assert_eq!(
            exit_fields(true, Some(ExitStatus::default())),
            "forced=true exited=true child=0"
        );
        assert_eq!(
            exit_fields(false, Some(ExitStatus::default())),
            "forced=false exited=true child=0"
        );
    }

    #[test]
    fn missing_terminal_record_is_latched_before_later_source_loss() {
        let (input, _) = mpsc::channel();
        let mut session = Session::new(Action::Run, input, None);
        session.handle(Event::Closed);
        let grace = session.deadline;
        session.fail(Failure::EventSourceLost);
        assert_eq!(session.failure, Some(Failure::ChildExit));
        assert_eq!(session.deadline, grace);
    }

    #[test]
    fn late_success_and_further_events_cannot_reset_either_deadline() {
        let (input, commands) = mpsc::channel();
        let mut session = Session::new(Action::Run, input, None);
        let (tx, events) = mpsc::channel();
        session.deadline = Instant::now();
        tx.send(Event::Terminal(Ok(()))).unwrap();
        session.poll(&events);
        assert_eq!(commands.try_recv().unwrap(), b'C');
        let grace = session.deadline;
        session.handle(Event::Cancel);
        session.handle(Event::Closed);
        assert_eq!(session.failure, Some(Failure::Timeout));
        assert_eq!(session.deadline, grace);
        assert!(!session.complete(Some(ExitStatus::default())));
    }

    #[test]
    fn requires_one_terminal_record_eof_and_confirmed_success() {
        let (input, _) = mpsc::channel();
        let mut session = Session::new(Action::Run, input, None);
        let status = Some(ExitStatus::default());
        assert!(!session.complete(status));
        session.handle(Event::Terminal(Ok(())));
        assert!(!session.complete(status));
        session.handle(Event::Closed);
        assert!(!session.complete(None));
        #[cfg(windows)]
        {
            use std::os::windows::process::ExitStatusExt;
            assert!(!session.complete(Some(ExitStatus::from_raw(23))));
        }
        assert!(session.complete(status));
        session.handle(Event::Terminal(Ok(())));
        assert_eq!(session.failure, Some(Failure::Protocol));
        assert!(!session.complete(status));
    }

    #[test]
    fn matching_storage_event_stops_and_keeps_the_first_cause() {
        let (input, commands) = mpsc::channel();
        let mut session = Session::new(Action::Run, input, None);
        session.fail(Failure::StorageEvent(1117));
        let grace = session.deadline;
        session.fail(Failure::EventSourceLost);
        assert_eq!(commands.try_recv().unwrap(), b'C');
        session.handle(Event::Terminal(Err(Failure::Read(23))));
        assert_eq!(session.failure, Some(Failure::StorageEvent(1117)));
        assert_eq!(session.terminal, Some(Err(Failure::Read(23))));
        assert_eq!(session.deadline, grace);
        assert!(commands.try_recv().is_err());
    }

    #[test]
    fn a_read_error_precedes_later_source_faults_and_loss() {
        let (input, _) = mpsc::channel();
        let mut session = Session::new(Action::Run, input, None);
        session.handle(Event::Terminal(Err(Failure::Read(23))));
        let grace = session.deadline;
        session.fail(Failure::StorageEvent(51));
        session.fail(Failure::EventSourceLost);
        assert_eq!(session.failure, Some(Failure::Read(23)));
        assert_eq!(session.deadline, grace);
    }
}
