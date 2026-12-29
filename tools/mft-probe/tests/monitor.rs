use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, Command, Output, Stdio},
    sync::{Mutex, MutexGuard, mpsc},
    thread,
    time::{Duration, Instant},
};

const COMPLETE: &str = "DONE offline bytes=8388608 signatures=8192 blocks=3 notified=false forced=false exited=true child=0";
const LIMIT: Duration = Duration::from_secs(9);

// Keep only one process trial in flight. A timeout, failed wait or missing
// confirmation poisons the lock before another test can launch a worker.
static TRIAL: Mutex<()> = Mutex::new(());

struct Trial {
    child: Child,
    started: Instant,
    _guard: MutexGuard<'static, ()>,
}

fn spawn(args: &[&str]) -> Trial {
    let guard = TRIAL
        .lock()
        .expect("previous trial failed before confirmation");
    let started = Instant::now();
    let child = Command::new(env!("CARGO_BIN_EXE_mft-probe-offline"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    Trial {
        child,
        started,
        _guard: guard,
    }
}

fn finish(mut child: Child) -> Output {
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() >= LIMIT {
            child.kill().unwrap();
            let until = Instant::now() + Duration::from_secs(2);
            while child.try_wait().unwrap().is_none() {
                assert!(Instant::now() < until, "test process exit unconfirmed");
                thread::sleep(Duration::from_millis(10));
            }
            panic!("offline process exceeded test deadline");
        }
        thread::sleep(Duration::from_millis(10));
    }
    child.wait_with_output().unwrap()
}

fn confirmed(line: &str) -> bool {
    let Some((prefix, state)) = line.split_once(" notified=") else {
        return false;
    };
    if prefix.contains(" exited=") || prefix.contains(" child=") || prefix.contains(" forced=") {
        return false;
    }
    let mut fields = state.split(' ');
    if !matches!(fields.next(), Some("true" | "false"))
        || !matches!(fields.next(), Some("forced=true" | "forced=false"))
        || fields.next() != Some("exited=true")
    {
        return false;
    }
    let Some(exit) = fields.next().and_then(|v| v.strip_prefix("child=")) else {
        return false;
    };
    fields.next().is_none() && (exit.parse::<i32>().is_ok() || (cfg!(unix) && exit == "unknown"))
}

#[test]
fn a_truncated_or_conflicting_report_cannot_release_the_next_trial() {
    assert!(confirmed(COMPLETE));
    for broken in [
        COMPLETE.split_once(" notified=").unwrap().0.to_owned(),
        COMPLETE.replace("exited=true", "exited=false"),
        COMPLETE.replace("notified=false ", ""),
        COMPLETE.replace("child=0", "child="),
        COMPLETE.replace("forced=false", "forced=true exited=false forced=false"),
        format!("{COMPLETE} child=1"),
    ] {
        assert!(!confirmed(&broken));
    }
}

fn report(trial: Trial, code: i32, no_worker: Option<&str>) -> String {
    let out = finish(trial.child);
    assert!(out.stderr.is_empty());
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(code), "{text}");
    assert_eq!(text.lines().count(), 1);
    // Validate before dropping the mutex guard, even if the whole
    // supervision suffix is missing. Only explicit preflight and direct
    // worker cases can finish without a nested worker's exit evidence.
    let line = text.trim_end();
    if let Some(expected) = no_worker {
        assert_eq!(line, expected);
    } else {
        assert!(confirmed(line), "{text}");
    }
    line.to_owned()
}

fn line(trial: Trial, code: i32) -> String {
    report(trial, code, None)
}

fn failed(name: &str) -> String {
    line(spawn(&["monitor", name]), 1)
}

#[test]
fn record_scan_is_supervised_until_exit_and_the_final_event_drain() {
    assert_eq!(
        line(spawn(&["monitor", "records"]), 0),
        "DONE offline records=21 files=5 directories=1 logical=25978 allocated=22568 skipped=1 aliases=1 notified=false forced=false exited=true child=0"
    );
    assert_eq!(
        failed("records-torn"),
        "STOP offline stage=finish reason=incomplete code=13 notified=true forced=false exited=true child=1"
    );
    assert_eq!(
        failed("records-blocked"),
        "STOP offline stage=read reason=io code=23 notified=true forced=true exited=true child=1"
    );
    for (name, reason) in [
        ("records-tail", "storage code=51"),
        ("records-lost", "source-lost code=995"),
    ] {
        assert_eq!(
            failed(name),
            format!(
                "STOP offline stage=event reason={reason} notified=false forced=false exited=true child=0"
            )
        );
    }
}

#[test]
fn binding_or_journal_loss_during_a_short_mft_read_stops_the_worker() {
    for (case, reason) in [
        ("records-unbound", "stage=access reason=identity code=1167"),
        ("records-gap", "stage=event reason=gap code=15011"),
        ("records-loss", "stage=event reason=source-lost code=995"),
    ] {
        assert_eq!(
            failed(case),
            format!("STOP offline {reason} notified=true forced=false exited=true child=1")
        );
    }
}

