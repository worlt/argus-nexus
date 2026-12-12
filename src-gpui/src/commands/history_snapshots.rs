//! Host command handlers for importing, listing, removing, and strictly
//! read-only querying of Argus history snapshots stored under Nexus's isolated
//! `imports` directory.

use std::fs;
use std::path::{Path, PathBuf};

use argus_app::commands as app_commands;
use argus_app::history_import::{
    HistorySnapshotManifest, SnapshotError, SnapshotOwnerRecord, copy_history_snapshot,
    list_snapshots, recover_interrupted_snapshots, remove_snapshot,
};
use argus_core::history::{self, NEXUS_OWNER_FILE};
use argus_core::tr;

use crate::native_runtime::Host;

pub fn format_snapshot_error(err: &SnapshotError) -> String {
    match err {
        SnapshotError::SourceNotFound => tr!("history.snapshot.error.sourceNotFound"),
        SnapshotError::EmptySource => tr!("history.snapshot.error.emptySource"),
        SnapshotError::MigrationInProgress => tr!("history.snapshot.error.migrationInProgress"),
        SnapshotError::SourceActive => tr!("history.snapshot.error.sourceActive"),
        SnapshotError::UnsupportedFormat { .. } => tr!("history.snapshot.error.unsupportedFormat"),
        SnapshotError::UnsupportedWatchFiles => tr!("history.snapshot.error.unsupportedWatchFiles"),
        SnapshotError::VerificationFailed => tr!("history.snapshot.error.verificationFailed"),
        SnapshotError::UnsafePath => tr!("history.snapshot.error.unsafePath"),
        SnapshotError::Io(io_err) => tr!(
            "history.snapshot.error.io",
            error = argus_core::os_message::io_error(io_err)
        ),
    }
}

fn imports_root(host: &Host) -> Result<PathBuf, String> {
    let local = host
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?;
    Ok(local.join("imports"))
}

