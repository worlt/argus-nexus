use std::process::Command;

// Never inherit a trial fixture or parent binding from a hosted job.
fn run(args: &[&str], success: bool) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_mft-probe-offline"))
        .env_remove("ARGUS_LAB")
        .env_remove("ARGUS_LAB_PARENT")
        .env_remove("ARGUS_LAB_BINDING")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(if success { 0 } else { 1 }));
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.lines().count(), 1);
    stdout.trim().to_owned()
}

#[test]
fn no_standalone_volume_or_worker_entrypoint() {
    let invalid = "STOP offline stage=setup reason=arguments code=87";
    for name in ["vhdx-lab", "--vhdx-worker"] {
        assert_eq!(run(&[name, "drive:R"], false), invalid);
        assert_eq!(run(&[name, "sample", "R:"], false), invalid);
        let expected = if !cfg!(all(windows, feature = "vhdx-lab")) {
            invalid
        } else if name == "vhdx-lab" {
            "STOP offline stage=open reason=io code=5"
        } else {
            "STOP offline stage=access reason=denied code=5"
        };
        for case in [
            "sample",
            "gap",
            "gap-pending",
            "gap-tail",
            "unbind",
            "remount",
            "reuse",
            "loss-read",
        ] {
            assert_eq!(run(&[name, case], false), expected);
        }
    }
    for name in ["vhdx-pin", "vhdx-check", "vhdx-detached", "vhdx-window"] {
        let denied = if cfg!(all(windows, feature = "vhdx-lab")) {
            "STOP offline stage=open reason=io code=5"
        } else {
            invalid
        };
        assert_eq!(run(&[name], false), denied);
        assert_eq!(run(&[name, "untrusted-input"], false), invalid);
    }
}

#[test]
fn synthetic_success_and_short_reads_produce_the_same_complete_result() {
    let normal = run(&[], true);
    assert_eq!(normal, run(&["short"], true));
    assert_eq!(
        normal,
        "DONE offline bytes=8388608 signatures=8192 blocks=3"
    );
}

#[test]
fn failures_have_only_allowlisted_fields_and_never_echo_input_or_panics() {
    for (args, stage, reason, code) in [
        (&["cancel"][..], "monitor", "requested", 995),
        (&["read-error"], "read", "io", 23),
        (&["eof"], "read", "eof", 38),
        (&["panic"], "worker", "panic", 31),
        (&["denied"], "access", "denied", 5),
        (&["wrong-volume"], "access", "identity", 1167),
        (&["untrusted-input"], "setup", "arguments", 87),
        (&["short", "extra"], "setup", "arguments", 87),
    ] {
        assert_eq!(
            run(args, false),
            format!("STOP offline stage={stage} reason={reason} code={code}")
        );
    }
}
