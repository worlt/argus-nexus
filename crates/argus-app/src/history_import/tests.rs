use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use argus_core::collector::Snapshot;
use argus_core::hardware::Hardware;
use argus_core::history::{self, HistoryRecorder, NEXUS_OWNER_FILE};
use argus_core::system::SystemStats;
use sha2::{Digest, Sha256};

use super::{
    SnapshotError, SnapshotOwnerRecord, copy_history_snapshot, list_snapshots,
    recover_interrupted_snapshots, remove_snapshot, resolve_source_history_dir,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "argus-nexus-hist-import-{}-{n}-{label}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sha256_file(path: &std::path::Path) -> String {
    let bytes = fs::read(path).unwrap();
    let digest = Sha256::digest(&bytes);
    let mut hex = String::with_capacity(64);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    hex
}

fn synthetic_snapshot(seq: u64, ts_ms: i64) -> Snapshot {
    Snapshot {
        seq,
        timestamp: ts_ms,
        system: SystemStats {
            cpu: 25.0,
            mem_used: 8 << 30,
            mem_total: 16 << 30,
            ..Default::default()
        },
        hardware: Hardware::default(),
        processes: Vec::new(),
        sessions: Vec::new(),
        leaks: Vec::new(),
        process_network: false,
    }
}

fn write_valid_v3_history(dir: &std::path::Path) {
    fs::create_dir_all(dir).unwrap();
    fs::File::create(dir.join(".argus-history")).unwrap();
    let mut recorder = HistoryRecorder::new(dir.to_path_buf());
    let base_ms: i64 = 1_767_225_600_000;
    for (seq, offset) in [0i64, 1_000, 5_000, 6_000].into_iter().enumerate() {
        recorder.record(&synthetic_snapshot(seq as u64, base_ms + offset));
    }
    recorder.stop(false);
    drop(recorder);
}

#[test]
fn copy_v3_snapshot_verifies_range_writes_owner_and_preserves_source() {
    let dir = TempDir::new("v3-ok");
    let source = dir.path().join("argus-history");
    let imports_root = dir.path().join("nexus-imports");
    write_valid_v3_history(&source);

    let hist_file = source.join("2026-01-01.hist");
    let source_hash_before = sha256_file(&hist_file);

    let manifest = copy_history_snapshot(
        &source,
        &imports_root,
        "dev.worlt.argusnexus",
        "dev.worlt.argusnexus.test.hist-import",
    )
    .expect("snapshot copy ok");

    assert_eq!(manifest.day_count, 1);
    assert!(manifest.range_end_ms >= manifest.range_start_ms);
    assert!(!manifest.files.is_empty());

    // Source file is completely untouched.
    assert_eq!(sha256_file(&hist_file), source_hash_before);

    // Published snapshot has imported-snapshot owner and is readable by history::range.
    let published_history = imports_root.join(&manifest.tx_id).join("history");
    let owner: SnapshotOwnerRecord =
        serde_json::from_slice(&fs::read(published_history.join(NEXUS_OWNER_FILE)).unwrap())
            .unwrap();
    assert_eq!(owner.purpose, SnapshotOwnerRecord::PURPOSE);
    assert_eq!(owner.product_id, "dev.worlt.argusnexus");
    assert_eq!(
        history::range(&published_history),
        Some((manifest.range_start_ms, manifest.range_end_ms))
    );

    // Registered in snapshots.json and removable without touching source.
    let listed = list_snapshots(&imports_root).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].tx_id, manifest.tx_id);

    assert!(remove_snapshot(&imports_root, &manifest.tx_id).unwrap());
    assert!(list_snapshots(&imports_root).unwrap().is_empty());
    assert!(hist_file.exists());
}

#[test]
fn resolves_nested_argus_history_subdir() {
    let dir = TempDir::new("nested");
    let parent = dir.path().join("parent");
    let nested = parent.join("Argus History");
    fs::create_dir_all(&nested).unwrap();
    fs::File::create(nested.join(".argus-history")).unwrap();

    let resolved = resolve_source_history_dir(&parent).unwrap();
    assert_eq!(resolved, nested);
}

#[test]
fn rejects_v1_v2_format_migration_sentinels_watch_files_and_overlap() {
    let dir = TempDir::new("rejects");
    let imports_root = dir.path().join("imports");

    // 1. v2 unsupported format
    let v2_dir = dir.path().join("v2");
    fs::create_dir_all(&v2_dir).unwrap();
    fs::File::create(v2_dir.join(".argus-history")).unwrap();
    fs::write(v2_dir.join("2025-01-01.hist"), b"ARGH\x02payload").unwrap();
    let err = copy_history_snapshot(
        &v2_dir,
        &imports_root,
        "dev.worlt.argusnexus",
        "dev.worlt.argusnexus.test.v2",
    )
    .unwrap_err();
    assert!(matches!(err, SnapshotError::UnsupportedFormat { .. }));

    // 2. active migration sentinel
    let mig_dir = dir.path().join("mig");
    fs::create_dir_all(&mig_dir).unwrap();
    fs::File::create(mig_dir.join(".argus-history")).unwrap();
    fs::File::create(mig_dir.join(".argus-history-copy")).unwrap();
    let err = copy_history_snapshot(
        &mig_dir,
        &imports_root,
        "dev.worlt.argusnexus",
        "dev.worlt.argusnexus.test.mig",
    )
    .unwrap_err();
    assert!(matches!(err, SnapshotError::MigrationInProgress));

    // 3. unsupported watch files
    let watch_dir = dir.path().join("watch-src");
    fs::create_dir_all(watch_dir.join("watch")).unwrap();
    fs::File::create(watch_dir.join(".argus-history")).unwrap();
    let err = copy_history_snapshot(
        &watch_dir,
        &imports_root,
        "dev.worlt.argusnexus",
        "dev.worlt.argusnexus.test.watch",
    )
    .unwrap_err();
    assert!(matches!(err, SnapshotError::UnsupportedWatchFiles));

    // 4. parent/child overlap
    let overlap_parent = dir.path().join("overlap");
    fs::create_dir_all(&overlap_parent).unwrap();
    fs::File::create(overlap_parent.join(".argus-history")).unwrap();
    let overlap_child = overlap_parent.join("imports");
    let err = copy_history_snapshot(
        &overlap_parent,
        &overlap_child,
        "dev.worlt.argusnexus",
        "dev.worlt.argusnexus.test.overlap",
    )
    .unwrap_err();
    assert!(matches!(err, SnapshotError::UnsafePath));
}

#[test]
fn crash_recovery_removes_only_staging_dirs() {
    let dir = TempDir::new("recover");
    let imports_root = dir.path().join("imports");
    let staging = imports_root.join("staging-hist-100-1");
    let published = imports_root.join("hist-100-2");
    fs::create_dir_all(&staging).unwrap();
    fs::create_dir_all(&published).unwrap();

    let report = recover_interrupted_snapshots(&imports_root).unwrap();
    assert_eq!(
        report.removed_staging,
        vec!["staging-hist-100-1".to_string()]
    );
    assert!(!staging.exists());
    assert!(published.exists());
}
