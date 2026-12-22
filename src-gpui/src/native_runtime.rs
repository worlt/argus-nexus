//! Application services and local notifications, independent of a browser runtime.
use crate::{
    AppState, HistoryDir, Latest,
    hotkey::HotkeyState,
    settings::SettingsStore,
    update_state::{UpdateStatus, Updates},
};
use argus_app::settings::DeskStyle;
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicI32, AtomicIsize, Ordering},
    },
};
pub use url::Url;
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

pub type Result<T> = anyhow::Result<T>;
pub use argus_app::channel::Channel;
pub struct Config {
    pub identifier: String,
    pub test_mode: bool,
}
pub struct Package {
    pub name: String,
}
#[derive(Clone)]
pub struct Paths {
    id: String,
}
impl Paths {
    pub(crate) fn new(identifier: String) -> Self {
        Self { id: identifier }
    }
}
/// Test identities may keep their folders below a root of their own, so that a
/// sandbox without access to the real application-data folders can run them.
impl Paths {
    fn directory(&self, base: &str) -> Result<PathBuf> {
        self.directory_in(base, |name| std::env::var_os(name))
    }
    /// `<base>\<identifier>`, or `<ARGUS_TEST_DATA_ROOT>\<base>\<identifier>`
    /// for a test identity when that root is set; other identities never move.
    fn directory_in(
        &self,
        base: &str,
        variable: impl Fn(&str) -> Option<std::ffi::OsString>,
    ) -> Result<PathBuf> {
        let test_root = argus_app::nexus_identity::test_data_root_environment_variable();
        if argus_app::config::test_identifier_is_valid(&self.id)
            && let Some(root) = variable(test_root).filter(|root| !root.is_empty())
        {
            return Ok(PathBuf::from(root).join(base).join(&self.id));
        }
        Ok(PathBuf::from(
            variable(base)
                .ok_or_else(|| anyhow::anyhow!("application data directory unavailable"))?,
        )
        .join(&self.id))
    }
    pub fn app_config_dir(&self) -> Result<PathBuf> {
        self.directory("APPDATA")
    }
    pub fn app_local_data_dir(&self) -> Result<PathBuf> {
        self.directory("LOCALAPPDATA")
    }
    pub fn app_log_dir(&self) -> Result<PathBuf> {
        Ok(self.app_local_data_dir()?.join("logs"))
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeskMenuAction {
    Topmost,
    Locked,
    Hide,
    Settings,
    LookStrip,
    LookPanel(DeskStyle),
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RestoredInfo {
    pub from: String,
    pub away_ms: u64,
    pub first_show: Option<bool>,
}

#[derive(Clone, Debug)]
pub enum DesktopMonitorEvent {
    Moved([i32; 2]),
    Menu(DeskMenuAction),
    /// The pointer rests on a group of readings (`shell::desk_hovered`), or
    /// moved on to another after resting: the card of its device opens
    /// beside the monitor, or takes the place of the one open.
    Rest,
    /// A button went down on the monitor: the card that resting there
    /// opened goes.
    Press,
}

#[derive(Clone, Debug)]
pub enum WindowPickOutcome {
    Clicked,
    Cancelled,
    Picked { pid: u64, create_time: Option<i64> },
}

#[derive(Clone, Debug)]
pub enum HostEvent {
    UpdateStatus(UpdateStatus),
    PrivilegedServiceStatus(argus_service::ServiceStatus),
    ThemeChanged {
        dark: bool,
    },
    LanguageChanged,
    Blur,
    Restored(RestoredInfo),
    HotkeyChanged,
    ShowUpdate,
    SetUltraLightweight(bool),
    CloseToTray,
    TrayPanel(crate::tray_anchor::Anchor),
    TrayCard {
        open: bool,
        anchor: Option<crate::tray_anchor::Anchor>,
    },
    TrayDismiss,
    TrayWarm {
        soon: bool,
    },
    DesktopMonitor(DesktopMonitorEvent),
    TaskbarMonitor(crate::tray_anchor::Anchor),
    /// The pointer rests on a reading of the taskbar monitor or on the mark
    /// counting those it has no room for (true, `shell::taskbar_hovered`):
    /// that reading's card or the card listing them opens, or takes the
    /// place of the one open; or it clicked there, or the monitor went
    /// (false). A card the pointer leaves for elsewhere goes by itself.
    TaskbarCard(bool),
    /// The readings the taskbar monitor has no room for changed
    /// (`shell::taskbar_cut`).
    TaskbarCut,
    FilesDropped(Vec<String>),
    TaskManagerReady,
    WindowPicked(WindowPickOutcome),
    /// A change `command` made in effect at once was not saved (saved off
    /// the interface thread, after the command answered).
    SettingsNotSaved {
        command: &'static str,
        error: String,
    },
    PreferencesWritten(bool),
    TestControl(serde_json::Value),
}

impl HostEvent {
    pub fn trace_name(&self) -> &'static str {
        match self {
            Self::UpdateStatus(_) => "update-status",
            Self::PrivilegedServiceStatus(_) => "argus-privileged-service-status",
            Self::ThemeChanged { .. } => "argus-theme",
            Self::LanguageChanged => "argus-language",
            Self::Blur => "argus-blur",
            Self::Restored(_) => "argus-restored",
            Self::HotkeyChanged => "argus-hotkey-changed",
            Self::ShowUpdate => "argus-show-update",
            Self::SetUltraLightweight(_) => "argus-set-ultra-lightweight",
            Self::CloseToTray => "argus-close-to-tray",
            Self::TrayPanel(_) => "argus-tray-panel",
            Self::TrayCard { .. } => "argus-tray-card",
            Self::TrayDismiss => "argus-tray-dismiss",
            Self::TrayWarm { .. } => "argus-tray-warm",
            Self::DesktopMonitor(_) => "argus-desktop-monitor",
            Self::TaskbarMonitor(_) => "argus-taskbar-monitor",
            Self::TaskbarCard(_) => "argus-taskbar-card",
            Self::TaskbarCut => "argus-taskbar-cut",
            Self::FilesDropped(_) => "argus-files-dropped",
            Self::TaskManagerReady => "argus-taskmgr-ready",
            Self::WindowPicked(_) => "argus-window-picked",
            Self::SettingsNotSaved { .. } => "argus-settings-not-saved",
            Self::PreferencesWritten(_) => "argus-preferences-written",
            Self::TestControl(_) => "test-control",
        }
    }

    fn dedup_matches(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::UpdateStatus(_), Self::UpdateStatus(_))
                | (
                    Self::PrivilegedServiceStatus(_),
                    Self::PrivilegedServiceStatus(_)
                )
                | (Self::ThemeChanged { .. }, Self::ThemeChanged { .. })
                | (Self::LanguageChanged, Self::LanguageChanged)
                | (Self::TaskbarCut, Self::TaskbarCut)
        )
    }
}

