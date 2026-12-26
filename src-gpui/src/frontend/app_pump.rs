//! One App task owns the Host receiver. No window, entity or UI timer is
//! needed to run main-thread work, request a window or finish a quit.
use super::backend::settings_edit::{self, Quit};
use super::{
    Answer, AnyWindowHandle, App, Context, Desktop, Host, Options, WeakEntity, open_desktop,
};
use crate::native_runtime::HostEvent;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Saves {
    in_flight: bool,
    waiting: usize,
    monitors: bool,
}

impl Saves {
    fn from_view(view: &Desktop) -> Self {
        Self {
            in_flight: view.awaits(&Answer::Settings),
            waiting: view.settings_queue.waiting(),
            monitors: view.monitor_changes_waiting(),
        }
    }

    fn quit(&self, host: &Host, elapsed: Duration) -> Quit {
        settings_edit::quit(
            self.in_flight || self.monitors || !host.settings_saves_settled(),
            self.waiting,
            elapsed,
        )
    }

    fn settled_revision(&self, host: &Host) -> Option<u64> {
        if self.in_flight || self.monitors || self.waiting != 0 {
            return None;
        }
        host.settled_settings_revision()
    }
}

impl Desktop {
    fn save_revision(&self) -> Option<(u64, u64)> {
        Some((
            Saves::from_view(self).settled_revision(&self.host)?,
            self.prefs.revision(),
        ))
    }

    /// The fade and all writes must finish for this exact window. Showing it
    /// again drops this task, including a checkpoint already in progress.
    pub(super) fn check_tray_save(&mut self, window: &gpui_kit::Window, cx: &mut Context<Self>) {
        if self
            .host
            .get_window("main")
            .is_some_and(|w| matches!(w.is_visible(), Ok(false)))
        {
            self.perf.space = None;
        }
        self.tray_save = None;
        if !self.held.settings.ultra_lightweight || !crate::shell::independent_host(&self.host) {
            return;
        }
        let host = self.host.clone();
        let started = Instant::now();
        self.tray_save = Some(cx.spawn_in(window, async move |view, cx| {
            smol::Timer::after(Duration::from_millis(100)).await;
            while started.elapsed() < settings_edit::QUIT_WAIT {
                if host.exit_code().is_some() {
                    return;
                }
                let Ok(check) = view.update_in(cx, |this, _, _| {
                    if !matches!(this.host.get_window("main")?.is_visible(), Ok(false))
                        || crate::shell::flyout_open()
                        || this.card_waiting()
                        || !this.pending.is_empty()
                    {
                        return None;
                    }
                    Some((this.save_revision()?, this.prefs.checkpoint()))
                }) else {
                    return;
                };
                let Some((revision, prefs)) = check else {
                    smol::Timer::after(Duration::from_millis(50)).await;
                    continue;
                };
                let remaining = settings_edit::QUIT_WAIT.saturating_sub(started.elapsed());
                let Some((settings, preferences)) =
                    confirm_writes(host.clone(), prefs, remaining).await
                else {
                    break;
                };
                if !settings || !preferences {
                    argus_core::diagnostics::warn(
                        "tray save incomplete",
                        format!("settings={settings}; preferences={preferences}"),
                    );
                    return;
                }
                let checked = view.update_in(cx, |this, window, cx| {
                    if this.save_revision() != Some(revision)
                        || !this.pending.is_empty()
                        || this.card_waiting()
                    {
                        return false;
                    }
                    if host.exit_code().is_some()
                        || !host.settings().get().ultra_lightweight
                        || !host
                            .get_window("main")
                            .is_some_and(|w| matches!(w.is_visible(), Ok(false)))
                        || crate::shell::flyout_open()
                        || this.interaction_snapshot().validate().is_none()
                        || this.overlay.modal.is_some()
                        || this.control_paused
                        || (host.test_mode()
                            && std::env::var("ARGUS_TEST_KEEP_MAIN").as_deref() == Ok("1"))
                        || !this.monitors_ready()
                    {
                        return true;
                    }
                    this.save_interaction_snapshot();
                    // Detach the main swap chain before dropping the window.
                    // The shared device can otherwise retain its last targets.
                    super::charts::release_textures(window, cx);
                    this.release_tray(Some(window), cx);
                    window.suspend_hidden_surface(cx);
                    this.park_monitors(cx);
                    window.remove_window();
                    true
                });
                if !matches!(checked, Ok(false)) {
                    return;
                }
            }
            argus_core::diagnostics::warn("tray save incomplete", "timeout or worker unavailable");
        }));
    }
}

