use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use super::{SourceEvent, Target, classify};
use crate::Failure;

const CAPACITY: usize = 8;
const START: Duration = Duration::from_secs(2);
const LEASE: Duration = Duration::from_millis(500);
// An empty read immediately after worker exit is not a delivery barrier.
const DRAIN: Duration = Duration::from_millis(200);

enum Message {
    Poll(Instant, Option<SourceEvent>),
    Finished(Instant),
}

pub struct Feed {
    rx: Receiver<Message>,
    finish: Sender<Instant>,
    due: Instant,
}

impl Feed {
    // The producer alone owns the sender. Failed setup, stale subscriptions,
    // rendering errors, and unexpected thread exits all disconnect the feed.
    pub(super) fn spawn<F>(
        open: impl FnOnce() -> Result<F, ()> + Send + 'static,
    ) -> Result<Self, Failure>
    where
        F: FnMut(bool) -> Result<Option<SourceEvent>, ()>,
    {
        let (tx, rx) = mpsc::sync_channel(CAPACITY);
        let (finish, request) = mpsc::channel();
        thread::Builder::new()
            .spawn(move || {
                let Ok(mut next) = open() else { return };
                let mut final_check = None;
                loop {
                    match request.try_recv() {
                        Ok(at) => final_check = Some(at),
                        Err(TryRecvError::Disconnected) => return,
                        Err(TryRecvError::Empty) => {}
                    }
                    let final_poll = final_check.is_some_and(|at| Instant::now() >= at);
                    let Ok(event) = next(final_check.is_some()) else {
                        return;
                    };
                    if final_poll && event.is_none() {
                        drop(next);
                        let _ = tx.send(Message::Finished(Instant::now()));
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
            Ok(move |_| {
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

    // Reach an idle check before starting the worker: unrelated records at
    // the front of the queue must not hide an already pending target fault.
    pub(super) fn ready(mut self) -> Result<Self, Failure> {
        let end = Instant::now() + START;
        self.due = end;
        loop {
            let deadline = end.min(self.due);
            let left = deadline
                .checked_duration_since(Instant::now())
                .ok_or(Failure::EventSourceLost)?;
            let message = self
                .rx
                .recv_timeout(left)
                .map_err(|_| Failure::EventSourceLost)?;
            let idle = matches!(message, Message::Poll(_, None));
            self.accept(message)?;
            if Instant::now() >= end.min(self.due) {
                return Err(Failure::EventSourceLost);
            }
            if idle {
                return Ok(self);
            }
        }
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
    pub fn finish(mut self, cancelled: impl Fn() -> bool) -> Result<(), Failure> {
        let start = Instant::now();
        let end = start + LEASE;
        // If the request fails, still read any fault preceding disconnection.
        let _ = self.finish.send(start + DRAIN);
        loop {
            if cancelled() {
                return Err(Failure::Cancelled);
            }
            let deadline = end.min(self.due);
            let left = deadline
                .checked_duration_since(Instant::now())
                .ok_or(Failure::EventSourceLost)?;
            let received = self.rx.recv_timeout(left.min(Duration::from_millis(10)));
            if Instant::now() >= deadline {
                return Err(Failure::EventSourceLost);
            }
            match received {
                Ok(Message::Finished(at)) if at >= start + DRAIN && at < deadline => {
                    return if cancelled() {
                        Err(Failure::Cancelled)
                    } else {
                        Ok(())
                    };
                }
                Ok(message) => self.accept(message)?,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Err(Failure::EventSourceLost),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_or_first_poll_failure_never_grants_readiness() {
        let unopened =
            Feed::spawn::<fn(bool) -> Result<Option<SourceEvent>, ()>>(|| Err(())).unwrap();
        let broken = Feed::spawn(|| Ok(|_| Err(()))).unwrap();
        for feed in [unopened, broken] {
            assert_eq!(feed.ready().err(), Some(Failure::EventSourceLost));
        }
        let fault = Feed::spawn(|| Ok(|_| Ok(Some(SourceEvent::WindowsFault(7))))).unwrap();
        assert_eq!(fault.ready().err(), Some(Failure::StorageEvent(7)));
    }

    #[test]
    fn setup_drains_multiple_batches_before_granting_readiness() {
        let feed = Feed::spawn(|| {
            let mut remaining = 3 * CAPACITY;
            Ok(move |_| {
                if remaining == 0 {
                    return Ok(Some(SourceEvent::WindowsFault(157)));
                }
                remaining -= 1;
                Ok(Some(SourceEvent::Unrelated))
            })
        })
        .unwrap();
        assert_eq!(feed.ready().err(), Some(Failure::StorageEvent(157)));
    }

    #[test]
    fn a_stalled_subscription_cannot_grant_readiness() {
        let (_hold, wait) = mpsc::channel::<()>();
        let feed = Feed::spawn(move || {
            Ok(move |_| {
                let _ = wait.recv();
                Ok(None)
            })
        })
        .unwrap();
        let start = Instant::now();
        assert_eq!(feed.ready().err(), Some(Failure::EventSourceLost));
        assert!(start.elapsed() >= START);
    }

    #[test]
    fn a_late_health_report_cannot_rearm_an_expired_feed() {
        let mut feed = Feed::spawn(|| Ok(|_| Ok(None))).unwrap();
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
                Ok(move |_| stream.next().unwrap_or(Err(())))
            })
            .unwrap()
            .ready()
            .unwrap();
            assert_eq!(feed.finish(|| false), Err(expected));
        }
    }

    #[test]
    fn empty_polls_after_exit_do_not_mask_a_delayed_fault_or_source_failure() {
        for (result, expected) in [
            (
                Ok(Some(SourceEvent::WindowsFault(51))),
                Failure::StorageEvent(51),
            ),
            (Err(()), Failure::EventSourceLost),
        ] {
            let feed = Feed::spawn(move || {
                let mut idle = 0;
                Ok(move |finishing| {
                    if finishing {
                        idle += 1;
                        if idle == 3 {
                            return result;
                        }
                    }
                    Ok(None)
                })
            })
            .unwrap()
            .ready()
            .unwrap();
            assert_eq!(feed.finish(|| false), Err(expected));
        }
    }

    #[test]
    fn a_fault_arriving_after_the_health_lease_is_still_fail_safe() {
        let mut feed = Feed::spawn(|| Ok(|_| Ok(None))).unwrap();
        let late = Message::Poll(feed.due, Some(SourceEvent::WindowsFault(51)));
        assert_eq!(feed.accept(late), Err(Failure::EventSourceLost));
    }

    #[test]
    fn idle_polls_renew_health_and_shutdown_closes_the_source() {
        let (tx, closed) = mpsc::channel::<()>();
        let feed = Feed::spawn(move || {
            Ok(move |_| {
                let _keep_alive = &tx;
                thread::sleep(Duration::from_millis(5));
                Ok(None)
            })
        })
        .unwrap()
        .ready()
        .unwrap();
        let start = Instant::now();
        feed.finish(|| false).unwrap();
        assert!(start.elapsed() >= DRAIN);
        assert_eq!(closed.try_recv(), Err(TryRecvError::Disconnected));
    }

    #[test]
    fn final_acknowledgement_cannot_skip_observation_or_extend_health() {
        for offset in [Duration::ZERO, LEASE] {
            let (tx, rx) = mpsc::sync_channel(1);
            let (finish, _request) = mpsc::channel();
            let start = Instant::now();
            let feed = Feed {
                rx,
                finish,
                due: start + LEASE,
            };
            tx.send(Message::Finished(start + offset)).unwrap();
            assert_eq!(feed.finish(|| false), Err(Failure::EventSourceLost));
        }
    }

    #[test]
    fn continuous_noise_cannot_extend_the_final_deadline() {
        let feed = Feed::spawn(|| {
            Ok(|finishing: bool| {
                thread::sleep(Duration::from_millis(5));
                Ok(finishing.then_some(SourceEvent::Unrelated))
            })
        })
        .unwrap()
        .ready()
        .unwrap();
        let start = Instant::now();
        assert_eq!(feed.finish(|| false), Err(Failure::EventSourceLost));
        assert!(start.elapsed() < START);
    }

    #[test]
    fn cancellation_still_wins_while_waiting_for_the_final_check() {
        let (tx, rx) = mpsc::channel();
        let feed = Feed::spawn(move || {
            Ok(move |finishing| {
                if finishing {
                    let _ = tx.send(());
                }
                thread::sleep(Duration::from_millis(5));
                Ok(None)
            })
        })
        .unwrap()
        .ready()
        .unwrap();
        assert_eq!(
            feed.finish(|| rx.try_recv().is_ok()),
            Err(Failure::Cancelled)
        );
    }
}
