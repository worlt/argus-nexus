//! What the log records for bug reports, beyond operation failures: the
//! environment at start, which sensors this PC offers (once, after the first
//! sample) and the state of the privileged features. Reviewed failure paths
//! are explicit fields; raw errors, command
//! arguments, account names, machine names and network addresses are excluded.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::{fs::File, io::Read};

use argus_core::{Snapshot, hardware::GpuPowerSource};
use sha2::{Digest, Sha256};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION_TYPE, TOKEN_QUERY, TokenElevationType,
    TokenElevationTypeDefault, TokenElevationTypeFull, TokenElevationTypeLimited,
};
use windows::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{PCWSTR, w};

/// One line about the system Argus runs on.
pub fn log_environment(elevated: bool) {
    log::info!(
        "environment: {}, arch {}, renderer {}, {} ({}), language {}",
        windows_version().unwrap_or("unknown"),
        std::env::consts::ARCH,
        "GPUI",
        if elevated {
            "administrator"
        } else {
            "standard user"
        },
        token_kind(),
        argus_core::i18n::locale().tag(),
    );
}

/// "Windows 11 24H2 (build 26100.4061)".
pub(crate) fn windows_version() -> Option<&'static str> {
    static VERSION: OnceLock<Option<String>> = OnceLock::new();
    VERSION.get_or_init(read_windows_version).as_deref()
}

fn read_windows_version() -> Option<String> {
    const KEY: PCWSTR = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let text = |name: PCWSTR| {
        let mut buf = [0u16; 64];
        let mut size = size_of_val(&buf) as u32;
        let ok = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                KEY,
                name,
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        }
        .is_ok();
        ok.then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
    };
    let mut ubr = 0u32;
    let mut size = size_of::<u32>() as u32;
    let has_ubr = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            KEY,
            w!("UBR"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut ubr).cast()),
            Some(&mut size),
        )
    }
    .is_ok();
    let build = text(w!("CurrentBuild"))
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|&build| build > 0)?;
    let name = if build >= 22000 {
        "Windows 11"
    } else {
        "Windows 10"
    };
    let release = text(w!("DisplayVersion"))
        .filter(|v| v.len() <= 16 && v.bytes().all(|c| c.is_ascii_alphanumeric()))
        .map(|v| format!(" {v}"))
        .unwrap_or_default();
    let ubr = if has_ubr {
        format!(".{ubr}")
    } else {
        String::new()
    };
    Some(format!("{name}{release} (build {build}{ubr})"))
}

/// Whether the account has a split token (UAC) and which half Argus runs with:
/// it decides how the task manager replacement starts the interface.
fn token_kind() -> &'static str {
    let mut token = HANDLE::default();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) }.is_err() {
        return "token unknown";
    }
    let mut kind = TOKEN_ELEVATION_TYPE::default();
    let mut size = 0;
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevationType,
            Some((&raw mut kind).cast()),
            size_of::<TOKEN_ELEVATION_TYPE>() as u32,
            &mut size,
        )
    }
    .is_ok();
    unsafe {
        let _ = CloseHandle(token);
    }
    if !ok {
        "token unknown"
    } else if kind == TokenElevationTypeDefault {
        "no split token"
    } else if kind == TokenElevationTypeFull {
        "elevated split token"
    } else if kind == TokenElevationTypeLimited {
        "limited split token"
    } else {
        "token unknown"
    }
}

static HARDWARE_LOGGED: AtomicBool = AtomicBool::new(false);
/// Serializes the automatic service start with host shutdown. The status check
/// runs on a detached thread, so a plain atomic "started" flag can race with
/// shutdown and let that thread start the service after the host has exited.
static SERVICE_LIFECYCLE: Mutex<ServiceLifecycle> = Mutex::new(ServiceLifecycle::new());
/// Samples so far without per-process network; `u32::MAX` once it was there.
static WITHOUT_NETWORK: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Default)]
struct ServiceLifecycle {
    shutting_down: bool,
    started_by_host: bool,
}

impl ServiceLifecycle {
    const fn new() -> Self {
        Self {
            shutting_down: false,
            started_by_host: false,
        }
    }
}

/// Reviewed model fields only, not arbitrary error text or device instance IDs.
/// Registry descriptions can contain control characters, so keep each label
/// bounded and escaped before including it in the shareable startup log.
fn hardware_label(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return "unavailable".into();
    }
    value
        .chars()
        .take(128)
        .flat_map(char::escape_default)
        .collect()
}