async fn confirm_writes(
    host: Host,
    prefs: std::sync::mpsc::Receiver<bool>,
    remaining: Duration,
) -> Option<(bool, bool)> {
    smol::future::or(
        async move {
            smol::Timer::after(remaining).await;
            None
        },
        smol::unblock(move || {
            let settings = host.settings().flush().is_ok();
            let preferences = prefs.recv_timeout(remaining).ok()?;
            Some((settings, preferences))
        }),
    )
    .await
}

#[derive(Clone)]
struct Main {
    handle: AnyWindowHandle,
    view: WeakEntity<Desktop>,
}

// The Windows platform applies both transitions synchronously (Task::ready).
// Never block the message pump waiting for a task scheduled on this thread.
#[cfg(windows)]
fn switch_graphics(cx: &App, request: gpui_kit::gpui::WindowingRequest) -> anyhow::Result<()> {
    use futures_util::FutureExt;
    cx.request_windowing(request)
        .now_or_never()
        .ok_or_else(|| anyhow::anyhow!("pending Windows graphics transition"))?
}

#[cfg(windows)]
fn can_suspend_graphics(host: &Host, cx: &App) -> bool {
    // Even a hidden flyout still owns the device. GPUI also checks its
    // window table atomically with the transition on the UI thread.
    host.hwnd().is_none()
        && host.exit_code().is_none()
        && cx.try_global::<super::monitors::Background>().is_some()
        && host.settings().get().ultra_lightweight
        && cx.windows().is_empty()
        && cx.graphical_environment().is_some()
}

impl Main {
    fn open(host: &Host, options: &Options, cx: &mut App) -> anyhow::Result<Self> {
        #[cfg(windows)]
        if cx.graphical_environment().is_none() {
            use gpui_kit::gpui::{GraphicalEnvironment, WindowingRequest};
            switch_graphics(
                cx,
                WindowingRequest::Windowed(GraphicalEnvironment::detect()),
            )
            .inspect_err(|_| argus_core::diagnostics::warn("tray graphics resume", "failed"))?;
        }
        let (handle, root) = open_desktop(host.clone(), options.clone(), true, cx)?;
        Ok(Self {
            handle,
            view: root.read(cx).desktop.downgrade(),
        })
    }

    fn deliver(&self, cx: &mut App) -> Saves {
        // The first wake may precede layout, when GPUI cannot yet locate the
        // window by entity. Use the actual window handle, including while hidden.
        self.handle
            .update(cx, |_, window, cx| {
                self.view.update(cx, |this, cx| {
                    this.notifications(window, cx);
                    Saves::from_view(this)
                })
            })
            .and_then(|result| result)
            .unwrap_or_default()
    }
}

