use std::{
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};

use crate::Failure;

pub struct Monitor(Arc<Control>);
pub struct Probe(pub(super) Arc<Control>);

pub(super) struct Control {
    state: Mutex<State>,
    changed: Condvar,
    interval: Duration,
}

struct State {
    deadline: Instant,
    heartbeat_due: Option<Instant>,
    failure: Option<Failure>,
    finished: usize,
}

pub fn watch() -> (Monitor, Probe) {
    with_limits(Duration::from_secs(2), Duration::from_secs(600))
}

pub(super) fn with_limits(interval: Duration, timeout: Duration) -> (Monitor, Probe) {
    let control = Arc::new(Control {
        state: Mutex::new(State {
            deadline: Instant::now() + timeout,
            heartbeat_due: None,
            failure: None,
            finished: 0,
        }),
        changed: Condvar::new(),
        interval,
    });
    (Monitor(control.clone()), Probe(control))
}

impl Monitor {
    pub fn cancel(&self) {
        self.0.stop(Failure::Cancelled);
    }

    pub fn disconnect(&self) {
        self.0.stop(Failure::Disconnected);
    }

    pub fn wait_for_stop(&self) {
        // The process backstop stays armed even while the probe joins readers.
        let _ = self.0.wait_until(None);
    }

    pub fn heartbeat(&self) {
        let mut state = self.0.state.lock().unwrap();
        let now = Instant::now();
        // A late pulse must not revive an expired session.
        if state.heartbeat_due.is_some() && state.check(now).is_err() {
            self.0.changed.notify_all();
            return;
        }
        state.heartbeat_due = Some(now + self.0.interval);
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        self.disconnect();
    }
}

impl State {
    fn check(&mut self, now: Instant) -> Result<Instant, Failure> {
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        let due = self.heartbeat_due.unwrap_or(now);
        let until = due.min(self.deadline);
        if now < until {
            return Ok(until);
        }
        let reason = if due < self.deadline {
            Failure::Heartbeat
        } else {
            Failure::Timeout
        };
        self.failure = Some(reason);
        Err(reason)
    }
}

impl Control {
    pub fn check(&self) -> Result<(), Failure> {
        self.state.lock().unwrap().check(Instant::now()).map(|_| ())
    }

    pub fn stop(&self, reason: Failure) {
        self.state.lock().unwrap().failure.get_or_insert(reason);
        self.changed.notify_all();
    }

    pub fn finished(&self) {
        self.state.lock().unwrap().finished += 1;
        self.changed.notify_all();
    }

    pub fn wait(&self, workers: usize) -> Result<(), Failure> {
        self.wait_until(Some(workers))
    }

    fn wait_until(&self, workers: Option<usize>) -> Result<(), Failure> {
        let mut state = self.state.lock().unwrap();
        loop {
            let now = Instant::now();
            let until = state.check(now)?;
            if workers == Some(state.finished) {
                return Ok(());
            }
            (state, _) = self.changed.wait_timeout(state, until - now).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renewed_pulse_extends_only_the_heartbeat_deadline() {
        let (monitor, probe) = watch();
        monitor.heartbeat();
        let mut state = probe.0.state.lock().unwrap();
        let deadline = state.deadline;
        let old = Instant::now() + Duration::from_secs(1);
        state.heartbeat_due = Some(old);
        drop(state);
        monitor.heartbeat();
        let mut state = probe.0.state.lock().unwrap();
        assert!(state.check(old).is_ok());
        assert_eq!(state.deadline, deadline);
    }

    #[test]
    fn pulse_arriving_after_expiry_cannot_hide_the_gap() {
        let (monitor, probe) = watch();
        monitor.heartbeat();
        probe.0.state.lock().unwrap().heartbeat_due = Some(Instant::now());
        monitor.heartbeat();
        assert_eq!(probe.0.check(), Err(Failure::Heartbeat));
    }
}