#[cfg(windows)]
#[test]
fn gap_or_subscription_loss_during_pending_pipe_io_forces_a_confirmed_exit() {
    for (name, reason) in [
        ("records-pending", "stage=event reason=gap code=15011"),
        (
            "records-loss-pending",
            "stage=event reason=source-lost code=995",
        ),
    ] {
        let elapsed = forced(name, reason, false);
        assert!(elapsed >= Duration::from_millis(400));
        assert!(elapsed < Duration::from_secs(4));
    }
}

#[test]
fn pulses_keep_a_long_running_read_alive_and_results_match() {
    for name in ["normal", "short", "slow"] {
        assert_eq!(line(spawn(&["monitor", name]), 0), COMPLETE);
    }
}

#[cfg(windows)]
#[test]
#[ignore = "opt-in, read-only System subscription with a synthetic selector and memory worker"]
fn live_subscription_guards_a_memory_worker_through_final_drain() {
    let child = spawn(&["monitor", "windows-events", "disk:4294967294"]);
    assert_eq!(line(child, 0), COMPLETE);
}

#[test]
fn stop_reasons_survive_the_process_boundary() {
    for (name, stage, reason, code) in [
        ("cancel", "monitor", "requested", 995),
        ("disconnect", "monitor", "disconnected", 995),
        ("miss-heartbeat", "monitor", "heartbeat", 995),
        ("read-error", "read", "io", 23),
        ("eof", "read", "eof", 38),
        ("panic", "worker", "panic", 31),
        ("denied", "access", "denied", 5),
        ("wrong-volume", "access", "identity", 1167),
    ] {
        assert_eq!(
            failed(name),
            format!(
                "STOP offline stage={stage} reason={reason} code={code} notified=true forced=false exited=true child=1"
            )
        );
    }
}

#[test]
fn caller_can_cancel_the_monitor_through_stdin() {
    let mut child = spawn(&["monitor", "slow"]);
    child.child.stdin.take().unwrap().write_all(b"C").unwrap();
    assert_eq!(
        line(child, 1),
        "STOP offline stage=monitor reason=requested code=995 notified=true forced=false exited=true child=1"
    );
}

#[test]
fn early_exit_without_a_terminal_record_fails_closed() {
    assert_eq!(
        failed("crash"),
        "STOP offline stage=monitor reason=exit code=31 notified=false forced=false exited=true child=23"
    );
}

#[test]
fn rejects_unrecognized_inputs_before_spawning_a_worker() {
    for args in [
        &["monitor", "untrusted-input"][..],
        &["monitor", "windows-events"],
        &["monitor", "windows-events", "disk:8 or *"],
        &["monitor", "windows-events", "drive:Q", "extra"],
        &["monitor", "guard-clean", "disk:8"],
        &["monitor", "guard-real"],
        &["--worker", "guard-clean"],
        &["--worker", "windows-events"],
        &["monitor", "hang", "extra"],
        &["hang"],
        &["--worker"],
    ] {
        report(
            spawn(args),
            1,
            Some("STOP offline stage=setup reason=arguments code=87"),
        );
    }
}

fn forced(name: &str, reason: &str, notified: bool) -> Duration {
    let trial = spawn(&["monitor", name]);
    let start = trial.started;
    let result = line(trial, 1);
    let elapsed = start.elapsed();
    let prefix =
        format!("STOP offline {reason} notified={notified} forced=true exited=true child=");
    let exit = result.strip_prefix(&prefix).expect(&result);
    // TerminateProcess and SIGKILL have different status representations.
    #[cfg(windows)]
    assert_eq!(exit, "1");
    #[cfg(unix)]
    assert_eq!(exit, "unknown");
    elapsed
}

