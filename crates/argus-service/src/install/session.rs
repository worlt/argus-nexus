//! The privileged service runs while the Argus of the account it serves runs.
//! Its registration lets that one account start and stop it, so Argus starts
//! it when it opens and stops it when it quits, with standard rights and no
//! UAC prompt. It no longer starts with Windows: Argus starts it instead.
//! The account gets no other right on the registration.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Security::DACL_SECURITY_INFORMATION;
use windows::Win32::System::Services::*;
use windows::core::PCWSTR;

use super::health::{ServiceStatus, directory};
use super::scm::{query, wait};
use crate::registration::{Service, open, scm};
use crate::security::Descriptor;
use crate::util::{Result, ServiceIssue, issue, win};

/// Windows' default service DACL: SYSTEM and administrators manage it,
/// interactive and service logons query it.
const DEFAULT_DACL: &str = "D:(A;;CCLCSWRPWPDTLOCRRC;;;SY)(A;;CCDCLCSWRPWPDTLOCRSDRCWDWO;;;BA)(A;;CCLCSWLOCRRC;;;IU)(A;;CCLCSWLOCRRC;;;SU)";
/// What the authorized account may do: query, start (RP) and stop (WP).
/// Never change its configuration or its security.
const ACCOUNT_RIGHTS: &str = "CCLCSWRPWPLOCRRC";

/// How long a start waits for a stop still in progress (Argus restarting).
const STOPPING_WAIT: Duration = Duration::from_secs(10);
/// How long a stop waits for a start still in progress.
const STARTING_WAIT: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(100);

/// The service's status was read as this account's, this session: the
/// service is this Argus's to stop when it quits.
static OWNED: AtomicBool = AtomicBool::new(false);

pub(super) fn note_owner(status: &ServiceStatus) {
    if status.authorized && status.damage.is_none() {
        OWNED.store(true, Ordering::Release);
    }
}

/// The registration's DACL for the account `sid` (a string SID, already
/// validated): Windows' default, plus start and stop for that account.
pub(super) fn account_dacl(sid: &str) -> Result<String> {
    let digits = sid.strip_prefix("S-1-").ok_or(87u32)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(87);
    }
    Ok(format!("{DEFAULT_DACL}(A;;{ACCOUNT_RIGHTS};;;{sid})"))
}

/// Lets the account `sid` start and stop `service`, which then starts on
/// demand only. The start type changes only once the account may start it.
pub(super) fn allow_account_control(service: &Service, sid: &str) -> Result<()> {
    let descriptor = Descriptor::new(&account_dacl(sid)?)?;
    crate::util::stage(
        "service SetServiceObjectSecurity",
        unsafe { SetServiceObjectSecurity(service.0, DACL_SECURITY_INFORMATION, descriptor.0) }
            .map_err(win),
    )?;
    crate::util::stage(
        "service ChangeServiceConfigW demand start",
        unsafe {
            ChangeServiceConfigW(
                service.0,
                SERVICE_WIN32_OWN_PROCESS,
                SERVICE_DEMAND_START,
                SERVICE_ERROR(SERVICE_NO_CHANGE),
                PCWSTR::null(),
                None,
                None,
                None,
                None,
                None,
                None,
            )
        }
        .map_err(win),
    )
}

/// Starts the service for this session without UAC. A registration from an
/// earlier version lets only administrators start it: that is access
/// denied (5) for a standard account, until the service is updated.
pub fn start_for_session() -> std::result::Result<ServiceStatus, ServiceIssue> {
    let dir = directory().ok();
    crate::util::stage("privileged service session start", start_now())
        .map_err(|code| issue(code, dir.as_deref()))?;
    super::health::status()
}

fn start_now() -> Result<()> {
    let manager = scm(SC_MANAGER_CONNECT)?;
    let service = open(&manager, SERVICE_START | SERVICE_QUERY_STATUS)?.ok_or(1060u32)?;
    // The Argus before this one may still be stopping it.
    let deadline = Instant::now() + STOPPING_WAIT;
    while query(&service)?.dwCurrentState == SERVICE_STOP_PENDING && Instant::now() < deadline {
        std::thread::sleep(POLL);
    }
    match unsafe { StartServiceW(service.0, None) }.map_err(win) {
        // ERROR_SERVICE_ALREADY_RUNNING
        Ok(()) | Err(1056) => {}
        Err(code) => return Err(code),
    }
    wait(&service, SERVICE_RUNNING)
}

/// Stops the service as this Argus quits, when its status said it is this
/// account's. Asks it to stop and does not wait for it. True when asked.
pub fn stop_for_session() -> std::result::Result<bool, ServiceIssue> {
    if !OWNED.load(Ordering::Acquire) {
        return Ok(false);
    }
    let dir = directory().ok();
    crate::util::stage("privileged service session stop", stop_now())
        .map_err(|code| issue(code, dir.as_deref()))
}

fn stop_now() -> Result<bool> {
    let manager = scm(SC_MANAGER_CONNECT)?;
    let Some(service) = open(&manager, SERVICE_STOP | SERVICE_QUERY_STATUS)? else {
        return Ok(false);
    };
    let deadline = Instant::now() + STARTING_WAIT;
    let mut state = query(&service)?.dwCurrentState;
    while state == SERVICE_START_PENDING && Instant::now() < deadline {
        std::thread::sleep(POLL);
        state = query(&service)?.dwCurrentState;
    }
    if state != SERVICE_RUNNING {
        return Ok(false);
    }
    let mut status = SERVICE_STATUS::default();
    unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut status) }.map_err(win)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::account_dacl;

    #[test]
    fn the_account_may_start_and_stop_but_not_reconfigure() {
        let sid = "S-1-5-21-1004336348-1177238915-682003330-1001";
        let dacl = account_dacl(sid).unwrap();
        assert!(dacl.ends_with(&format!("(A;;CCLCSWRPWPLOCRRC;;;{sid})")));
        let account = dacl.rsplit('(').next().unwrap();
        for right in ["DC", "SD", "WD", "WO", "DT"] {
            assert!(!account.contains(right), "{right} granted");
        }
        // The rest stays Windows' default.
        assert!(dacl.starts_with("D:(A;;CCLCSWRPWPDTLOCRRC;;;SY)"));
    }

    #[test]
    fn only_a_plain_string_sid_goes_into_the_dacl() {
        for bad in [
            "",
            "S-1-",
            "BA",
            "S-1-5)(A;;GA;;;WD",
            "S-1-5-21-1 ",
            "s-1-5-18",
        ] {
            assert_eq!(account_dacl(bad), Err(87), "{bad:?}");
        }
    }
}
