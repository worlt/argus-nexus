//! Opt-in disk space scan. The regular service pipe negotiates the capability
//! only. A single local, PID-pinned connection carries bounded batches, with
//! backpressure from the UI. No worker or listening endpoint exists at idle.
mod grant;
mod worker;
use crate::{
    Operation, Reply, pipe,
    protocol::valid_space_ticket as valid,
    security, uac,
    util::{Handle, Result, wide, win},
};
use argus_core::space::{self, Builder, Counts, Index, Item, Volume};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{ERROR_PIPE_CONNECTED, HANDLE, WAIT_OBJECT_0},
        Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom},
        System::{
            IO::OVERLAPPED,
            Pipes::{ConnectNamedPipe, GetNamedPipeClientProcessId},
            Threading::{GetProcessId, WaitForSingleObject},
        },
    },
    core::PCWSTR,
};
pub(crate) use worker::{helper, serve};
pub(crate) const HELPER: &str = "--argus-space";
pub(crate) const GRANTS: &str = "space-grants.json";

/// Owned by the foreground job. Interrupt a blocked batch read on tray close.
pub struct Cancel(Handle);
impl Cancel {
    pub fn new() -> Result<Self> {
        pipe::event().map(Self)
    }
    pub fn stop(&self) {
        unsafe {
            let _ = windows::Win32::System::Threading::SetEvent(self.0.0);
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub letter: char,
    pub volume: Volume,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Granted,
    Once,
    Remember,
    Revoke,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Job {
    target: Grant,
    mode: Mode,
    locale: argus_core::i18n::Locale,
}
#[derive(Serialize, Deserialize)]
enum Message {
    Batch(Vec<Item>),
    End(Counts),
    Error(u32),
}
impl pipe::Frame for Message {
    const LIMIT: usize = 1024 * 1024;
}
impl pipe::Frame for Job {
    const LIMIT: usize = 1024;
}
fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(30)
}
fn listen(address: &str) -> Result<Handle> {
    use windows::Win32::{Foundation::GetLastError, Storage::FileSystem::*, System::Pipes::*};
    let sd = security::pipe_descriptor(&security::current_sid()?)?;
    let handle = unsafe {
        CreateNamedPipeW(
            PCWSTR(wide(address).as_ptr()),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            65536,
            65536,
            1000,
            Some(&sd.attributes()),
        )
    };
    if handle.is_invalid() {
        return Err(unsafe { GetLastError() }.0);
    }
    Ok(Handle(handle))
}
fn name(ticket: &str) -> String {
    format!(r"\\.\pipe\ArgusNexus.Space.{ticket}")
}
fn nonce() -> Result<String> {
    let mut bytes = [0; 16];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .map_err(win)?;
    Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
}
pub fn grants() -> Result<Vec<Grant>> {
    grant::read(&security::current_sid()?)
}
pub fn available() -> bool {
    matches!(
        crate::service().request(crate::pipe_name(), Operation::Ping, Duration::from_secs(2)),
        Ok(Some(Reply::Pong {
            space_scan: true,
            ..
        }))
    )
}
fn authorize(ticket: &str) -> Result<Handle> {
    let exe = std::env::current_exe().map_err(crate::util::io)?;
    let args = format!("{HELPER} {} {ticket}", std::process::id());
    uac::launch(&uac::Request {
        exe: &exe,
        parameters: &args,
        directory: exe.parent(),
        timeout_ms: 0,
        shell_stage: "space scan authorization",
        exit_stage: None,
        collect_label: None,
    })
    .map_err(|e| match e {
        uac::Error::Shell(c) => c,
        _ => 31,
    })
}
fn accept(server: HANDLE, process: HANDLE, expected: u32, abort: &Cancel) -> Result<()> {
    let done = pipe::event()?;
    let mut ov = OVERLAPPED {
        hEvent: done.0,
        ..Default::default()
    };
    let r = unsafe { ConnectNamedPipe(server, Some(&mut ov)) };
    if !matches!(&r,Err(e) if e.code()==ERROR_PIPE_CONNECTED.to_hresult()) {
        pipe::wait_io(server, &mut ov, r, Some(abort.0.0), deadline())?;
    }
    let mut pid = 0;
    unsafe { GetNamedPipeClientProcessId(server, &mut pid) }.map_err(win)?;
    if pid == 0 || expected != pid || unsafe { WaitForSingleObject(process, 0) } == WAIT_OBJECT_0 {
        return Err(5);
    }
    Ok(())
}
/// Run on a short-lived thread. The observer blocks on pause and returns 995
/// on cancellation. The receiving side owns the only full index.
pub fn run(
    target: Grant,
    mode: Mode,
    budget: usize,
    abort: &Cancel,
    check: impl FnMut(u64) -> Result<()>,
) -> Result<Option<Index>> {
    run_observed(target, mode, budget, abort, check, None)
}
pub fn run_observed(
    target: Grant,
    mode: Mode,
    budget: usize,
    abort: &Cancel,
    mut check: impl FnMut(u64) -> Result<()>,
    mut observe: Option<&mut dyn FnMut(&Builder)>,
) -> Result<Option<Index>> {
    let cancel = abort.0.0;
    check(0)?;
    let ticket = nonce()?;
    let channel = listen(&name(&ticket))?;
    if mode == Mode::Granted {
        let (pid, process) = crate::service().pinned()?.ok_or(1062u32)?;
        let reply = pipe::request_with_timeout_pinned(
            crate::pipe_name(),
            &process,
            pid,
            Operation::SpaceOpen { ticket },
            Duration::from_secs(5),
        )?;
        if !matches!(reply, Reply::Done) {
            return Err(5);
        }
        // The verified SCM handle only grants SYNCHRONIZE.
        accept(channel.0, process.0, pid, abort)?;
    } else {
        let process = authorize(&ticket)?;
        accept(
            channel.0,
            process.0,
            unsafe { GetProcessId(process.0) },
            abort,
        )?;
    }
    check(0)?;
    let mut b = Builder::new(format!("{}:\\", target.letter), budget);
    if observe.is_some() {
        b.track_progress();
    }
    pipe::send(
        channel.0,
        &Job {
            target,
            mode,
            locale: argus_core::i18n::locale(),
        },
        Some(cancel),
        deadline(),
    )?;
    let mut first = true;
    let counts = loop {
        let deadline = if first {
            Instant::now() + Duration::from_secs(300)
        } else {
            deadline()
        };
        first = false;
        match pipe::receive(channel.0, Some(cancel), deadline)? {
            Message::End(stats) => break stats,
            Message::Error(e) => return Err(e),
            Message::Batch(items) => {
                check(b.files())?;
                if !items.into_iter().all(|i| b.add(i)) {
                    break Counts::default();
                }
                if let Some(observe) = &mut observe {
                    observe(&b);
                }
                pipe::transfer(channel.0, &mut [1], true, Some(cancel), self::deadline())?;
            }
        }
    };
    // A partial report may take time to rank. Stop the privileged sender first.
    drop(channel);
    if mode == Mode::Revoke {
        return Ok(None);
    }
    let files = b.files();
    if let Some(observe) = &mut observe {
        observe(&b);
    }
    b.finish(counts, || check(files)).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};

    #[test]
    fn local_batch_is_bounded_and_cancel_interrupts_a_stalled_read() {
        let address = name(&nonce().unwrap());
        let server = listen(&address).unwrap();
        let client = pipe::connect(&address).unwrap();
        let cancel = Cancel::new().unwrap();
        let pid = std::process::id();
        let process = Handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.unwrap());
        accept(server.0, process.0, pid, &cancel).unwrap();
        let batch = Message::Batch(vec![Item {
            id: 1,
            parent: 0,
            name: "sample".into(),
            dir: false,
            allocated: 4096,
            logical: 42,
        }]);
        pipe::send(client.0, &batch, None, deadline()).unwrap();
        assert!(
            matches!(pipe::receive::<Message>(server.0,None,deadline()),Ok(Message::Batch(b)) if b.len()==1)
        );
        cancel.stop();
        assert!(matches!(
            pipe::receive::<Message>(server.0, Some(cancel.0.0), deadline()),
            Err(995)
        ));
    }
}
