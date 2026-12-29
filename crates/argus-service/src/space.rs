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
    // Old workers reject unknown fields. Opt in only after a pinned Ping.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    parallel: bool,
}
#[derive(Serialize, Deserialize)]
enum Message {
    Batch(#[serde(serialize_with = "serialize_items")] Vec<Item>),
    End(Counts),
    Error(u32),
}

// Serde's existing Item decoder accepts a struct as either a map or a
// sequence. Omit repeated keys on the scan pipe only. Keep this order in
// sync with Item and with peers that already understand the map form.
fn serialize_items<S: serde::Serializer>(
    items: &[Item],
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    serializer.collect_seq(
        items
            .iter()
            .map(|i| (i.id, i.parent, &i.name, i.dir, i.allocated, i.logical)),
    )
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
    let mut parallel = budget == usize::MAX && mode != Mode::Revoke;
    if mode == Mode::Granted {
        let (pid, process) = crate::service().pinned()?.ok_or(1062u32)?;
        if parallel {
            parallel = matches!(
                pipe::request_with_timeout_pinned(
                    crate::pipe_name(),
                    &process,
                    pid,
                    Operation::Ping,
                    Duration::from_secs(2),
                )?,
                Reply::Pong {
                    space_scan: true,
                    space_parallel: true,
                    ..
                }
            );
            check(0)?;
        }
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
            parallel,
        },
        Some(cancel),
        deadline(),
    )?;
    let counts = receive_batches(
        channel.0,
        cancel,
        &mut b,
        &mut check,
        &mut observe,
        budget == usize::MAX,
    )?;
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

fn receive_batches(
    channel: HANDLE,
    cancel: HANDLE,
    b: &mut Builder,
    check: &mut impl FnMut(u64) -> Result<()>,
    observe: &mut Option<&mut dyn FnMut(&Builder)>,
    overlap: bool,
) -> Result<Counts> {
    let acknowledge = || pipe::transfer(channel, &mut [1], true, Some(cancel), deadline());
    let mut expires = Instant::now() + Duration::from_secs(300);
    loop {
        match pipe::receive(channel, Some(cancel), expires)? {
            Message::End(stats) => return Ok(stats),
            Message::Error(e) => return Err(e),
            Message::Batch(items) => {
                check(b.files())?;
                // Acknowledge a decoded batch once, after the pause gate.
                // The producer can prepare one more while we build this one.
                // With a budget, do not request more until the batch fits.
                if overlap {
                    acknowledge()?;
                }
                if !items.into_iter().all(|i| b.add(i)) {
                    return Ok(Counts::default());
                }
                if let Some(observe) = observe {
                    observe(b);
                }
                if !overlap {
                    acknowledge()?;
                }
            }
        }
        expires = deadline();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};

    #[test]
    fn old_jobs_omit_the_parallel_flag_and_default_to_serial() {
        let mut job = Job {
            target: Grant {
                letter: 'X',
                volume: Volume {
                    guid: "test".into(),
                    serial: 17,
                },
            },
            mode: Mode::Granted,
            locale: argus_core::i18n::locale(),
            parallel: false,
        };
        let old = serde_json::to_value(&job).unwrap();
        assert_eq!(old.as_object().unwrap().len(), 3);
        assert!(old.get("parallel").is_none());
        assert!(!serde_json::from_value::<Job>(old).unwrap().parallel);
        job.parallel = true;
        assert!(
            serde_json::from_value::<Job>(serde_json::to_value(&job).unwrap())
                .unwrap()
                .parallel
        );
    }

    #[test]
    fn compact_batches_preserve_the_existing_item_decoder_and_frame_limit() {
        let legacy = serde_json::json!({"Batch": [{
            "id": u64::MAX, "parent": 3, "name": "文档📚.txt",
            "dir": false, "allocated": 4096, "logical": 5
        }]});
        let batch: Message = serde_json::from_value(legacy.clone()).unwrap();
        let wire = serde_json::to_vec(&batch).unwrap();
        assert!(wire.len() < serde_json::to_vec(&legacy).unwrap().len());
        let Message::Batch(items) = serde_json::from_slice(&wire).unwrap() else {
            panic!()
        };
        assert_eq!(serde_json::to_value(items).unwrap(), legacy["Batch"]);
        for bad in [
            r#"{"Batch":[[1,0,"x",false,1]]}"#,
            r#"{"Batch":[[1,0,"x",false,1,2,3]]}"#,
        ] {
            assert!(serde_json::from_str::<Message>(bad).is_err());
        }
        let worst = Message::Batch(
            (0..512)
                .map(|_| Item {
                    id: u64::MAX,
                    parent: u64::MAX - 1,
                    name: "\u{1}".repeat(255),
                    dir: false,
                    allocated: u64::MAX,
                    logical: u64::MAX,
                })
                .collect(),
        );
        assert!(serde_json::to_vec(&worst).unwrap().len() <= <Message as pipe::Frame>::LIMIT);
    }

    #[test]
    fn one_credit_after_the_pause_gate_and_none_on_cancel_or_budget_cutoff() {
        use windows::Win32::System::Pipes::PeekNamedPipe;
        for (budget, cancelled) in [
            (usize::MAX, false),
            (usize::MAX, true),
            (8 << 20, false),
            (0, false),
        ] {
            let address = name(&nonce().unwrap());
            let server = listen(&address).unwrap();
            let client = pipe::connect(&address).unwrap();
            let cancel = Cancel::new().unwrap();
            let credits = || {
                let mut n = 0;
                unsafe { PeekNamedPipe(client.0, None, 0, None, Some(&mut n), None) }.unwrap();
                n
            };
            let batch = Message::Batch(vec![Item {
                id: 7,
                parent: 0,
                name: "file".into(),
                dir: false,
                allocated: 4096,
                logical: 50,
            }]);
            pipe::send(client.0, &batch, None, deadline()).unwrap();
            pipe::send(client.0, &Message::End(Counts::default()), None, deadline()).unwrap();
            let mut b = Builder::new(String::new(), budget);
            let result = receive_batches(
                server.0,
                cancel.0.0,
                &mut b,
                &mut |_| {
                    assert_eq!(credits(), 0);
                    if cancelled { Err(995) } else { Ok(()) }
                },
                &mut Some(&mut |b: &Builder| {
                    assert_eq!(b.files(), 1);
                    assert_eq!(credits(), u32::from(budget == usize::MAX));
                }),
                budget == usize::MAX,
            );
            let accepted = !cancelled && budget > 0;
            assert_eq!(result.err(), cancelled.then_some(995));
            assert_eq!(credits(), u32::from(accepted));
            assert_eq!(b.files(), u64::from(accepted));
        }
    }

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