/// Which sensors this PC offers, from the first sample: the usual answer to
/// "why is there no temperature / power on my machine". Runs for every sample:
/// per-process network comes from the privileged service or the ETW session,
/// which answer a sample or more after the first, so its line follows when it
/// turns up.
pub fn log_hardware_once(s: &Snapshot) {
    let (without, from) = network_step(WITHOUT_NETWORK.load(Ordering::Relaxed), s.process_network);
    // Only the sampling thread calls this.
    WITHOUT_NETWORK.store(without, Ordering::Relaxed);
    if let Some(sample) = from {
        log::info!("per-process network: yes from sample {sample}");
    }
    if HARDWARE_LOGGED.swap(true, Ordering::Relaxed) {
        return;
    }
    let hw = &s.hardware;
    let power = match (hw.power.package, hw.power.cores) {
        (Some(_), Some(_)) => "package and cores",
        (Some(_), None) => "package",
        (None, Some(_)) => "cores",
        (None, None) => "none",
    };
    let clock = hw
        .cpu_mhz
        .map_or_else(|| "unavailable".to_owned(), |mhz| format!("{mhz} MHz"));
    let clocks_read = hw.core_mhz.iter().filter(|mhz| **mhz > 0).count();
    log::info!(
        "cpu: model=\"{}\"; family={}; model_id={}; stepping={}; {} logical; CPU power: {power}; clock: {clock}; per-processor clocks: {clocks_read}/{}",
        hardware_label(&hw.cpu.name),
        hw.cpu.family,
        hw.cpu.model,
        hw.cpu.stepping,
        hw.cpu.logical,
        hw.cpu.logical,
    );
    for (index, g) in hw.gpus.iter().enumerate() {
        let power = if g.board_power.is_some() {
            match g.power_source {
                Some(GpuPowerSource::Nvml) => "watts (NVML board)",
                Some(GpuPowerSource::AdlBoard) => "watts (ADL board)",
                Some(GpuPowerSource::AdlChip) => "watts (ADL chip)",
                Some(GpuPowerSource::Igcl) => "watts (IGCL GPU)",
                Some(GpuPowerSource::IgclChip) => "watts (IGCL chip)",
                Some(GpuPowerSource::Rapl) => "watts (Intel RAPL graphics)",
                Some(GpuPowerSource::RaplMsr) => "watts (Intel RAPL graphics MSR)",
                None => "watts (source unavailable)",
            }
        } else if g.power.is_some() {
            "percent of budget"
        } else {
            "none"
        };
        log::info!(
            "gpu: {}; model=\"{}\"; temperature: {}; power: {power}; clock: {}; intel_integrated={}; kernel_sensor_supported={}; low_power={}",
            index,
            hardware_label(&g.info.name),
            if g.temperature.is_some() {
                "yes"
            } else {
                "none"
            },
            if g.clock_mhz.is_some() { "yes" } else { "none" },
            g.info.intel_integrated,
            g.kernel_sensor_supported,
            g.low_power,
        );
    }
    log::info!(
        "devices: {} disk(s), {} with temperature; {} network adapter(s); {} battery(ies); per-process network: {}",
        hw.disks.len(),
        hw.disks.iter().filter(|d| d.temperature.is_some()).count(),
        hw.nics.len(),
        hw.batteries.len(),
        if s.process_network {
            "yes"
        } else {
            "not in the first sample"
        },
    );
}

/// The count of samples without per-process network after one more, and the
/// sample (from 1) to report it from when it turned up after the first.
fn network_step(without: u32, available: bool) -> (u32, Option<u32>) {
    match (without, available) {
        (u32::MAX, _) => (u32::MAX, None),
        (0, true) => (u32::MAX, None),
        (n, true) => (u32::MAX, Some(n.saturating_add(1))),
        (n, false) => (n.saturating_add(1).min(u32::MAX - 1), None),
    }
}

fn executable_fingerprint() -> std::io::Result<String> {
    let mut image = File::open(std::env::current_exe()?)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let bytes = image.read(&mut buffer)?;
        if bytes == 0 {
            return Ok(hash
                .finalize()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect());
        }
        hash.update(&buffer[..bytes]);
    }
}

