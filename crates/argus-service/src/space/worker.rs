//! Both launch paths accept exactly one job. A service worker may only read a
//! previously authorized volume. It can never grant permissions or run a task.
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::{
    Security::TOKEN_QUERY,
    System::{
        Pipes::{GetNamedPipeServerProcessId, PeekNamedPipe},
        Threading::*,
    },
    UI::WindowsAndMessaging::*,
};
fn client(pid: u32) -> Result<(Handle, String)> {
    let process = Handle(
        unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                false,
                pid,
            )
        }
        .map_err(win)?,
    );
    let mut token = HANDLE::default();
    unsafe { OpenProcessToken(process.0, TOKEN_QUERY, &mut token) }.map_err(win)?;
    let token = Handle(token);
    let sid = security::token_user(token.0)?;
    if !security::owners_peer(token.0, &sid)? {
        return Err(5);
    }
    Ok((process, sid))
}
pub(crate) fn serve(ticket: String, pid: u32) -> Result<()> {
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    if !valid(&ticket) {
        return Err(87);
    }
    let (process, sid) = client(pid)?;
    if ACTIVE.swap(true, Ordering::AcqRel) {
        return Err(170);
    }
    let r = std::thread::Builder::new()
        .name("space-reader".into())
        .spawn(move || {
            let _ = work(&ticket, process, &sid, true);
            ACTIVE.store(false, Ordering::Release);
        });
    if r.is_err() {
        ACTIVE.store(false, Ordering::Release);
        return Err(8);
    }
    Ok(())
}
pub(crate) fn helper(args: &[String]) -> Result<()> {
    let [pid, ticket] = args else { return Err(87) };
    if !valid(ticket) || !argus_core::privilege::is_elevated() {
        return Err(5);
    }
    let (process, sid) = client(pid.parse().map_err(|_| 87u32)?)?;
    work(ticket, process, &sid, false)
}
fn work(ticket: &str, process: Handle, sid: &str, service: bool) -> Result<()> {
    space::background();
    let channel = pipe::connect(&name(ticket))?;
    let mut pid = 0;
    unsafe { GetNamedPipeServerProcessId(channel.0, &mut pid) }.map_err(win)?;
    if pid == 0
        || pid != unsafe { GetProcessId(process.0) }
        || unsafe { WaitForSingleObject(process.0, 0) } == WAIT_OBJECT_0
    {
        return Err(5);
    }
    let job: Job = pipe::receive(channel.0, Some(process.0), deadline())?;
    let msg = match execute(job, sid, service, channel.0, process.0) {
        Ok(c) => Message::End(c),
        Err(e) => Message::Error(e),
    };
    pipe::send(channel.0, &msg, Some(process.0), deadline())
}
fn connected(channel: HANDLE, process: HANDLE) -> bool {
    unsafe {
        WaitForSingleObject(process, 0) == windows::Win32::Foundation::WAIT_TIMEOUT
            && PeekNamedPipe(channel, None, 0, None, None, None).is_ok()
    }
}