pub(super) fn start(host: Host, options: Options, cx: &mut App) {
    let receiver = host.notifications();
    let initial = if options.test && options.hidden && options.fixture.is_some() {
        // Exercise the windowless wake path in the isolated fixture runner.
        // Only the probe may show this window, always without activation.
        host.request_main_window(crate::window_controller::MainWindowRequest::Show);
        None
    } else {
        Some(Main::open(&host, &options, cx).expect("create native window"))
    };
    let main = Rc::new(RefCell::new(initial));
    let current = main.clone();
    let owner = host.clone();
    let mut cleanup = None;
    cx.on_window_closed(move |cx, id| {
        if current
            .borrow()
            .as_ref()
            .is_some_and(|main| main.handle.window_id() == id)
        {
            current.take();
            owner.unbind_window();
            owner.wake();
            // WindowsWindow drops the native handle asynchronously. Wait for
            // the final renderer work before trimming, never trim a restored UI.
            let host = owner.clone();
            // Replacing the task cancels the previous close's grace period.
            cleanup.replace(cx.spawn(async move |cx| {
                smol::Timer::after(Duration::from_millis(500)).await;
                cx.update(|_| {
                    if host.hwnd().is_none() && host.exit_code().is_none() {
                        crate::memory_pressure::release_process_memory();
                    }
                });
                // Keep the device warm for quick reopenings. A later wake
                // recreates it with the user's existing adapter request.
                #[cfg(windows)]
                if cx.update(|cx| can_suspend_graphics(&host, cx)) {
                    smol::Timer::after(Duration::from_millis(2500)).await;
                    cx.update(|cx| {
                        if can_suspend_graphics(&host, cx)
                            && switch_graphics(cx, gpui_kit::gpui::WindowingRequest::Headless)
                                .is_err()
                        {
                            argus_core::diagnostics::warn("tray graphics suspend", "failed");
                        }
                    });
                }
            }));
        }
    })
    .detach();
    if options.test || options.control_stdin {
        listen(host.clone(), options.test);
    }
    cx.spawn(async move |cx| {
        let mut quitting = None;
        loop {
            if quitting.is_some() {
                // Only a pending quit needs a retry timer. The pump otherwise sleeps.
                smol::Timer::after(Duration::from_millis(50)).await;
            } else if receiver.recv().await.is_err() {
                break;
            }
            let done = cx.update(|cx| {
                host.run_main_tasks();
                if main.borrow().is_none() {
                    super::monitors::Background::sample(&host, cx);
                }
                let request = host.take_main_window_request();
                let surface = main.borrow().is_none() && host.needs_surface();
                if (request.is_some() || surface) && host.exit_code().is_none() {
                    // Both requests were made while absent. A delayed toggle must
                    // never hide a window just created for an earlier request.
                    if main.borrow().is_none() {
                        let mut hidden = options.clone();
                        hidden.hidden = true;
                        if let Some(background) = cx.try_global::<super::monitors::Background>() {
                            if let Some((width, height)) = background.client_size {
                                hidden.width = width;
                                hidden.height = height;
                            }
                            if request.is_some() {
                                crate::memory_pressure::set_eco_qos(false);
                            }
                        }
                        match Main::open(&host, &hidden, cx) {
                            Ok(view) => main.replace(Some(view)),
                            Err(_) => {
                                if host.settings().get().ultra_lightweight {
                                    crate::memory_pressure::set_eco_qos(true);
                                }
                                // Keep the queue intact for the next explicit request.
                                if options.test {
                                    host.exit(1);
                                }
                                return false;
                            }
                        };
                    }
                    if request.is_some() && !options.test {
                        let host = host.clone();
                        cx.defer(move |_| {
                            if host.exit_code().is_none() && host.hwnd().is_some() {
                                crate::shell::show_main(&host);
                            }
                        });
                    }
                }
                let target = main.borrow().clone();
                if surface
                    && request.is_none()
                    && let Some(view) = &target
                {
                    let _ = view.handle.update(cx, |_, window, cx| {
                        let _ = view
                            .view
                            .update(cx, |this, cx| this.check_tray_save(window, cx));
                    });
                }
                let saves = target.map(|view| view.deliver(cx)).unwrap_or_default();
                if host.exit_code().is_none() {
                    return false;
                }
                let asked = quitting.get_or_insert_with(Instant::now);
                match saves.quit(&host, asked.elapsed()) {
                    Quit::Wait => return false,
                    Quit::Leave => argus_core::diagnostics::warn(
                        "quit before settings were saved",
                        format!(
                            "in_flight={}; waiting={}; monitor_changes_waiting={}; writing={}",
                            saves.in_flight,
                            saves.waiting,
                            saves.monitors,
                            !host.settings_saves_settled()
                        ),
                    ),
                    Quit::Now => {}
                }
                cx.quit();
                true
            });
            if done {
                break;
            }
        }
    })
    .detach();
}

