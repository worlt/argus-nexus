use std::{
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use super::{SourceEvent, classify, log::Target};
use crate::Failure;

const CAPACITY: usize = 8;
#[cfg(any(windows, test))]
const START: Duration = Duration::from_secs(2);
const LEASE: Duration = Duration::from_millis(500);

enum Message {
    Poll(Instant, Option<SourceEvent>),
    Finished,
}

pub struct Feed {
    rx: Receiver<Message>,
    finish: Sender<()>,
    due: Instant,
}

impl Feed {
    // The producer alone owns the sender. Failed setup, stale subscriptions,
    // rendering errors, and unexpected thread exits all disconnect the feed.
    pub(super) fn spawn<F>(
        open: impl FnOnce() -> Result<F, ()> + Send + 'static,
    ) -> Result<Self, Failure>
    where
        F: FnMut() -> Result<Option<SourceEvent>, ()>,
    {
        let (tx, rx) = mpsc::sync_channel(CAPACITY);
        let (finish, request) = mpsc::channel();
        thread::Builder::new()
            .spawn(move || {
                let Ok(mut next) = open() else { return };
                let mut finishing = false;
                loop {
                    if !finishing {
                        match request.try_recv() {
                            Ok(()) => finishing = true,
                            Err(TryRecvError::Disconnected) => return,
                            Err(TryRecvError::Empty) => {}
                        }
                    }
                    let Ok(event) = next() else { return };
                    if finishing && event.is_none() {
                        drop(next);
                        let _ = tx.send(Message::Finished);
                        return;
                    }
                    if tx.send(Message::Poll(Instant::now(), event)).is_err() {
                        return;
                    }
                }
            })
            .map_err(|_| Failure::EventSourceLost)?;
        Ok(Self {
            rx,
            finish,
            due: Instant::now() + LEASE,
        })
    }

    #[cfg(windows)]
    pub fn subscribe(target: Target) -> Result<Self, Failure> {
        use super::log;

        let feed = Self::spawn(move || {
            let mut subscription =
                system_events::Subscription::open(&log::query()).map_err(|_| ())?;
            Ok(move || {
                subscription
                    .next_xml()
                    .map_err(|_| ())?
                    .as_deref()
                    .map(|xml| log::decode(xml, target))
                    .transpose()
            })
        })?;
        feed.ready()
    }

    #[cfg(not(windows))]
    pub fn subscribe(_: Target) -> Result<Self, Failure> {
        Err(Failure::EventSourceLost)
    }

    // Require a successful check (even on an idle log) before spawning a worker.
    #[cfg(any(windows, test))]
    fn ready(mut self) -> Result<Self, Failure> {
        self.due = Instant::now() + START;
        let message = self
            .rx
            .recv_timeout(START)
            .map_err(|_| Failure::EventSourceLost)?;
        self.accept(message)?;
        Ok(self)
    }

    fn accept(&mut self, message: Message) -> Result<(), Failure> {
        let Message::Poll(at, event) = message else {
            return Err(Failure::EventSourceLost);
        };
        // A producer that resumes after its deadline cannot erase a gap.
        if at >= self.due {
            return Err(Failure::EventSourceLost);
        }
        if let Some(failure) = event.and_then(classify) {
            return Err(failure);
        }
        self.due = at + LEASE;
        Ok(())
    }

    pub fn poll(&mut self) -> Result<(), Failure> {
        // Do not let a busy source starve the supervisor's deadlines or pulses.
        for _ in 0..CAPACITY {
            match self.rx.try_recv() {
                Ok(message) => self.accept(message)?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Err(Failure::EventSourceLost),
            }
        }
        if Instant::now() >= self.due {
            return Err(Failure::EventSourceLost);
        }
        Ok(())
    }

    // Only wait after confirmed worker exit. A queued fault wins over source
    // disconnection, and a final healthy idle check is required for success.
    pub fn finish(mut self) -> Result<(), Failure> {
        let _ = self.finish.send(());
        let end = Instant::now() + LEASE;
        loop {
            let left = end
                .min(self.due)
                .checked_duration_since(Instant::now())
                .ok_or(Failure::EventSourceLost)?;
            let message = self
                .rx
                .recv_timeout(left)
                .map_err(|_| Failure::EventSourceLost)?;
            if matches!(message, Message::Finished) {
                return Ok(());
            }
            self.accept(message)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_or_first_poll_failure_never_grants_readiness() {
        let unopened = Feed::spawn::<fn() -> Result<Option<SourceEvent>, ()>>(|| Err(())).unwrap();
        let broken = Feed::spawn(|| Ok(|| Err(()))).unwrap();
        for feed in [unopened, broken] {
            assert_eq!(feed.ready().err(), Some(Failure::EventSourceLost));
        }
        let fault = Feed::spawn(|| Ok(|| Ok(Some(SourceEvent::WindowsFault(7))))).unwrap();
        assert_eq!(fault.ready().err(), Some(Failure::StorageEvent(7)));
    }

    #[test]
    fn a_late_health_report_cannot_rearm_an_expired_feed() {
        let mut feed = Feed::spawn(|| Ok(|| Ok(None))).unwrap();
        let late = Message::Poll(feed.due, None);
        assert_eq!(feed.accept(late), Err(Failure::EventSourceLost));
    }

    #[test]
    fn final_check_rejects_queued_faults_and_unexpected_disconnects() {
        for (event, expected) in [
            (
                Ok(Some(SourceEvent::WindowsFault(153))),
                Failure::StorageEvent(153),
            ),
            (Err(()), Failure::EventSourceLost),
        ] {
            let feed = Feed::spawn(move || {
                let mut stream = [Ok(None), event].into_iter();
                Ok(move || stream.next().unwrap_or(Err(())))
            })
            .unwrap()
            .ready()
            .unwrap();
            assert_eq!(feed.finish(), Err(expected));
        }
    }

    #[test]
    fn final_check_processes_a_fault_delayed_after_shutdown_was_requested() {
        let (started, wait) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let feed = Feed::spawn(move || {
            let mut step = 0;
            Ok(move || {
                step += 1;
                match step {
                    1 => Ok(None),
                    2 => {
                        started.send(()).unwrap();
                        resume.recv().unwrap();
                        Ok(Some(SourceEvent::WindowsFault(51)))
                    }
                    _ => Ok(None),
                }
            })
        })
        .unwrap()
        .ready()
        .unwrap();
        wait.recv_timeout(Duration::from_secs(1)).unwrap();
        let result = thread::spawn(move || feed.finish());
        thread::sleep(Duration::from_millis(20));
        release.send(()).unwrap();
        assert_eq!(result.join().unwrap(), Err(Failure::StorageEvent(51)));
    }

    #[test]
    fn a_fault_arriving_after_the_health_lease_is_still_fail_safe() {
        let mut feed = Feed::spawn(|| Ok(|| Ok(None))).unwrap();
        let late = Message::Poll(feed.due, Some(SourceEvent::WindowsFault(51)));
        assert_eq!(feed.accept(late), Err(Failure::EventSourceLost));
    }

    #[test]
    fn idle_polls_renew_health_and_shutdown_closes_the_source() {
        let (tx, closed) = mpsc::channel::<()>();
        let feed = Feed::spawn(move || {
            Ok(move || {
                let _keep_alive = &tx;
                Ok(None)
            })
        })
        .unwrap()
        .ready()
        .unwrap();
        feed.finish().unwrap();
        assert_eq!(closed.try_recv(), Err(TryRecvError::Disconnected));
    }
}