fn log_service_status(prefix: &str, s: &argus_service::ServiceStatus) {
    log::info!(
        "{prefix}: {}{}{}{}{}",
        s.state,
        // What a registered service lacks of its files.
        s.damage
            .map(|damage| format!(" ({})", damage.log()))
            .unwrap_or_default(),
        match &s.version {
            Some(v) if v == env!("CARGO_PKG_VERSION") => " (same release version)",
            Some(_) => " (other version)",
            None => "",
        },
        // Only where the authorization record was read and says so.
        if s.other_owner() {
            ", authorized for another account"
        } else {
            ""
        },
        argus_service::status_issue(s)
            .map(|issue| format!(", error: {issue}"))
            .unwrap_or_default(),
    );
}

/// Only start a stopped, intact, self-authorized service when this process is
/// already elevated so startup never triggers a UAC prompt.
fn should_autostart_privileged_service(
    elevated: bool,
    status: &argus_service::ServiceStatus,
) -> bool {
    elevated
        && status.authorized
        && status.state == argus_service::ServiceState::Stopped
        && status.damage.is_none()
        && !status.other_owner()
}

fn maybe_autostart_privileged_service(
    elevated: bool,
    status: &argus_service::ServiceStatus,
    start: impl FnOnce() -> Result<argus_service::ServiceStatus, argus_service::ServiceIssue>,
    on_started: impl FnOnce(argus_service::ServiceStatus),
) {
    if !should_autostart_privileged_service(elevated, status) {
        return;
    }
    let started = {
        let mut lifecycle = SERVICE_LIFECYCLE.lock().unwrap();
        if lifecycle.shutting_down {
            return;
        }
        log::info!(
            "privileged service: stopped at startup while elevated; attempting automatic start"
        );
        match start() {
            Ok(started) => {
                log_service_status("privileged service after automatic start", &started);
                if started.state == argus_service::ServiceState::Running {
                    lifecycle.started_by_host = true;
                    Some(started)
                } else {
                    None
                }
            }
            Err(issue) => {
                log::warn!(
                    "privileged service automatic start failed: {}",
                    issue.diagnostic()
                );
                None
            }
        }
    };
    if let Some(started) = started {
        on_started(started);
    }
}

/// The privileged service and the task manager replacement, as Argus finds
/// them at start. Both checks can take a moment, so this runs on its own thread.
/// When already running elevated and the authorized service is stopped, start
/// it in-process without UAC and refresh sampling + UI state once it is running.
pub fn log_privileged_state(
    elevated: bool,
    on_service_started: impl FnOnce(argus_service::ServiceStatus) + Send + 'static,
) {
    std::thread::spawn(move || {
        // Test packages can share a release number. Hash the running image,
        // including a task-manager copy, off the UI and sampling threads.
        match executable_fingerprint() {
            Ok(hash) => log::info!("running binary: sha256={hash}"),
            Err(error) => log::warn!(
                "running binary fingerprint unavailable: os error {:?}",
                error.raw_os_error()
            ),
        }
        match argus_service::status() {
            Ok(s) => {
                log_service_status("privileged service", &s);
                maybe_autostart_privileged_service(
                    elevated,
                    &s,
                    || argus_service::manage(argus_service::ManageServiceAction::Start),
                    on_service_started,
                );
            }
            Err(e) => log::warn!("privileged service status unavailable: {}", e.diagnostic()),
        }
        match argus_service::taskmgr::status() {
            Ok(s) => log::info!("task manager replacement: {}", s.summary()),
            Err(e) => log::warn!(
                "task manager replacement status unavailable: {}",
                e.diagnostic()
            ),
        }
    });
}