fn listen(host: Host, test: bool) {
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) {
                if value["exit"].as_bool() == Some(true) {
                    host.exit(0);
                } else if test && value["inspectHeap"].as_bool() == Some(true) {
                    // Sample on the control thread even when no main window exists.
                    let heap = crate::memory_pressure::default_heap_usage();
                    println!(
                        "{}",
                        serde_json::json!({
                            "event": "defaultHeap",
                            "allocated": heap.map(|h| h.0),
                            "committed": heap.map(|h| h.1),
                        })
                    );
                } else if test && value["reopenMain"].as_bool() == Some(true) {
                    host.request_main_window(crate::window_controller::MainWindowRequest::Show);
                } else if test && let Some(source) = value["wakeMain"].as_str() {
                    let owner = host.clone();
                    let source = source.to_owned();
                    let _ = host.run_on_main_thread(move || {
                        crate::shell::test_window_wake(&owner, &source)
                    });
                } else if test {
                    host.emit(HostEvent::TestControl(value));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{Host, HostEvent, Quit, Saves, confirm_writes, settings_edit::QUIT_WAIT};
    use crate::window_controller::MainWindowRequest;
    use std::{sync::mpsc, time::Duration};

    fn isolated() -> (tempfile::TempDir, Host) {
        let dir = tempfile::tempdir().unwrap();
        let id = format!("{}.test.app-pump", argus_app::config::identifier());
        let host = Host::for_test(id, dir.path());
        (dir, host)
    }

    #[test]
    fn without_a_window_tasks_run_and_ui_events_wait_for_delivery() {
        let (_dir, host) = isolated();
        let receiver = host.notifications();
        host.emit(HostEvent::ThemeChanged { dark: false });
        host.request_main_window(MainWindowRequest::Toggle);
        let owner = host.clone();
        host.run_on_main_thread(move || {
            owner.emit(HostEvent::PreferencesWritten(false));
            owner.emit(HostEvent::ThemeChanged { dark: true });
            owner.request_main_window(MainWindowRequest::Show);
        })
        .unwrap();
        assert!(receiver.try_recv().is_ok());
        host.run_main_tasks();
        assert!(host.get_window("main").is_none());
        assert_eq!(
            host.take_main_window_request(),
            Some(MainWindowRequest::Show)
        );
        assert_eq!(host.take_main_window_request(), None);
        assert!(matches!(
            host.drain_events().as_slice(),
            [
                HostEvent::PreferencesWritten(false),
                HostEvent::ThemeChanged { dark: true }
            ]
        ));
        assert!(host.drain_events().is_empty());
    }

    #[test]
    fn quit_is_bounded_but_a_tray_checkpoint_never_ignores_pending_changes() {
        let (_dir, host) = isolated();
        let saves = Saves::default();
        let before = saves.settled_revision(&host).unwrap();
        let receipt = host.begin_settings_save();
        assert_eq!(saves.quit(&host, Duration::ZERO), Quit::Wait);
        assert_eq!(saves.quit(&host, QUIT_WAIT), Quit::Leave);
        assert!(saves.settled_revision(&host).is_none());
        host.finish_settings_save(receipt, true);
        assert_ne!(saves.settled_revision(&host), Some(before));
        assert_eq!(saves.quit(&host, Duration::ZERO), Quit::Now);
        for pending in [
            Saves {
                monitors: true,
                ..Default::default()
            },
            Saves {
                waiting: 1,
                ..Default::default()
            },
            Saves {
                in_flight: true,
                ..Default::default()
            },
        ] {
            assert!(pending.settled_revision(&host).is_none());
            assert_eq!(pending.quit(&host, Duration::ZERO), Quit::Wait);
        }
    }

    #[test]
    fn write_confirmation_distinguishes_failure_timeout_and_recovery() {
        let (dir, host) = isolated();
        let path = dir.path().join("settings.json");
        std::fs::create_dir(&path).unwrap();
        let _ = host
            .settings()
            .change(|settings| settings.close_to_tray = true);
        let check = |saved| {
            let (tx, rx) = mpsc::channel();
            tx.send(saved).unwrap();
            smol::block_on(confirm_writes(host.clone(), rx, QUIT_WAIT))
        };
        assert_eq!(check(true), Some((false, true)));
        std::fs::remove_dir(&path).unwrap();
        assert_eq!(check(false), Some((true, false)));
        assert_eq!(check(true), Some((true, true)));
        assert!(path.is_file());
        let (_tx, rx) = mpsc::channel();
        assert_eq!(
            smol::block_on(confirm_writes(host, rx, Duration::from_millis(20))),
            None
        );
    }
}
