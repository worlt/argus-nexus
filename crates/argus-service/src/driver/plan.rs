use windows::Win32::Foundation::{NTSTATUS, RtlNtStatusToDosError};
use windows::Win32::System::Services::{SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS};

use super::package;
use super::probe::{Inspection, inspect_current_with_trace, open};
use super::{MIN_DEVICE_VERSION, NOT_READY, REBOOT_REQUIRED};
use crate::util::{self, Result};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Plan {
    Ready,
    Start,
    Install,
    /// A compatible driver whose `Root\PawnIO` node is gone: official
    /// uninstall, then install, recreates it.
    Reinstall,
    MigrateLegacy,
}

pub(super) fn can_share_without_modification(plan: &Plan) -> bool {
    matches!(plan, Plan::Ready)
}

pub(super) fn plan(installed: bool, compatible: bool, running: bool) -> Plan {
    if !installed || !compatible {
        Plan::Install
    } else if running {
        Plan::Ready
    } else {
        Plan::Start
    }
}

/// The driver creates its device only for the `Root\PawnIO` node, which a
/// rerun of the pinned setup does not restore: it exits 183 while its version
/// is registered. Its uninstall clears that registration (keeping the service
/// and driver package), after which install recreates the node. A driver newer
/// than the pinned setup belongs to other software and is never downgraded.
pub(super) fn missing_node_plan(
    installed: (u32, u32, u32, u32),
    pinned: Option<(u32, u32, u32, u32)>,
) -> Result<Plan> {
    if pinned.is_some_and(|pinned| installed <= pinned) {
        Ok(Plan::Reinstall)
    } else {
        Err(NOT_READY)
    }
}

pub(super) fn package_version() -> Option<(u32, u32, u32, u32)> {
    parse_version(package::version())
}

pub(super) fn parse_version(text: &str) -> Option<(u32, u32, u32, u32)> {
    let parts = text
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<u32>>>()?;
    match parts[..] {
        [a, b, c] => Some((a, b, c, 0)),
        [a, b, c, d] => Some((a, b, c, d)),
        _ => None,
    }
}

pub(super) fn finish_preparation(
    plan: Plan,
    install: impl FnOnce() -> Result<()>,
    start: impl FnOnce() -> Result<()>,
) -> Result<()> {
    if plan == Plan::Ready {
        return Ok(());
    }
    if matches!(plan, Plan::Install | Plan::Reinstall | Plan::MigrateLegacy) {
        install()?;
    }
    start()
}

pub(super) fn installer_exit(code: Option<i32>) -> Result<()> {
    match code.map(|code| code as u32) {
        Some(0) => Ok(()),
        Some(code) => Err(code),
        None => Err(31),
    }
}

pub(super) fn reuse_or_inspect(
    running: bool,
    version: Option<u32>,
    trace: &mut Inspection,
    check_running: impl FnOnce(&mut Inspection) -> Result<()>,
    inspect_image: impl FnOnce(&mut Inspection) -> Result<Plan>,
) -> Result<Plan> {
    if running && version.is_some_and(|version| version >= MIN_DEVICE_VERSION) {
        check_running(trace)?;
        Ok(Plan::Ready)
    } else {
        let plan = inspect_image(trace)?;
        // An updated image on disk cannot replace the still-loaded old code.
        if plan == Plan::Ready && version.is_some_and(|version| version < MIN_DEVICE_VERSION) {
            return Err(REBOOT_REQUIRED);
        }
        Ok(plan)
    }
}

pub(super) fn current_plan() -> Result<Plan> {
    current_plan_with_shared_access(false)
}

/// Inspect whether the existing device can be shared without changing it.
pub(super) fn current_plan_for_shared_access() -> Result<Plan> {
    current_plan_with_shared_access(true)
}

fn current_plan_with_shared_access(shared_access: bool) -> Result<Plan> {
    let Some(service) = util::stage(
        "PawnIO OpenServiceW",
        open(SERVICE_QUERY_CONFIG | SERVICE_QUERY_STATUS),
    )?
    else {
        return Ok(Plan::Install);
    };
    let mut trace = Inspection::default();
    let result = if shared_access {
        super::probe::inspect_current_shared_with_trace(&service, &mut trace)
    } else {
        inspect_current_with_trace(&service, &mut trace)
    };
    if let Err(code) = &result {
        argus_core::diagnostics::warn(
            "PawnIO precheck failed",
            format!(
                "{}; {}",
                argus_core::diagnostics::code(*code),
                trace.summary(&Err(*code))
            ),
        );
    }
    result
}

pub(super) fn normalize_installer_exit(code: Option<i32>, legacy: bool) -> Option<i32> {
    // 2.0.1 returns NTSTATUS, whereas 2.2.0 returns DOS errors.
    code.map(|value| {
        if legacy && value < 0 {
            unsafe { RtlNtStatusToDosError(NTSTATUS(value)) as i32 }
        } else {
            value
        }
    })
}

pub(super) fn migrate_then_install(
    uninstall: impl FnOnce() -> Result<()>,
    removed: impl FnOnce() -> Result<bool>,
    install: impl FnOnce() -> Result<()>,
) -> Result<()> {
    uninstall()?;
    if !removed()? {
        return Err(REBOOT_REQUIRED);
    }
    install()
}

/// Repairs a missing `Root\PawnIO` node (see `missing_node_plan`). The
/// uninstall exits 0 again when nothing is registered, so an interrupted
/// repair can be retried.
pub(super) fn reinstall(
    uninstall: impl FnOnce() -> Result<()>,
    install: impl FnOnce() -> Result<()>,
) -> Result<()> {
    uninstall()?;
    install()
}

#[cfg(test)]
mod shared_access_tests {
    use super::{Plan, can_share_without_modification};

    #[test]
    fn shared_access_requires_an_already_ready_driver() {
        assert!(can_share_without_modification(&Plan::Ready));
        for plan in [
            Plan::Start,
            Plan::Install,
            Plan::Reinstall,
            Plan::MigrateLegacy,
        ] {
            assert!(!can_share_without_modification(&plan));
        }
    }
}
