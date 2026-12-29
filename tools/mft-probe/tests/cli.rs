use std::process::Command;

// Only the new, memory-only binary built from this Cargo manifest.
fn run(args: &[&str], success: bool) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_mft-probe-offline"))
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