#[test]
fn first_error_starts_grace_without_waiting_for_the_total_timeout() {
    let elapsed = forced("error-hang", "stage=read reason=io code=23", true);
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn supervisor_unwind_still_reaps_its_own_hung_worker() {
    let elapsed = forced("monitor-panic", "stage=monitor reason=panic code=31", false);
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn active_cancel_also_forces_a_hung_reader_to_exit() {
    let elapsed = forced(
        "cancel-hang",
        "stage=monitor reason=requested code=995",
        true,
    );
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn absolute_timeout_kills_a_stuck_reader_despite_heartbeat_and_stop_notice() {
    let elapsed = forced("hang", "stage=monitor reason=timeout code=1460", true);
    assert!(elapsed >= Duration::from_millis(4400));
    assert!(elapsed < Duration::from_secs(8));
}

#[test]
fn silent_worker_is_reaped_even_without_a_notice() {
    let elapsed = forced("silent", "stage=monitor reason=timeout code=1460", false);
    assert!(elapsed >= Duration::from_millis(4400));
    assert!(elapsed < Duration::from_secs(8));
}

#[test]
fn matching_synthetic_storage_failure_triggers_emergency_stop() {
    let elapsed = forced("storage-event", "stage=event reason=storage code=23", true);
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn synthetic_event_source_loss_stops_the_worker() {
    let elapsed = forced(
        "event-source-lost",
        "stage=event reason=source-lost code=995",
        true,
    );
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn unrelated_and_wrong_volume_event_bursts_do_not_stop_a_valid_run() {
    assert_eq!(line(spawn(&["monitor", "event-noise"]), 0), COMPLETE);
}

#[test]
fn matching_windows_xml_wins_over_immediate_source_loss_and_cancellation() {
    let elapsed = forced("log-fault", "stage=event reason=storage code=51", true);
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn matching_ntfs_volume_in_windows_xml_also_stops_a_stuck_reader() {
    let elapsed = forced("log-volume", "stage=event reason=storage code=140", true);
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn dropped_or_unresponsive_event_producer_forces_a_stop() {
    for name in ["log-lost", "log-stall"] {
        let elapsed = forced(name, "stage=event reason=source-lost code=995", true);
        let minimum = if name == "log-stall" { 900 } else { 400 };
        assert!(elapsed >= Duration::from_millis(minimum));
        assert!(elapsed < Duration::from_secs(4));
    }
}

#[test]
fn similar_disk_numbers_in_windows_xml_do_not_stop_the_reader() {
    assert_eq!(line(spawn(&["monitor", "log-noise"]), 0), COMPLETE);
}

#[test]
fn structured_event_templates_still_require_an_explicit_matching_identity() {
    let elapsed = forced("log-template", "stage=event reason=storage code=51", true);
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
    assert_eq!(
        line(spawn(&["monitor", "log-missing-identity"]), 0),
        COMPLETE
    );
}

#[test]
fn a_delayed_matching_event_is_processed_before_the_feed_is_finished() {
    let elapsed = forced(
        "log-delayed-fault",
        "stage=event reason=storage code=51",
        true,
    );
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn preflight_rejects_untrusted_bindings_and_bad_sources_before_worker_launch() {
    for (name, reason) in [
        ("guard-denied", "stage=access reason=denied code=5"),
        ("guard-unbound", "stage=access reason=identity code=1167"),
        ("guard-mismatch", "stage=access reason=identity code=1167"),
        ("guard-initial-fault", "stage=event reason=storage code=51"),
        (
            "guard-initial-loss",
            "stage=event reason=source-lost code=995",
        ),
    ] {
        report(
            spawn(&["monitor", name]),
            1,
            Some(&format!("STOP offline {reason}")),
        );
    }
}

#[test]
fn post_exit_fault_loss_and_stall_veto_a_complete_worker_report() {
    for (name, reason) in [
        ("guard-tail-fault", "storage code=51"),
        ("guard-tail-loss", "source-lost code=995"),
        ("guard-tail-stall", "source-lost code=995"),
    ] {
        let trial = spawn(&["monitor", name]);
        let start = trial.started;
        assert_eq!(
            line(trial, 1),
            format!(
                "STOP offline stage=event reason={reason} notified=false forced=false exited=true child=0"
            )
        );
        assert!(start.elapsed() < Duration::from_secs(2));
    }
    assert_eq!(line(spawn(&["monitor", "guard-clean"]), 0), COMPLETE);
}

#[test]
fn a_cooperative_reader_is_cancelled_without_forcing_exit() {
    assert_eq!(
        failed("log-cooperative"),
        "STOP offline stage=event reason=storage code=51 notified=true forced=false exited=true child=1"
    );
}

#[test]
fn a_burst_larger_than_the_queue_cannot_hide_a_fault_or_cause_a_false_stop() {
    let elapsed = forced(
        "log-burst-fault",
        "stage=event reason=storage code=51",
        true,
    );
    assert!(elapsed < Duration::from_secs(4));
    assert_eq!(line(spawn(&["monitor", "log-mixed-noise"]), 0), COMPLETE);
}

#[test]
fn corrupt_xml_stops_a_hung_reader_and_confirms_its_exit() {
    let elapsed = forced(
        "log-corrupt",
        "stage=event reason=source-lost code=995",
        true,
    );
    assert!(elapsed >= Duration::from_millis(400));
    assert!(elapsed < Duration::from_secs(4));
}

#[test]
fn worker_requires_an_initial_heartbeat() {
    let child = spawn(&["--worker", "normal"]);
    // Keep stdin open without sending a pulse.
    report(
        child,
        1,
        Some("STOP offline stage=monitor reason=heartbeat code=995"),
    );
}

#[test]
fn lost_parent_during_a_hung_read_notifies_then_exits_on_its_own() {
    let mut trial = spawn(&["--worker", "hang"]);
    let child = &mut trial.child;
    let output = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            tx.send(line.unwrap()).unwrap();
        }
    });
    let mut input = child.stdin.take().unwrap();
    input.write_all(b"H").unwrap();
    assert_eq!(rx.recv_timeout(LIMIT).unwrap(), "READY offline");
    drop(input);
    assert_eq!(
        rx.recv_timeout(LIMIT).unwrap(),
        "STOP offline stage=monitor reason=disconnected code=995"
    );
    assert!(child.try_wait().unwrap().is_none());
    let out = finish(trial.child);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stderr.is_empty());
    assert_eq!(
        rx.recv_timeout(LIMIT),
        Err(mpsc::RecvTimeoutError::Disconnected)
    );
}
