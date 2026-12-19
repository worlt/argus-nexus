//! Read-only checks for sharing PawnIO with either Argus service.

use windows::Win32::Foundation::ERROR_SERVICE_DOES_NOT_EXIST;
use windows::Win32::System::Services::*;
use windows::core::PCWSTR;

use crate::{registration, util};

const ARGUS_SERVICES: [&str; 2] = ["ArgusPrivileged", "ArgusPrivilegedDev"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Observation {
    Missing,
    Stopped,
    Active,
    Unavailable,
}

pub(crate) fn ensure_compatible() -> util::Result<()> {
    if other_argus_active()? {
        Err(util::FOREIGN_SERVICE)
    } else {
        Ok(())
    }
}

/// Reports an active Argus service while refusing to guess when its state is
/// unreadable. A running service may share an already-ready PawnIO device.
pub(crate) fn other_argus_active() -> util::Result<bool> {
    if !crate::identity::is_nexus() {
        return Ok(false);
    }

    let manager = match registration::scm(SC_MANAGER_CONNECT) {
        Ok(manager) => manager,
        Err(code) => {
            argus_core::diagnostics::warn(
                "Nexus sensor service conflict check",
                format!(
                    "service control manager query failed: {}",
                    argus_core::diagnostics::code(code)
                ),
            );
            return Err(util::FOREIGN_SERVICE);
        }
    };
    check_active_services(|name| observe(&manager, name)).inspect_err(|_| {
        argus_core::diagnostics::warn(
            "Nexus sensor service conflict",
            "an Argus service state could not be verified",
        );
    })
}

#[cfg(test)]
fn check_services(mut observe: impl FnMut(&str) -> Observation) -> util::Result<()> {
    if check_active_services(&mut observe)? {
        Err(util::FOREIGN_SERVICE)
    } else {
        Ok(())
    }
}

fn check_active_services(mut observe: impl FnMut(&str) -> Observation) -> util::Result<bool> {
    for name in ARGUS_SERVICES {
        match observe(name) {
            Observation::Missing | Observation::Stopped => {}
            Observation::Active => return Ok(true),
            Observation::Unavailable => return Err(util::FOREIGN_SERVICE),
        }
    }
    Ok(false)
}

fn observe(manager: &registration::Service, name: &str) -> Observation {
    let service = match unsafe {
        OpenServiceW(
            manager.0,
            PCWSTR(crate::util::wide(name).as_ptr()),
            SERVICE_QUERY_STATUS,
        )
    } {
        Ok(service) => registration::Service(service),
        Err(error) if error.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => {
            return Observation::Missing;
        }
        Err(error) => {
            argus_core::diagnostics::warn(
                "Argus service QueryServiceStatusEx precheck",
                format!(
                    "service={name}; {}",
                    argus_core::diagnostics::code(util::win(error))
                ),
            );
            return Observation::Unavailable;
        }
    };

    let mut status = SERVICE_STATUS_PROCESS::default();
    let mut needed = 0;
    let result = unsafe {
        QueryServiceStatusEx(
            service.0,
            SC_STATUS_PROCESS_INFO,
            Some(std::slice::from_raw_parts_mut(
                (&mut status as *mut SERVICE_STATUS_PROCESS).cast(),
                std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
            )),
            &mut needed,
        )
    };
    match result {
        Ok(()) => classify_state(status.dwCurrentState.0),
        Err(error) => {
            argus_core::diagnostics::warn(
                "Argus service QueryServiceStatusEx precheck",
                format!(
                    "service={name}; {}",
                    argus_core::diagnostics::code(util::win(error))
                ),
            );
            Observation::Unavailable
        }
    }
}

fn classify_state(state: u32) -> Observation {
    if state == SERVICE_STOPPED.0 {
        Observation::Stopped
    } else {
        Observation::Active
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ARGUS_SERVICES, Observation, check_active_services, check_services, classify_state,
    };
    use crate::util::FOREIGN_SERVICE;
    use windows::Win32::System::Services::SERVICE_STOPPED;

    #[test]
    fn stopped_or_missing_argus_services_allow_nexus_sensor_startup() {
        let mut queried = Vec::new();
        assert_eq!(
            check_services(|name| {
                queried.push(name.to_owned());
                if name == ARGUS_SERVICES[0] {
                    Observation::Stopped
                } else {
                    Observation::Missing
                }
            }),
            Ok(())
        );
        assert_eq!(
            queried,
            ARGUS_SERVICES
                .iter()
                .map(|name| (*name).to_owned())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn active_argus_service_refuses_startup_without_querying_the_other_service() {
        let mut queried = Vec::new();
        assert_eq!(
            check_services(|name| {
                queried.push(name.to_owned());
                Observation::Active
            }),
            Err(FOREIGN_SERVICE)
        );
        assert_eq!(queried, vec![ARGUS_SERVICES[0].to_owned()]);
    }

    #[test]
    fn shared_sensor_access_is_allowed_only_when_service_state_is_known() {
        assert_eq!(
            check_active_services(|name| {
                if name == ARGUS_SERVICES[0] {
                    Observation::Active
                } else {
                    Observation::Missing
                }
            }),
            Ok(true)
        );
        assert_eq!(
            check_active_services(|_| Observation::Unavailable),
            Err(FOREIGN_SERVICE)
        );
    }

    #[test]
    fn an_unavailable_service_state_fails_closed() {
        assert_eq!(
            check_services(|_| Observation::Unavailable),
            Err(FOREIGN_SERVICE)
        );
    }

    #[test]
    fn pending_running_paused_and_unknown_states_are_all_treated_as_active() {
        for state in [0, 2, 3, 4, 5, 6, 7, u32::MAX] {
            assert_eq!(classify_state(state), Observation::Active, "state={state}");
        }
        assert_eq!(classify_state(SERVICE_STOPPED.0), Observation::Stopped);
    }
}
