//! Exercise real mutex ownership and handover only on a new, inactive desktop.
use super::*;
use std::{os::windows::fs::MetadataExt, path::Path};
use windows::{Win32::System::StationsAndDesktops::*, core::PWSTR};

struct Desktop(HDESK);
impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseDesktop(self.0);
        }
    }
}
struct Restore(HDESK);
impl Drop for Restore {
    fn drop(&mut self) {
        unsafe {
            let _ = SetThreadDesktop(self.0);
        }
    }
}
struct Child(PROCESS_INFORMATION);
impl Drop for Child {
    fn drop(&mut self) {
        unsafe {
            if WaitForSingleObject(self.0.hProcess, 0) != windows::Win32::Foundation::WAIT_OBJECT_0
            {
                let _ = TerminateProcess(self.0.hProcess, 1);
                let _ = WaitForSingleObject(self.0.hProcess, 5000);
            }
            let _ = CloseHandle(self.0.hThread);
            let _ = CloseHandle(self.0.hProcess);
        }
    }
}
fn plain(path: &Path) -> Result<()> {
    anyhow::ensure!(path.is_absolute(), "absolute test path required");
    for ancestor in path.ancestors() {
        if let Ok(metadata) = std::fs::symlink_metadata(ancestor) {
            anyhow::ensure!(
                metadata.file_attributes() & 0x400 == 0,
                "reparse test path rejected"
            );
        }
    }
    Ok(())
}
fn quote(value: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for ch in value.chars() {
        if ch == '\\' {
            slashes += 1;
            continue;
        }
        out.extend(std::iter::repeat_n(
            '\\',
            if ch == '"' { slashes * 2 + 1 } else { slashes },
        ));
        slashes = 0;
        out.push(ch);
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}
fn launch_suspended(args: &[String], desktop: &str, job: &Job) -> Result<Child> {
    let mut command = wide(&args.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" "));
    let mut name = wide(desktop);
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        lpDesktop: PWSTR(name.as_mut_ptr()),
        ..Default::default()
    };
    let mut info = PROCESS_INFORMATION::default();
    unsafe {
        CreateProcessW(
            PCWSTR(wide(&args[0]).as_ptr()),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            CREATE_NO_WINDOW | CREATE_SUSPENDED,
            None,
            PCWSTR::null(),
            &startup,
            &mut info,
        )?;
    }
    let child = Child(info);
    unsafe {
        AssignProcessToJobObject(job.0, child.0.hProcess)?;
    }
    Ok(child)
}
fn resume(child: &Child, args: &[String]) -> Result<()> {
    unsafe {
        anyhow::ensure!(
            ResumeThread(child.0.hThread) != u32::MAX,
            "resume competition child"
        );
    }
    println!(
        "{}",
        serde_json::json!({"event":"competition-started","pid":child.0.dwProcessId,"args":args})
    );
    Ok(())
}
fn launch(args: &[String], desktop: &str, job: &Job) -> Result<Child> {
    let child = launch_suspended(args, desktop, job)?;
    resume(&child, args)?;
    Ok(child)
}
fn window(child: &Child, class: &str) -> Option<HWND> {
    let mut search = Search {
        pid: child.0.dwProcessId,
        hwnd: HWND::default(),
        flyout: false,
        window: None,
    };
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
        let (search, class) = unsafe { &mut *(data.0 as *mut (Search, &str)) };
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        let mut name = [0u16; 256];
        let n = unsafe { GetClassNameW(hwnd, &mut name) } as usize;
        if pid == search.pid && String::from_utf16_lossy(&name[..n]) == *class {
            search.hwnd = hwnd;
        }
        true.into()
    }
    let mut context = (search, class);
    unsafe {
        let _ = EnumWindows(
            Some(visit),
            LPARAM((&mut context as *mut (Search, &str)) as isize),
        );
    }
    search = context.0;
    (!search.hwnd.0.is_null()).then_some(search.hwnd)
}
fn wait_until(
    monitor: &ForegroundMonitor,
    timeout: u64,
    mut ready: impl FnMut() -> Result<bool>,
) -> Result<()> {
    let start = Instant::now();
    loop {
        anyhow::ensure!(
            !monitor.violated.load(Ordering::Relaxed),
            "competition took input foreground"
        );
        if ready()? {
            return Ok(());
        }
        anyhow::ensure!(
            start.elapsed() < Duration::from_secs(timeout),
            "competition stage timeout"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
fn alive(child: &Child) -> bool {
    unsafe { WaitForSingleObject(child.0.hProcess, 0) != windows::Win32::Foundation::WAIT_OBJECT_0 }
}
fn exit_code(child: &Child) -> Result<u32> {
    let mut code = 0;
    unsafe {
        GetExitCodeProcess(child.0.hProcess, &mut code)?;
    }
    Ok(code)
}
pub fn competition(args: &[String]) -> Result<()> {
    anyhow::ensure!(
        matches!(args.len(), 5..=7),
        "competition EXE FIXTURE ROOT ID_A ID_B [SECOND_EXE] [MODE]"
    );
    let [exe, fixture, root, a, b] = &args[..5] else {
        unreachable!()
    };
    let second_exe = args.get(5).unwrap_or(exe);
    let mode = args.get(6).map(String::as_str).unwrap_or("sequential");
    anyhow::ensure!(
        matches!(mode, "sequential" | "initial-race" | "owner-takeover"),
        "unknown competition mode"
    );
    for path in [exe, second_exe, fixture, root] {
        plain(Path::new(path))?;
    }
    anyhow::ensure!(
        Path::new(exe).is_file()
            && Path::new(second_exe).is_file()
            && Path::new(fixture).is_file()
            && Path::new(root).is_dir(),
        "competition inputs missing"
    );
    anyhow::ensure!(
        std::env::var_os("ARGUS_TEST_DATA_ROOT").as_deref() == Some(std::ffi::OsStr::new(root)),
        "explicit inherited scratch root must match"
    );
    anyhow::ensure!(a != b, "distinct test identifiers required");
    for id in [a, b] {
        anyhow::ensure!(
            argus_app::nexus_test::identifier(&[
                "--test".into(),
                "--identifier".into(),
                id.clone()
            ])
            .as_deref()
                == Some(id.as_str()),
            "complete active test identifier required"
        );
        for area in ["APPDATA", "LOCALAPPDATA"] {
            let path = Path::new(root).join(area).join(id);
            plain(&path)?;
            anyhow::ensure!(!path.exists(), "competition profile must be new");
        }
    }
    let name = format!(
        "ArgusCompetition-{}-{}",
        std::process::id(),
        crate::unix_ms()
    );
    let desktop = Desktop(unsafe {
        CreateDesktopW(
            PCWSTR(wide(&name).as_ptr()),
            PCWSTR::null(),
            None,
            Default::default(),
            DESKTOP_CREATEWINDOW.0
                | DESKTOP_ENUMERATE.0
                | DESKTOP_READOBJECTS.0
                | DESKTOP_WRITEOBJECTS.0,
            None,
        )?
    });
    let original = unsafe { GetThreadDesktop(GetCurrentThreadId())? };
    let job = Arc::new(Job::limited()?);
    // The monitor stays on the input desktop; only this windowless worker changes desktops.
    let monitor = ForegroundMonitor::start(u32::MAX, job.clone());
    let _restore = Restore(original);
    unsafe {
        SetThreadDesktop(desktop.0)?;
    }
    let desktop_name = format!(r"WinSta0\{name}");
    let command = |image: &String, id: &str, hidden: bool, stop_after: u64| {
        let mut cmd = vec![
            image.clone(),
            "--test".into(),
            "--identifier".into(),
            id.into(),
            "--fixture".into(),
            fixture.clone(),
            "--stop-after".into(),
            stop_after.to_string(),
        ];
        if hidden {
            cmd.push("--hidden".into());
        }
        cmd
    };
    match mode {
        "sequential" => {
            let first_args = command(exe, a, true, 30);
            let first = launch(&first_args, &desktop_name, &job)?;
            let mut main = HWND::default();
            let mut receiver = HWND::default();
            wait_until(&monitor, 60, || {
                anyhow::ensure!(alive(&first), "owner exited before ready");
                main = window(&first, "Zed::Window").unwrap_or_default();
                receiver = window(&first, &format!("{a}-sic")).unwrap_or_default();
                Ok(!main.0.is_null() && !receiver.0.is_null())
            })?;
            anyhow::ensure!(
                !unsafe { IsWindowVisible(main).as_bool() },
                "owner must initially be hidden"
            );
            println!(
                "{}",
                serde_json::json!({"event":"competition-owner","pid":first.0.dwProcessId,"mainHwnd":main.0 as usize,"receiverHwnd":receiver.0 as usize,"visible":false})
            );
            // A visible restart is intentional here and remains on the inactive desktop.
            let second_args = command(second_exe, a, false, 30);
            let second = launch(&second_args, &desktop_name, &job)?;
            wait_until(&monitor, 20, || {
                anyhow::ensure!(alive(&first), "owner exited during handover");
                Ok(!alive(&second) && unsafe { IsWindowVisible(main).as_bool() })
            })?;
            let second_code = exit_code(&second)?;
            anyhow::ensure!(second_code == 0, "same-id restart failed");
            anyhow::ensure!(
                window(&first, &format!("{a}-sic")) == Some(receiver),
                "receiver changed during handover"
            );
            println!(
                "{}",
                serde_json::json!({"event":"competition-handover","senderPid":second.0.dwProcessId,"exitCode":second_code,"ownerPid":first.0.dwProcessId,"receiverHwnd":receiver.0 as usize,"ownerVisible":true,"evidence":"real sender exited successfully and hidden owner became visible"})
            );
            let other_args = command(second_exe, b, true, 30);
            let other = launch(&other_args, &desktop_name, &job)?;
            let mut other_main = HWND::default();
            let mut other_receiver = HWND::default();
            wait_until(&monitor, 60, || {
                anyhow::ensure!(alive(&first) && alive(&other), "distinct-id owner exited");
                other_main = window(&other, "Zed::Window").unwrap_or_default();
                other_receiver = window(&other, &format!("{b}-sic")).unwrap_or_default();
                Ok(!other_main.0.is_null() && !other_receiver.0.is_null())
            })?;
            anyhow::ensure!(
                other_receiver != receiver && !unsafe { IsWindowVisible(other_main).as_bool() },
                "distinct identity did not stay independent"
            );
            println!(
                "{}",
                serde_json::json!({"event":"competition-independent","pid":other.0.dwProcessId,"mainHwnd":other_main.0 as usize,"receiverHwnd":other_receiver.0 as usize,"visible":false})
            );
            wait_until(&monitor, 45, || Ok(!alive(&first) && !alive(&other)))?;
            let codes = [exit_code(&first)?, second_code, exit_code(&other)?];
            anyhow::ensure!(codes == [0, 0, 0], "competition owner exit failed");
            println!(
                "{}",
                serde_json::json!({"event":"competition-result","mode":mode,"exitCodes":codes,"foregroundViolations":usize::from(monitor.violated.load(Ordering::Relaxed)),"desktopSwitched":false,"pids":[first.0.dwProcessId,second.0.dwProcessId,other.0.dwProcessId]})
            );
        }
        "initial-race" => {
            let first_args = command(exe, a, true, 5);
            let second_args = command(second_exe, a, true, 5);
            let first = launch_suspended(&first_args, &desktop_name, &job)?;
            let second = launch_suspended(&second_args, &desktop_name, &job)?;
            resume(&first, &first_args)?;
            resume(&second, &second_args)?;
            let class = format!("{a}-sic");
            let mut first_windows = None;
            let mut second_windows = None;
            wait_until(&monitor, 30, || {
                let first_alive = alive(&first);
                let second_alive = alive(&second);
                first_windows = Some((window(&first, "Zed::Window"), window(&first, &class)));
                second_windows = Some((window(&second, "Zed::Window"), window(&second, &class)));
                Ok(
                    (first_windows.is_some_and(|(_, receiver)| receiver.is_some())
                        && !second_alive)
                        || (second_windows.is_some_and(|(_, receiver)| receiver.is_some())
                            && !first_alive),
                )
            })?;
            let first_won = first_windows.is_some_and(|(_, receiver)| receiver.is_some());
            let second_won = second_windows.is_some_and(|(_, receiver)| receiver.is_some());
            anyhow::ensure!(
                first_won ^ second_won,
                "initial ownership race was ambiguous"
            );
            let (winner, loser, winner_windows) = if first_won {
                (&first, &second, first_windows.unwrap())
            } else {
                (&second, &first, second_windows.unwrap())
            };
            anyhow::ensure!(
                alive(winner) && !alive(loser),
                "initial race winner state changed"
            );
            let loser_code = exit_code(loser)?;
            anyhow::ensure!(loser_code == 0, "initial race loser failed");
            let winner_main = winner_windows
                .0
                .context("initial race winner window missing")?;
            let winner_receiver = winner_windows.1.unwrap();
            println!(
                "{}",
                serde_json::json!({"event":"competition-initial-race","winnerPid":winner.0.dwProcessId,"winnerMainHwnd":winner_main.0 as usize,"winnerReceiverHwnd":winner_receiver.0 as usize,"winnerVisible":unsafe { IsWindowVisible(winner_main).as_bool() },"loserPid":loser.0.dwProcessId,"loserExitCode":loser_code,"simultaneousResume":true})
            );
            wait_until(&monitor, 15, || Ok(!alive(winner)))?;
            let codes = [exit_code(&first)?, exit_code(&second)?];
            anyhow::ensure!(codes == [0, 0], "initial race owner exit failed");
            println!(
                "{}",
                serde_json::json!({"event":"competition-result","mode":mode,"exitCodes":codes,"foregroundViolations":usize::from(monitor.violated.load(Ordering::Relaxed)),"desktopSwitched":false,"pids":[first.0.dwProcessId,second.0.dwProcessId]})
            );
        }
        "owner-takeover" => {
            let owner_args = command(exe, a, true, 2);
            let owner = launch(&owner_args, &desktop_name, &job)?;
            let mut owner_main = HWND::default();
            let mut owner_receiver = HWND::default();
            wait_until(&monitor, 30, || {
                anyhow::ensure!(alive(&owner), "owner exited before ready");
                owner_main = window(&owner, "Zed::Window").unwrap_or_default();
                owner_receiver = window(&owner, &format!("{a}-sic")).unwrap_or_default();
                Ok(!owner_main.0.is_null() && !owner_receiver.0.is_null())
            })?;
            println!(
                "{}",
                serde_json::json!({"event":"competition-owner","pid":owner.0.dwProcessId,"mainHwnd":owner_main.0 as usize,"receiverHwnd":owner_receiver.0 as usize,"visible":false})
            );
            wait_until(&monitor, 10, || Ok(!alive(&owner)))?;
            let owner_code = exit_code(&owner)?;
            anyhow::ensure!(owner_code == 0, "owner did not exit cleanly");
            let successor_args = command(second_exe, a, false, 5);
            let successor = launch(&successor_args, &desktop_name, &job)?;
            let mut successor_main = HWND::default();
            let mut successor_receiver = HWND::default();
            wait_until(&monitor, 30, || {
                anyhow::ensure!(alive(&successor), "successor exited before ready");
                successor_main = window(&successor, "Zed::Window").unwrap_or_default();
                successor_receiver = window(&successor, &format!("{a}-sic")).unwrap_or_default();
                Ok(!successor_main.0.is_null() && !successor_receiver.0.is_null())
            })?;
            println!(
                "{}",
                serde_json::json!({"event":"competition-takeover","ownerPid":owner.0.dwProcessId,"ownerExitCode":owner_code,"ownerReceiverHwnd":owner_receiver.0 as usize,"successorPid":successor.0.dwProcessId,"successorMainHwnd":successor_main.0 as usize,"successorReceiverHwnd":successor_receiver.0 as usize,"successorVisible":unsafe { IsWindowVisible(successor_main).as_bool() },"evidence":"successor acquired the mutex and created a receiver after the owner exited"})
            );
            wait_until(&monitor, 15, || Ok(!alive(&successor)))?;
            let successor_code = exit_code(&successor)?;
            anyhow::ensure!(successor_code == 0, "successor exit failed");
            let codes = [owner_code, successor_code];
            println!(
                "{}",
                serde_json::json!({"event":"competition-result","mode":mode,"exitCodes":codes,"foregroundViolations":usize::from(monitor.violated.load(Ordering::Relaxed)),"desktopSwitched":false,"pids":[owner.0.dwProcessId,successor.0.dwProcessId]})
            );
        }
        _ => unreachable!(),
    }
    Ok(())
}