// Only the one-shot helper shows this dialog. Its message loop runs the
// timer, so a closed client cannot leave a privileged prompt hanging.
thread_local! {
    static PROMPT: std::cell::Cell<Option<(HANDLE,HANDLE,Instant)>> = const {std::cell::Cell::new(None)};
}
unsafe extern "system" fn check_prompt(
    _: windows::Win32::Foundation::HWND,
    _: u32,
    _: usize,
    _: u32,
) {
    if PROMPT.get().is_some_and(|(channel, process, end)| {
        Instant::now() >= end || !connected(channel, process)
    }) {
        let dialog = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() };
        if !dialog.0.is_null() {
            let _ = unsafe { EndDialog(dialog, IDNO.0 as isize) };
        }
    }
}
fn confirm(job: &Job, sid: &str, channel: HANDLE, process: HANDLE) -> Result<()> {
    let label = |key| argus_core::i18n::text_in(job.locale, key);
    let title = wide(&label("spaceGrant.title"));
    let text = match job.mode {
        Mode::Once => label("spaceGrant.onceConsent"),
        Mode::Remember => label("spaceGrant.grantConsent"),
        Mode::Revoke => label("spaceGrant.revoke"),
        Mode::Granted => return Err(5),
    };
    let body = wide(&format!(
        "{text}\n\n{}:\\   {}\n{sid}",
        job.target.letter, job.target.volume.guid
    ));
    if !connected(channel, process) {
        return Err(995);
    }
    let end = Instant::now() + Duration::from_secs(270);
    let timer = unsafe { SetTimer(None, 0, 500, Some(check_prompt)) };
    if timer == 0 {
        return Err(8);
    }
    PROMPT.set(Some((channel, process, end)));
    let answer = unsafe {
        MessageBoxW(
            None,
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    PROMPT.set(None);
    let _ = unsafe { KillTimer(None, timer) };
    if answer != IDYES || Instant::now() >= end || !connected(channel, process) {
        return Err(1223);
    }
    Ok(())
}
fn permitted(service: bool, mode: Mode) -> bool {
    service == (mode == Mode::Granted)
}
fn execute(job: Job, sid: &str, service: bool, channel: HANDLE, process: HANDLE) -> Result<Counts> {
    let g = &job.target;
    if !permitted(service, job.mode) || !g.letter.is_ascii_uppercase() {
        return Err(5);
    }
    let authorized = || -> Result<()> {
        if grant::read(sid)?.iter().any(|x| x.volume == g.volume) {
            Ok(())
        } else {
            Err(5)
        }
    };
    if job.mode == Mode::Revoke {
        authorized()?;
        confirm(&job, sid, channel, process)?;
        grant::update(sid, g, false)?;
        return Ok(Counts::default());
    }
    if space::Drive::read(g.letter)?.ntfs.as_ref() != Some(&g.volume) {
        return Err(1167);
    }
    if service {
        authorized()?
    } else {
        confirm(&job, sid, channel, process)?;
        if unsafe { WaitForSingleObject(process, 0) } == WAIT_OBJECT_0 {
            return Err(995);
        }
        if job.mode == Mode::Remember {
            if space::Drive::read(g.letter)?.ntfs.as_ref() != Some(&g.volume) {
                return Err(1167);
            }
            grant::update(sid, g, true)?
        }
    }
    let mut checked = Instant::now();
    let alive = || connected(channel, process);
    let deliver = |items| {
        send_batches(items, channel, process, || {
            if job.mode != Mode::Once && checked.elapsed() >= Duration::from_secs(1) {
                authorized()?;
                checked = Instant::now()
            }
            Ok(())
        })
    };
    if job.parallel {
        space::fast_parallel(g.letter, &g.volume, alive, deliver).map(|(counts, _)| counts)
    } else {
        space::fast(g.letter, &g.volume, alive, deliver)
    }
}

fn send_batches(
    items: Vec<Item>,
    channel: HANDLE,
    process: HANDLE,
    mut check: impl FnMut() -> Result<()>,
) -> Result<()> {
    let mut it = items.into_iter();
    while !it.as_slice().is_empty() {
        // Even with 255 escaped UTF-16 units per name this fits one frame.
        let chunk = it.by_ref().take(512).collect();
        check()?;
        pipe::send(channel, &Message::Batch(chunk), Some(process), deadline())?;
        let mut ack = [0u8];
        pipe::transfer(
            channel,
            &mut ack,
            false,
            Some(process),
            // An outstanding read sleeps until resume, pipe close or process exit.
            Instant::now() + Duration::from_secs(86400),
        )?;
        if ack != [1] {
            return Err(995);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unacknowledged_batch_stops_the_sender_even_with_a_full_window() {
        let address = name(&nonce().unwrap());
        let server = listen(&address).unwrap();
        let client = pipe::connect(&address).unwrap();
        let process =
            Handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, std::process::id()) }.unwrap());
        let rows: Vec<_> = (1..=8192)
            .map(|id| Item {
                id,
                parent: 0,
                name: format!("entry-{id}"),
                dir: false,
                allocated: 4096,
                logical: 42,
            })
            .collect();
        let sender = std::thread::spawn(move || {
            let (client, process) = (client, process);
            let mut checked = 0;
            let result = send_batches(rows, client.0, process.0, || {
                checked += 1;
                Ok(())
            });
            (result, checked)
        });
        for (base, ack) in [(1, 1), (513, 0)] {
            let Message::Batch(batch) = pipe::receive(server.0, None, deadline()).unwrap() else {
                panic!()
            };
            assert_eq!((batch.len(), batch[0].id), (512, base));
            pipe::transfer(server.0, &mut [ack], true, None, deadline()).unwrap();
        }
        assert_eq!(sender.join().unwrap(), (Err(995), 2));
    }

    #[test]
    fn capability_does_not_enable_mutation() {
        for mode in [Mode::Once, Mode::Remember, Mode::Revoke] {
            assert!(!permitted(true, mode));
            assert!(permitted(false, mode))
        }
        assert!(permitted(true, Mode::Granted));
        assert!(!permitted(false, Mode::Granted))
    }
    #[test]
    fn only_fixed_ticket_names() {
        assert!(valid(&nonce().unwrap()));
        assert!(!valid(r"..\arbitrary"));
        assert!(!valid(&"/".repeat(32)));
    }
    #[test]
    fn legacy_pong() {
        let r: Reply =
            serde_json::from_str(r#"{"kind":"pong","value":{"version":"old","protocol":13}}"#)
                .unwrap();
        assert!(matches!(
            r,
            Reply::Pong {
                space_scan: false,
                space_parallel: false,
                ..
            }
        ))
    }
}