type MainTask = Box<dyn FnOnce() + Send>;
struct Shared {
    config: Config,
    package: Package,
    app: AppState,
    settings: SettingsStore,
    hotkey: HotkeyState,
    latest: Latest,
    history_dir: HistoryDir,
    updates: Updates,
    instance_hwnd: AtomicIsize,
    hwnd: AtomicIsize,
    events: Mutex<VecDeque<HostEvent>>,
    main: Mutex<VecDeque<MainTask>>,
    wake: smol::channel::Sender<()>,
    receiver: smol::channel::Receiver<()>,
    exit: AtomicI32,
    window_controller: Mutex<crate::window_controller::MainWindowController>,
    interaction_snapshot: Mutex<Option<crate::window_controller::InteractionSnapshot>>,
}

pub type Host = HostServices;

#[derive(Clone)]
pub struct HostServices(Arc<Shared>);

impl HostServices {
    pub fn new(
        config: Config,
        app: AppState,
        settings: SettingsStore,
        hotkey: HotkeyState,
        latest: Latest,
        history_dir: HistoryDir,
        updates: Updates,
    ) -> Self {
        let (wake, receiver) = smol::channel::bounded(1);
        let name = if config.identifier == argus_app::config::identifier() {
            argus_app::config::product_name().to_owned()
        } else {
            format!(
                "{} {}",
                argus_app::config::product_name(),
                config.identifier
            )
        };
        Self(Arc::new(Shared {
            config,
            package: Package { name },
            app,
            settings,
            hotkey,
            latest,
            history_dir,
            updates,
            instance_hwnd: AtomicIsize::new(0),
            hwnd: AtomicIsize::new(0),
            events: Mutex::default(),
            main: Mutex::default(),
            wake,
            receiver,
            exit: AtomicI32::new(i32::MIN),
            window_controller: Mutex::default(),
            interaction_snapshot: Mutex::default(),
        }))
    }

