//! Read-only test evidence from the actual native notification calls.
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::Win32::UI::Shell::{
    NIF_GUID, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFY_ICON_MESSAGE, NOTIFYICONDATAW,
};

static OBSERVATION: Mutex<Option<Value>> = Mutex::new(None);
static ENABLED: AtomicBool = AtomicBool::new(false);

pub(super) fn begin(identifier: &str, executable: &Path) {
    // Require the complete active-product test identity as well as test_mode.
    let args: Vec<_> = std::env::args().skip(1).collect();
    if argus_app::nexus_test::identifier(&args)
        .as_ref()
        .is_none_or(|found| *found != identifier)
    {
        return;
    }
    *OBSERVATION.lock().unwrap() = Some(json!({
        "identifier": identifier,
        "executable": executable,
        "pid": std::process::id(),
        "registered": false,
        "simulatedWrites": 0,
        "calls": [],
    }));
    ENABLED.store(true, Ordering::Release);
}

pub(super) fn record(
    message: NOTIFY_ICON_MESSAGE,
    data: &NOTIFYICONDATAW,
    success: bool,
    simulated: bool,
) {
    if !ENABLED.load(Ordering::Acquire) {
        return;
    }
    let mut slot = OBSERVATION.lock().unwrap();
    let Some(observation) = slot.as_mut() else {
        return;
    };
    observation["guid"] = json!(format!("{:?}", data.guidItem));
    observation["hwnd"] = json!(data.hWnd.0 as usize);
    observation["usesGuid"] = json!(data.uFlags.contains(NIF_GUID));
    if !simulated && success {
        if message == NIM_ADD || message == NIM_MODIFY {
            observation["registered"] = json!(true);
        } else if message == NIM_DELETE {
            observation["registered"] = json!(false);
        }
    }
    if simulated && success && message == NIM_MODIFY {
        observation["simulatedWrites"] =
            json!(observation["simulatedWrites"].as_u64().unwrap_or(0) + 1);
    }
    let calls = observation["calls"].as_array_mut().unwrap();
    // Bound storage even for animated icons and long-running tests.
    if calls.len() == 16 {
        calls.remove(0);
    }
    calls.push(json!({"message": message.0, "success": success, "simulated": simulated}));
}

pub(super) fn snapshot() -> Value {
    OBSERVATION.lock().unwrap().clone().unwrap_or(Value::Null)
}