/// Stops only the service that this host auto-started. This is deliberately
/// best-effort and never asks for UAC during process shutdown.
pub fn stop_service_started_by_host(elevated: bool) {
    let should_stop = {
        let mut lifecycle = SERVICE_LIFECYCLE.lock().unwrap();
        lifecycle.shutting_down = true;
        elevated && std::mem::take(&mut lifecycle.started_by_host)
    };
    if !should_stop {
        return;
    }
    match argus_service::manage(argus_service::ManageServiceAction::Stop) {
        Ok(status) => log_service_status("privileged service after host shutdown", &status),
        Err(issue) => log::warn!(
            "privileged service stop at host shutdown failed: {}",
            issue.diagnostic()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopped_authorized_service_autostarts_only_when_elevated() {
        use argus_service::{Damage, ServiceIssue, ServiceState, ServiceStatus};

        let make = |state: ServiceState, authorized: bool| {
            let mut status = ServiceStatus::default();
            status.state = state;
            status.authorized = authorized;
            status
        };

        let mut stopped = make(ServiceState::Stopped, true);
        stopped.error = Some(ServiceIssue::Os { code: 1067 });

        assert!(should_autostart_privileged_service(true, &stopped));
        assert!(!should_autostart_privileged_service(false, &stopped));

        for state in [
            ServiceState::NotInstalled,
            ServiceState::Running,
            ServiceState::StartPending,
            ServiceState::StopPending,
            ServiceState::Broken,
            ServiceState::DeletePending,
            ServiceState::Unavailable,
        ] {
            let status = make(state, true);
            assert!(!should_autostart_privileged_service(true, &status));
        }

        stopped.authorized = false;
        assert!(!should_autostart_privileged_service(true, &stopped));
        stopped.authorized = true;
        stopped.damage = Some(Damage::Image);
        assert!(!should_autostart_privileged_service(true, &stopped));
        stopped.damage = None;

        let mut starts = 0;
        let mut refreshed = Vec::new();
        maybe_autostart_privileged_service(
            false,
            &stopped,
            || {
                starts += 1;
                Ok(make(ServiceState::Running, true))
            },
            |status| refreshed.push(status.state),
        );
        assert_eq!(starts, 0);
        assert!(refreshed.is_empty());

        maybe_autostart_privileged_service(
            true,
            &stopped,
            || {
                starts += 1;
                Err(ServiceIssue::Os { code: 1067 })
            },
            |status| refreshed.push(status.state),
        );
        assert_eq!(starts, 1);
        assert!(refreshed.is_empty());

        maybe_autostart_privileged_service(
            true,
            &stopped,
            || {
                starts += 1;
                Ok(make(ServiceState::Stopped, true))
            },
            |status| refreshed.push(status.state),
        );
        assert_eq!(starts, 2);
        assert!(refreshed.is_empty());

        maybe_autostart_privileged_service(
            true,
            &stopped,
            || {
                starts += 1;
                Ok(make(ServiceState::Running, true))
            },
            |status| refreshed.push(status.state),
        );
        assert_eq!(starts, 3);
        assert_eq!(refreshed, vec![ServiceState::Running]);

        // Shutdown closes the lifecycle before the detached status thread can
        // finish its check. A late automatic start must then be discarded.
        SERVICE_LIFECYCLE.lock().unwrap().shutting_down = true;
        maybe_autostart_privileged_service(
            true,
            &stopped,
            || {
                starts += 1;
                Ok(make(ServiceState::Running, true))
            },
            |status| refreshed.push(status.state),
        );
        assert_eq!(starts, 3);
        assert_eq!(refreshed, vec![ServiceState::Running]);
        *SERVICE_LIFECYCLE.lock().unwrap() = ServiceLifecycle::new();
    }

    #[test]
    fn hardware_labels_are_bounded_and_cannot_forge_log_lines() {
        assert_eq!(hardware_label("  Example CPU  "), "Example CPU");
        assert_eq!(hardware_label(&"x".repeat(129)).len(), 128);
        let label = hardware_label("GPU\n\r\t\"\\\u{202e}");
        assert!(!label.chars().any(char::is_control));
        assert!(label.contains("\\n"));
        assert!(label.contains("\\\""));
        assert!(label.contains("\\u{202e}"));
        assert!(!hardware_label(" \t ").is_empty());
    }

    #[test]
    fn per_process_network_is_reported_when_it_turns_up() {
        // There in the first sample: the devices line says so, nothing more.
        assert_eq!(network_step(0, true), (u32::MAX, None));
        // Missing at first, there from the third sample: one line for it.
        let (n, from) = network_step(0, false);
        assert_eq!(from, None);
        let (n, from) = network_step(n, false);
        assert_eq!(from, None);
        let (n, from) = network_step(n, true);
        assert_eq!(from, Some(3));
        // Once only, whatever follows.
        assert_eq!(network_step(n, false), (u32::MAX, None));
        assert_eq!(network_step(n, true), (u32::MAX, None));
        // Never there: the count stops short of the "was there" mark.
        assert_eq!(network_step(u32::MAX - 1, false), (u32::MAX - 1, None));
    }
}