    #[cfg(test)]
    pub fn for_test(identifier: impl Into<String>, root: &std::path::Path) -> Self {
        let app = AppState {
            sampler: crate::sampler::Sampler::inactive(),
            elevated: false,
            task_manager_start: false,
            meta: argus_core::meta::MetaStore::inactive(),
            services: argus_core::services::ServiceCatalog::default(),
            rules: Arc::new(argus_service::RuleRunner::inactive()),
        };
        Self::for_test_with(
            identifier,
            &root.join("settings.json"),
            root,
            true,
            true,
            app,
        )
    }

    #[cfg(test)]
    pub fn for_test_with(
        identifier: impl Into<String>,
        settings_path: &std::path::Path,
        history_path: &std::path::Path,
        recording_allowed: bool,
        test_mode: bool,
        app: AppState,
    ) -> Self {
        let identifier = identifier.into();
        let settings = SettingsStore::load(settings_path.to_path_buf());
        let default = history_path.to_path_buf();
        let history_dir = HistoryDir {
            path: std::sync::RwLock::new(default.clone()),
            default,
            recording_allowed,
        };
        let (updates, _) = crate::updater::init_updates(&identifier, settings.unread());
        Self::new(
            Config {
                identifier,
                test_mode,
            },
            app,
            settings,
            HotkeyState::default(),
            Latest::default(),
            history_dir,
            updates,
        )
    }

