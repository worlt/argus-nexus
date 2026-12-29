use std::{
    process::{Child, Command, ExitCode, ExitStatus, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

use crate::events::{Feed, Fixture, Target};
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
    Cancel,
    Disconnect,
    MissHeartbeat,
    Inject(Fixture),
}

pub fn windows(target: Target) -> Result<ExitCode, Failure> {
    // The target never reaches the worker. Its only input is the slow memory sample.
    monitor("slow", Action::Run, Some(Feed::subscribe(target)?))
}

pub fn run(name: &str) -> Result<ExitCode, Failure> {
    let (fixture, action) = match name {
        "cancel" => ("slow", Action::Cancel),
        "cancel-hang" => ("hang", Action::Cancel),
        "disconnect" => ("slow", Action::Disconnect),
        "miss-heartbeat" => ("slow", Action::MissHeartbeat),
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
        _ => (name, Action::Run),
    };
    monitor(fixture, action, None)
}

fn monitor(fixture: &str, action: Action, feed: Option<Feed>) -> Result<ExitCode, Failure> {
    Scenario::parse(fixture, true)?;
    let mut child = Command::new(std::env::current_exe().map_err(|_| Failure::Spawn)?)
        .args(["--worker", fixture])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Failure::Spawn)?;
    let (input, events) = match pipe::connect(&mut child) {
        Ok(pipes) => pipes,
        Err(_) => {
            let _ = child.kill();
            if reap(&mut child).is_none() {
                Failure::Reap.report();
                return Ok(ExitCode::from(2));
            }
            return Err(Failure::Spawn);
        }
    };
    let mut session = Session::new(action, input, feed);
    let status = session.watch(&mut child, events);
    if session.complete(status)
        && let Some(feed) = session.feed.take()
        && let Err(reason) = feed.finish()
    {
        session.fail(reason);
    }
    Ok(session.report(status))
}

fn reap(child: &mut Child) -> Option<ExitStatus> {
    let until = Instant::now() + REAP;
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        if Instant::now() >= until {
            return None;
        }
        thread::sleep(POLL);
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
}

impl Session {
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
        }
    }

    // Closing the only sender also closes the worker's stdin. A STOP or
    // another cancel cannot restart the grace period.
    fn stop(&mut self, cancel: bool) {
        if let Some(input) = self.input.take() {
            if cancel {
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
                    Action::Cancel => self.handle(Event::Cancel),
                    Action::Disconnect => self.stop(false),
                    Action::MissHeartbeat => self.pulse = None,
                    Action::Inject(script) => match script.start() {
                        Ok(feed) => self.feed = Some(feed),
                        Err(reason) => self.fail(reason),
                    },
                }
            }
            Event::Cancel => self.fail(Failure::Cancelled),
            Event::Terminal(result) if self.terminal.is_none() => {
                self.terminal = Some(result);
                if let Err(reason) = result {
                    self.failure.get_or_insert(reason);
                }
                self.stop(false);
            }
            Event::Closed => {
                self.closed = true;
                self.stop(false);
            }
            _ => self.fail(Failure::Protocol),
        }
    }

    fn fail(&mut self, reason: Failure) {
        self.failure.get_or_insert(reason);
        self.stop(true);
    }

    fn poll(&mut self, events: &Receiver<Event>) {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        let event = events.recv_timeout(POLL.min(remaining));
        // A late DONE cannot replace the work deadline with a fresh grace period.
        if self.input.is_some() && Instant::now() >= self.deadline {
            self.fail(Failure::Timeout);
        }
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

    fn watch(&mut self, child: &mut Child, events: Receiver<Event>) -> Option<ExitStatus> {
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
                    Ok(status) => exited = status,
                    Err(_) => self.fail(Failure::ChildExit),
                }
            }
            if exited.is_some() && self.closed {
                return exited;
            }
            let now = Instant::now();
            if self.input.is_none() && now >= self.deadline {
                if exited.is_some() {
                    self.failure.get_or_insert(Failure::Protocol);
                    return exited;
                }
                self.failure.get_or_insert(Failure::Timeout);
                self.forced = child.kill().is_ok();
                return reap(child);
            }
            if self.pulse.is_some_and(|due| now >= due)
                && let Some(input) = &self.input
            {
                let _ = input.send(b'H');
                self.pulse = Some(now + PULSE);
            }
            self.poll(&events);
        }
    }

    fn complete(&self, status: Option<ExitStatus>) -> bool {
        (self.action == Action::Run
            || (self.ready
                && matches!(
                    self.action,
                    Action::Inject(
                        Fixture::EventNoise | Fixture::LogNoise | Fixture::LogMissingIdentity,
                    )
                )))
            && self.failure.is_none()
            && self.terminal == Some(Ok(()))
            && self.closed
            && status.is_some_and(|s| s.success())
    }

    fn report(self, status: Option<ExitStatus>) -> ExitCode {
        let success = self.complete(status);
        let line = if success {
            DONE.to_owned()
        } else {
            self.failure.unwrap_or(Failure::ChildExit).line()
        };
        let exit = status
            .and_then(|s| s.code())
            .map_or_else(|| "unknown".to_owned(), |code| code.to_string());
        println!(
            "{line} notified={} forced={} exited={} child={exit}",
            matches!(self.terminal, Some(Err(_))),
            self.forced,
            status.is_some(),
        );
        if status.is_none() {
            ExitCode::from(2)
        } else if success {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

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
