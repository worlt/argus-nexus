use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::Child,
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

use crate::{Failure, worker::READY};

pub const DONE: &str = "DONE offline bytes=8388608 signatures=8192 blocks=3";

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Ready,
    Terminal(Result<(), Failure>),
    Invalid,
    Closed,
    Cancel,
}

fn parse(line: &str, done: &str) -> Event {
    #[cfg(all(windows, feature = "vhdx-lab"))]
    if done == crate::lab::DONE {
        if line == crate::lab::READY {
            return Event::Ready;
        }
        if line == READY {
            return Event::Invalid;
        }
        if let Some(code) = line
            .strip_prefix("STOP offline stage=read reason=io code=")
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&n| n != 0 && Failure::Read(n).line() == line)
        {
            return Event::Terminal(Err(Failure::Read(code)));
        }
    }
    match line {
        READY => Event::Ready,
        _ if line == done => Event::Terminal(Ok(())),
        _ => [
            Failure::Read(23),
            Failure::UnexpectedEof,
            Failure::Panic,
            Failure::Denied,
            Failure::WrongVolume,
            Failure::Spawn,
            Failure::Cancelled,
            Failure::Disconnected,
            Failure::Heartbeat,
            Failure::Timeout,
            Failure::Incomplete,
        ]
        .into_iter()
        .find(|f| f.line() == line)
        .map_or(Event::Invalid, |f| Event::Terminal(Err(f))),
    }
}

fn receive(input: impl Read, tx: Sender<Event>, done: &str) {
    // Bound the entire transcript, including an unterminated line.
    let mut input = BufReader::new(input.take(256));
    let mut line = String::new();
    loop {
        line.clear();
        let event = match input.read_line(&mut line) {
            Ok(0) => Event::Closed,
            Ok(_) => line
                .strip_suffix('\n')
                .map_or(Event::Invalid, |s| parse(s, done)),
            Err(_) => Event::Invalid,
        };
        let end = matches!(event, Event::Closed | Event::Invalid);
        if tx.send(event).is_err() || end {
            break;
        }
    }
}

pub fn connect(child: &mut Child, done: &'static str) -> io::Result<(Sender<u8>, Receiver<Event>)> {
    let (commands, rx) = mpsc::channel();
    let (events, inbox) = mpsc::channel();
    let mut input = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
    let output = child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
    // No pipe reads, writes or joins on the thread enforcing the deadlines.
    thread::Builder::new().spawn(move || {
        for byte in rx {
            if input.write_all(&[byte]).is_err() {
                break;
            }
        }
    })?;
    let tx = events.clone();
    thread::Builder::new().spawn(move || receive(output, tx, done))?;
    thread::Builder::new().spawn(move || {
        let mut byte = [0];
        if io::stdin().read_exact(&mut byte).is_ok() && byte[0] == b'C' {
            let _ = events.send(Event::Cancel);
        }
    })?;
    Ok((commands, inbox))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_complete_known_records() {
        for input in [
            "STOP offline stage=read reason=io code=999\n",
            "STOP offline stage=read reason=io code=23 extra\n",
            "DONE offline bytes=1 signatures=1 blocks=1\n",
            DONE,
            &"x".repeat(500),
        ] {
            let (tx, rx) = mpsc::channel();
            receive(input.as_bytes(), tx, DONE);
            assert_eq!(rx.into_iter().collect::<Vec<_>>(), [Event::Invalid]);
        }
    }

    #[test]
    fn success_from_a_different_fixture_is_invalid() {
        assert_eq!(parse(DONE, crate::records::DONE), Event::Invalid);
        assert_eq!(parse(crate::records::DONE, DONE), Event::Invalid);
    }
}