    pub fn config(&self) -> &Config {
        &self.0.config
    }
    pub fn test_mode(&self) -> bool {
        self.0.config.test_mode
    }
    pub fn package_info(&self) -> &Package {
        &self.0.package
    }
    pub fn path(&self) -> Paths {
        Paths::new(self.0.config.identifier.clone())
    }
    pub fn app(&self) -> &AppState {
        &self.0.app
    }
    pub fn settings(&self) -> &SettingsStore {
        &self.0.settings
    }
    pub fn hotkey(&self) -> &HotkeyState {
        &self.0.hotkey
    }
    pub fn latest(&self) -> &Latest {
        &self.0.latest
    }
    pub fn history_dir(&self) -> &HistoryDir {
        &self.0.history_dir
    }
    pub fn updates(&self) -> &Updates {
        &self.0.updates
    }
    pub fn set_instance_hwnd(&self, hwnd: isize) {
        self.0.instance_hwnd.store(hwnd, Ordering::Release);
    }
    pub fn take_instance_hwnd(&self) -> Option<HWND> {
        let value = self.0.instance_hwnd.swap(0, Ordering::AcqRel);
        (value != 0).then_some(HWND(value as _))
    }
    pub fn instance_hwnd(&self) -> Option<HWND> {
        let value = self.0.instance_hwnd.load(Ordering::Acquire);
        (value != 0).then_some(HWND(value as _))
    }
    pub fn bind_window(&self, hwnd: HWND) {
        self.0.hwnd.store(hwnd.0 as isize, Ordering::Release);
    }
    pub fn unbind_window(&self) {
        self.0.hwnd.store(0, Ordering::Release);
    }
    pub fn hwnd(&self) -> Option<HWND> {
        let value = self.0.hwnd.load(Ordering::Acquire);
        let hwnd = (value != 0).then_some(HWND(value as _))?;
        unsafe { IsWindow(Some(hwnd)).as_bool() }.then_some(hwnd)
    }
    pub fn get_window(&self, label: &str) -> Option<NativeWindow> {
        (label == "main" && self.hwnd().is_some()).then(|| NativeWindow { host: self.clone() })
    }
    pub fn emit(&self, event: HostEvent) {
        if self.hwnd().is_none() && matches!(event, HostEvent::TrayWarm { .. }) {
            return;
        }
        let mut queue = self.0.events.lock().unwrap();
        queue.retain(|queued| !event.dedup_matches(queued));
        queue.push_back(event);
        drop(queue);
        self.wake();
    }
    pub(crate) fn needs_surface(&self) -> bool {
        self.0.events.lock().unwrap().iter().any(|event| {
            matches!(
                event,
                HostEvent::TrayPanel(_)
                    | HostEvent::TrayCard { open: true, .. }
                    | HostEvent::DesktopMonitor(_)
                    | HostEvent::TaskbarMonitor(_)
                    | HostEvent::TaskbarCard(true)
                    | HostEvent::TaskManagerReady
                    | HostEvent::ShowUpdate
                    | HostEvent::SetUltraLightweight(_)
            )
        })
    }
    pub fn wake(&self) {
        let _ = self.0.wake.try_send(());
    }
    pub fn notifications(&self) -> smol::channel::Receiver<()> {
        self.0.receiver.clone()
    }
    /// Run even without a Desktop. Tasks can enqueue more work or request a window.
    pub fn run_main_tasks(&self) {
        let tasks: Vec<_> = self.0.main.lock().unwrap().drain(..).collect();
        for task in tasks {
            task();
        }
    }
    /// Leave notifications queued until a live view can receive them.
    pub fn drain_events(&self) -> Vec<HostEvent> {
        self.0.events.lock().unwrap().drain(..).collect()
    }
    pub fn run_on_main_thread(&self, task: impl FnOnce() + Send + 'static) -> Result<()> {
        self.0.main.lock().unwrap().push_back(Box::new(task));
        self.wake();
        Ok(())
    }
    pub fn request_main_window(&self, request: crate::window_controller::MainWindowRequest) {
        self.0.window_controller.lock().unwrap().request(request);
        self.wake();
    }
    pub fn take_main_window_request(&self) -> Option<crate::window_controller::MainWindowRequest> {
        self.0.window_controller.lock().unwrap().take_request()
    }
    pub fn begin_settings_save(&self) -> u64 {
        self.0.window_controller.lock().unwrap().begin_save()
    }
    pub fn finish_settings_save(&self, receipt: u64, saved: bool) -> bool {
        self.0
            .window_controller
            .lock()
            .unwrap()
            .finish_save(receipt, saved)
    }
    pub fn settings_saves_settled(&self) -> bool {
        self.0.window_controller.lock().unwrap().saves_settled()
    }
    pub fn settled_settings_revision(&self) -> Option<u64> {
        self.0.window_controller.lock().unwrap().settled_revision()
    }
    pub fn failed_settings_saves(&self) -> u64 {
        self.0.window_controller.lock().unwrap().failed_receipts()
    }
    pub fn save_interaction_snapshot(
        &self,
        snapshot: crate::window_controller::InteractionSnapshot,
    ) {
        *self.0.interaction_snapshot.lock().unwrap() = snapshot.validate();
    }
    pub fn take_interaction_snapshot(
        &self,
    ) -> Option<crate::window_controller::InteractionSnapshot> {
        self.0.interaction_snapshot.lock().unwrap().take()
    }
    pub fn exit(&self, code: i32) {
        self.0.exit.store(code, Ordering::Release);
        self.wake();
    }
    pub fn exit_code(&self) -> Option<i32> {
        let code = self.0.exit.load(Ordering::Acquire);
        (code != i32::MIN).then_some(code)
    }
}
#[derive(Clone)]
pub struct NativeWindow {
    host: Host,
}
impl NativeWindow {
    /// Match prepare_hidden_size in display units, independent of content zoom.
    /// Normal placement still comes from Windows for maximized windows.
    pub(crate) fn normal_client_size(&self) -> Option<(f32, f32)> {
        use windows::Win32::{Foundation::RECT, UI::HiDpi::GetDpiForWindow};
        unsafe {
            let hwnd = self.hwnd().ok()?;
            if IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
                return None;
            }
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client).ok()?;
            let dpi = GetDpiForWindow(hwnd);
            if dpi == 0 || client.right <= 0 || client.bottom <= 0 {
                return None;
            }
            let scale = dpi as f32 / 96.;
            Some((client.right as f32 / scale, client.bottom as f32 / scale))
        }
    }

    /// GPUI defers hidden-window placement until activation. Size it without showing or activating it.
    pub fn prepare_hidden_size(&self, width: f32, height: f32) -> Result<()> {
        use windows::Win32::{Foundation::RECT, UI::HiDpi::GetDpiForWindow};
        unsafe {
            let hwnd = self.hwnd()?;
            let mut client = RECT::default();
            let mut frame = RECT::default();
            GetClientRect(hwnd, &mut client)?;
            GetWindowRect(hwnd, &mut frame)?;
            let scale = GetDpiForWindow(hwnd) as f32 / 96.;
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                (width * scale).round() as i32 + frame.right - frame.left - client.right,
                (height * scale).round() as i32 + frame.bottom - frame.top - client.bottom,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE,
            )?;
        }
        Ok(())
    }
    pub fn hwnd(&self) -> Result<HWND> {
        let value = self.host.0.hwnd.load(Ordering::Acquire);
        anyhow::ensure!(value != 0, "window unavailable");
        Ok(HWND(value as _))
    }
    pub fn app_handle(&self) -> &Host {
        &self.host
    }

    pub fn is_visible(&self) -> Result<bool> {
        Ok(unsafe { IsWindowVisible(self.hwnd()?).as_bool() })
    }
    pub fn is_minimized(&self) -> Result<bool> {
        Ok(unsafe { IsIconic(self.hwnd()?).as_bool() })
    }

    pub fn set_title(&self, title: &str) -> Result<()> {
        let text: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        unsafe {
            SetWindowTextW(self.hwnd()?, windows::core::PCWSTR(text.as_ptr()))?;
        }
        Ok(())
    }
    pub fn set_focus(&self) -> Result<()> {
        crate::activation::focus(self.hwnd()?);
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::Paths;
    use std::{ffi::OsString, path::PathBuf};

    fn lookup(root: Option<&str>) -> impl Fn(&str) -> Option<OsString> {
        let root = root.map(OsString::from);
        let test_root = argus_app::nexus_identity::test_data_root_environment_variable().to_owned();
        move |name| {
            if name == "APPDATA" {
                Some(r"C:\fixture\APPDATA".into())
            } else if name == "LOCALAPPDATA" {
                Some(r"C:\fixture\LOCALAPPDATA".into())
            } else if name == test_root {
                root.clone()
            } else {
                None
            }
        }
    }

    #[test]
    fn only_complete_active_test_profiles_use_the_fake_test_data_root() {
        let active = argus_app::config::identifier();
        let test_id = format!("{active}.test.native-1");
        let test = Paths {
            id: test_id.clone(),
        };
        let root = r"D:\fixture\target\test-profiles";
        for base in ["APPDATA", "LOCALAPPDATA"] {
            assert_eq!(
                test.directory_in(base, lookup(Some(root))).unwrap(),
                PathBuf::from(root).join(base).join(&test_id)
            );
        }

        let development_id = argus_app::config::development_identifier(r"D:\fixture\workspace");
        let other_product_id = "dev.contoso.monitor.test.native-1";
        for id in [
            active.to_owned(),
            development_id,
            other_product_id.to_owned(),
        ] {
            for base in ["APPDATA", "LOCALAPPDATA"] {
                assert_eq!(
                    Paths { id: id.clone() }
                        .directory_in(base, lookup(Some(root)))
                        .unwrap(),
                    PathBuf::from(r"C:\fixture").join(base).join(&id)
                );
            }
        }

        let formal = argus_app::nexus_identity::formal_identifier();
        if active != formal {
            assert_eq!(
                Paths {
                    id: format!("{formal}.test.native-1")
                }
                .directory_in("APPDATA", lookup(Some(root)))
                .unwrap(),
                PathBuf::from(r"C:\fixture\APPDATA").join(format!("{formal}.test.native-1"))
            );
        }

        for empty_root in [None, Some("")] {
            assert_eq!(
                test.directory_in("APPDATA", lookup(empty_root)).unwrap(),
                PathBuf::from(r"C:\fixture\APPDATA").join(&test_id)
            );
        }
    }
}