fn valid_tx_id(tx_id: &str) -> bool {
    !tx_id.is_empty()
        && tx_id.len() <= 96
        && tx_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Resolves and verifies a published snapshot's read-only `history/` directory.
/// Rejects invalid tx_ids, missing directories, or non-snapshot owners.
fn verified_snapshot_history_dir(host: &Host, tx_id: &str) -> Result<PathBuf, String> {
    if !valid_tx_id(tx_id) {
        return Err(format_snapshot_error(&SnapshotError::UnsafePath));
    }
    let root = imports_root(host)?;
    let dir = root.join(tx_id).join("history");
    let owner_path = dir.join(NEXUS_OWNER_FILE);
    let owner_bytes =
        fs::read(&owner_path).map_err(|_| format_snapshot_error(&SnapshotError::SourceNotFound))?;
    let owner: SnapshotOwnerRecord = serde_json::from_slice(&owner_bytes)
        .map_err(|_| format_snapshot_error(&SnapshotError::VerificationFailed))?;
    if owner.purpose != SnapshotOwnerRecord::PURPOSE {
        return Err(format_snapshot_error(&SnapshotError::UnsafePath));
    }
    Ok(dir)
}

/// Lists all published Nexus history snapshots after cleaning any interrupted staging dirs.
pub fn list_history_snapshots(host: &Host) -> Result<Vec<HistorySnapshotManifest>, String> {
    let root = imports_root(host)?;
    let _ = recover_interrupted_snapshots(&root);
    list_snapshots(&root).map_err(|e| format_snapshot_error(&e))
}

/// Copies and verifies a read-only history snapshot from `source_dir`.
pub fn import_history_snapshot(
    host: &Host,
    source_dir: &str,
) -> Result<HistorySnapshotManifest, String> {
    let trimmed = source_dir.trim();
    if trimmed.is_empty() {
        return Err(format_snapshot_error(&SnapshotError::SourceNotFound));
    }
    let root = imports_root(host)?;
    let _ = recover_interrupted_snapshots(&root);
    let product_id = argus_app::nexus_identity::formal_identifier();
    let instance_id = host.config().identifier.as_str();
    copy_history_snapshot(Path::new(trimmed), &root, product_id, instance_id)
        .map_err(|e| format_snapshot_error(&e))
}

/// Removes a Nexus-owned snapshot copy (never touches original source) and returns the updated list.
pub fn remove_history_snapshot(
    host: &Host,
    tx_id: &str,
) -> Result<Vec<HistorySnapshotManifest>, String> {
    let root = imports_root(host)?;
    remove_snapshot(&root, tx_id).map_err(|e| format_snapshot_error(&e))?;
    list_snapshots(&root).map_err(|e| format_snapshot_error(&e))
}

/// Read-only time range query for an imported snapshot.
pub fn snapshot_history_range(host: &Host, tx_id: &str) -> Result<Option<(i64, i64)>, String> {
    let dir = verified_snapshot_history_dir(host, tx_id)?;
    Ok(app_commands::history_range(&dir))
}

/// Read-only series points query for an imported snapshot.
pub fn snapshot_history_points(
    host: &Host,
    tx_id: &str,
    from: i64,
    to: i64,
    bucket: i64,
    origin: i64,
    keys: Vec<String>,
) -> Result<history::HistorySeries, String> {
    let dir = verified_snapshot_history_dir(host, tx_id)?;
    Ok(app_commands::history_points(
        &dir, from, to, bucket, origin, keys,
    ))
}

/// Read-only channel listing for an imported snapshot.
pub fn snapshot_history_channels(
    host: &Host,
    tx_id: &str,
    from: i64,
    to: i64,
) -> Result<Vec<history::HistoryChannel>, String> {
    let dir = verified_snapshot_history_dir(host, tx_id)?;
    Ok(app_commands::history_channels(&dir, from, to))
}

/// Read-only frame query for an imported snapshot.
pub fn snapshot_history_frame(
    host: &Host,
    tx_id: &str,
    ts: i64,
) -> Result<Option<history::HistoryFrame>, String> {
    let dir = verified_snapshot_history_dir(host, tx_id)?;
    Ok(app_commands::history_frame(&dir, ts))
}

/// Read-only process table query for an imported snapshot.
pub fn snapshot_history_table(
    host: &Host,
    tx_id: &str,
    from: i64,
    to: i64,
    trend: String,
    points: usize,
) -> Result<history::HistoryTable, String> {
    let dir = verified_snapshot_history_dir(host, tx_id)?;
    app_commands::history_table(&dir, from, to, trend, points)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use argus_core::collector::Snapshot;
    use argus_core::hardware::Hardware;
    use argus_core::history::HistoryRecorder;
    use argus_core::system::SystemStats;

    use super::{
        import_history_snapshot, list_history_snapshots, remove_history_snapshot,
        snapshot_history_channels, snapshot_history_frame, snapshot_history_range,
    };
    use crate::native_runtime::Host;

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "argus-nexus-snap-cmd-{}-{}-{}",
            name,
            std::process::id(),
            TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn import_list_readonly_query_and_remove_snapshot() {
        let root = temp_dir("lifecycle");
        let host_root = root.join("host");
        let source_dir = root.join("argus-history");
        fs::create_dir_all(&host_root).unwrap();
        fs::create_dir_all(&source_dir).unwrap();
        fs::File::create(source_dir.join(".argus-history")).unwrap();

        let base = 1_767_225_600_000i64;
        let mut recorder = HistoryRecorder::new(source_dir.clone());
        for (seq, offset) in [0i64, 1_000, 5_000, 6_000].into_iter().enumerate() {
            recorder.record(&Snapshot {
                seq: seq as u64,
                timestamp: base + offset,
                system: SystemStats {
                    cpu: 18.0,
                    mem_used: 4 << 30,
                    mem_total: 16 << 30,
                    ..Default::default()
                },
                hardware: Hardware::default(),
                processes: Vec::new(),
                sessions: Vec::new(),
                leaks: Vec::new(),
                process_network: false,
            });
        }
        recorder.stop(false);
        drop(recorder);

        let host = Host::for_test("dev.worlt.argusnexus.test.snap-cmd", &host_root);
        let manifest =
            import_history_snapshot(&host, source_dir.to_str().unwrap()).expect("import ok");
        assert_eq!(manifest.day_count, 1);

        let listed = list_history_snapshots(&host).expect("list ok");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].tx_id, manifest.tx_id);

        let range = snapshot_history_range(&host, &manifest.tx_id)
            .expect("range ok")
            .expect("some range");
        assert_eq!(range, (manifest.range_start_ms, manifest.range_end_ms));

        let channels = snapshot_history_channels(&host, &manifest.tx_id, range.0, range.1)
            .expect("channels ok");
        assert!(!channels.is_empty());

        let frame = snapshot_history_frame(&host, &manifest.tx_id, range.0).expect("frame ok");
        assert!(frame.is_some());

        // Remove Nexus copy; original source remains intact.
        let after = remove_history_snapshot(&host, &manifest.tx_id).expect("remove ok");
        assert!(after.is_empty());
        assert!(source_dir.join("2026-01-01.hist").exists());
        assert!(snapshot_history_range(&host, &manifest.tx_id).is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
