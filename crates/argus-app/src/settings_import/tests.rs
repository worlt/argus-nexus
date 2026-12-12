use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};

use crate::settings::{SettingsStore, Theme};

use super::allowlist::sha256_hex;
use super::{
    DiffKind, ExclusionReason, ImportError, ImportSelection, ImportTransactionRecord, ImportUnit,
    TransactionState, commit_preferences, commit_settings, commit_settings_with_store,
    preview_preferences, preview_settings, recover_interrupted_transactions, undo_preferences,
    undo_settings, undo_settings_with_store,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "argus-nexus-import-test-{}-{n}-{label}",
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

#[test]
fn settings_allowlist_and_exclusions_match_compatibility_policy() {
    let dir = TempDir::new("settings-allowlist");
    let source = dir.path().join("argus-settings.json");
    let target = dir.path().join("nexus-settings.json");

    let source_json = json!({
        "language": "zh-CN",
        "theme": "dark",
        "closeToTray": false,
        "trayIcon": "load",
        "trayCard": false,
        "trayMenu": "menu",
        "minimizedInterval": 2000,
        "trayInterval": 10000,
        "thresholds": { "cpu": { "high": 75, "critical": 92 } },
        "whatsNew": false,
        // Excluded: path/update/version
        "historyDir": "C:\\Users\\example\\Argus History",
        "updateCheck": true,
        "updateChannel": "beta",
        "seenVersion": "0.8.0",
        "onboarding": 2,
        // Excluded: side effects
        "history": true,
        "rules": [{ "name": "demo.exe" }],
        "hotkey": "Ctrl+Alt+X",
        "hotkeyEnabled": true,
        "kernelSensors": true,
        "aiAccess": true,
        "desktopMonitor": { "enabled": true },
        "taskbarMonitor": { "enabled": true },
        // Excluded: machine-specific
        "graphicsAdapter": { "name": "GPU0" },
        "hardwareAcceleration": false,
        // Excluded: unknown
        "futureUnknownKey": { "secret": "do-not-activate" }
    });
    let source_bytes = serde_json::to_vec_pretty(&source_json).unwrap();
    fs::write(&source, &source_bytes).unwrap();
    let source_hash_before = sha256_hex(&source_bytes);

    let preview = preview_settings(&source, &target).unwrap();
    assert_eq!(preview.unit, ImportUnit::Settings);
    assert_eq!(preview.diffs.len(), 10);
    assert!(
        preview
            .diffs
            .iter()
            .all(|d| d.kind == DiffKind::FillMissing)
    );

    let reason_of = |key: &str| {
        preview
            .excluded
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.reason)
    };
    assert_eq!(
        reason_of("historyDir"),
        Some(ExclusionReason::PathUpdateVersion)
    );
    assert_eq!(
        reason_of("updateCheck"),
        Some(ExclusionReason::PathUpdateVersion)
    );
    assert_eq!(
        reason_of("seenVersion"),
        Some(ExclusionReason::PathUpdateVersion)
    );
    assert_eq!(
        reason_of("onboarding"),
        Some(ExclusionReason::PathUpdateVersion)
    );
    assert_eq!(reason_of("history"), Some(ExclusionReason::SideEffect));
    assert_eq!(
        reason_of("hotkeyEnabled"),
        Some(ExclusionReason::SideEffect)
    );
    assert_eq!(
        reason_of("kernelSensors"),
        Some(ExclusionReason::SideEffect)
    );
    assert_eq!(reason_of("aiAccess"), Some(ExclusionReason::SideEffect));
    assert_eq!(
        reason_of("graphicsAdapter"),
        Some(ExclusionReason::MachineSpecific)
    );
    assert_eq!(
        reason_of("hardwareAcceleration"),
        Some(ExclusionReason::MachineSpecific)
    );
    assert_eq!(
        reason_of("futureUnknownKey"),
        Some(ExclusionReason::Unknown)
    );

    let imports_root = dir.path().join("imports");
    let commit = commit_settings(
        &source,
        &target,
        &imports_root,
        &preview,
        &ImportSelection::default(),
    )
    .unwrap();
    assert!(!commit.no_op);
    assert_eq!(commit.applied_keys.len(), 10);

    // Target contains ONLY the 10 allowlisted keys.
    let written: serde_json::Map<String, Value> =
        serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    assert_eq!(written.len(), 10);
    assert!(!written.contains_key("historyDir"));
    assert!(!written.contains_key("updateCheck"));
    assert!(!written.contains_key("hotkeyEnabled"));
    assert!(!written.contains_key("futureUnknownKey"));

    // Source file is completely untouched.
    assert_eq!(sha256_hex(&fs::read(&source).unwrap()), source_hash_before);
}

#[test]
fn invalid_allowed_values_are_rejected_without_corrupting_source() {
    let dir = TempDir::new("invalid-values");
    let source = dir.path().join("source.json");
    let target = dir.path().join("target.json");

    fs::write(
        &source,
        serde_json::to_vec(&json!({
            "theme": "neon-purple",
            "minimizedInterval": 1234,
            "closeToTray": "yes",
            "whatsNew": false
        }))
        .unwrap(),
    )
    .unwrap();

    let preview = preview_settings(&source, &target).unwrap();
    assert_eq!(preview.diffs.len(), 1);
    assert_eq!(preview.diffs[0].key, "whatsNew");
    assert_eq!(preview.excluded.len(), 3);
    assert!(
        preview
            .excluded
            .iter()
            .all(|e| e.reason == ExclusionReason::InvalidValue)
    );
}

#[test]
fn default_merge_fills_missing_only_and_requires_opt_in_for_conflicts() {
    let dir = TempDir::new("merge-policy");
    let source = dir.path().join("source.json");
    let target = dir.path().join("target.json");
    let imports_root = dir.path().join("imports");

    fs::write(
        &source,
        serde_json::to_vec(&json!({
            "theme": "light",
            "language": "en-US",
            "closeToTray": false
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        &target,
        serde_json::to_vec(&json!({
            "theme": "dark",
            "closeToTray": false
        }))
        .unwrap(),
    )
    .unwrap();

    let preview = preview_settings(&source, &target).unwrap();
    let kind_of = |k: &str| preview.diffs.iter().find(|d| d.key == k).unwrap().kind;
    assert_eq!(kind_of("language"), DiffKind::FillMissing);
    assert_eq!(kind_of("theme"), DiffKind::Conflict);
    assert_eq!(kind_of("closeToTray"), DiffKind::Unchanged);

    // Default selection only fills missing `language`, keeping target's `theme: "dark"`.
    let res = commit_settings(
        &source,
        &target,
        &imports_root,
        &preview,
        &ImportSelection::default(),
    )
    .unwrap();
    assert_eq!(res.applied_keys, vec!["language".to_string()]);
    let written: Value = serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    assert_eq!(written["theme"], "dark");
    assert_eq!(written["language"], "en-US");

    // Repeated import with default selection is a no-op.
    let preview2 = preview_settings(&source, &target).unwrap();
    let res2 = commit_settings(
        &source,
        &target,
        &imports_root,
        &preview2,
        &ImportSelection::default(),
    )
    .unwrap();
    assert!(res2.no_op);
    assert!(res2.tx_id.is_none());

    // Explicit opt-in overwrites `theme`.
    let mut overwrite = BTreeSet::new();
    overwrite.insert("theme".to_string());
    let res3 = commit_settings(
        &source,
        &target,
        &imports_root,
        &preview2,
        &ImportSelection {
            include_missing: true,
            overwrite_keys: overwrite,
        },
    )
    .unwrap();
    assert_eq!(res3.applied_keys, vec!["theme".to_string()]);
    let written3: Value = serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    assert_eq!(written3["theme"], "light");
}

#[test]
fn preferences_allowlist_excludes_window_and_applies_0_5_migration_in_memory() {
    let dir = TempDir::new("prefs-migration");
    let source = dir.path().join("argus-prefs.json");
    let target = dir.path().join("nexus-prefs.json");
    let imports_root = dir.path().join("imports");

    // Simulate a pre-0.5.1 source (no `migrations` counter) with stale `historyRange`.
    let source_bytes = serde_json::to_vec_pretty(&json!({
        "window": { "rect": [0, 0, 1000, 700], "maximized": false },
        "values": {
            "page": "processes",
            "navWidth": 220,
            "sort.processes": { "key": "cpu", "desc": true },
            "historyRange": "7d",
            "update.from": "0.7.0",
            "star.remind": false,
            "unknownPref": 42
        }
    }))
    .unwrap();
    fs::write(&source, &source_bytes).unwrap();
    let source_hash = sha256_hex(&source_bytes);

    // Target has its own window placement that must be preserved.
    fs::write(
        &target,
        serde_json::to_vec_pretty(&json!({
            "window": { "rect": [50, 50, 900, 650], "maximized": true },
            "values": {}
        }))
        .unwrap(),
    )
    .unwrap();

    let preview = preview_preferences(&source, &target).unwrap();
    assert_eq!(preview.migrations_applied, 1);
    let diff_keys: Vec<&str> = preview.diffs.iter().map(|d| d.key.as_str()).collect();
    assert!(diff_keys.contains(&"page"));
    assert!(diff_keys.contains(&"navWidth"));
    assert!(diff_keys.contains(&"sort.processes"));
    // Stale 0.5.0 `historyRange` was dropped by in-memory migration.
    assert!(!diff_keys.contains(&"historyRange"));
    assert!(
        preview
            .excluded
            .iter()
            .any(|e| e.key == "window" && e.reason == ExclusionReason::WindowPlacement)
    );
    assert!(
        preview
            .excluded
            .iter()
            .any(|e| e.key == "update.from" && e.reason == ExclusionReason::PathUpdateVersion)
    );
    assert!(
        preview
            .excluded
            .iter()
            .any(|e| e.key == "unknownPref" && e.reason == ExclusionReason::Unknown)
    );

    let commit = commit_preferences(
        &source,
        &target,
        &imports_root,
        &preview,
        &ImportSelection::default(),
    )
    .unwrap();
    let tx_id = commit.tx_id.unwrap();

    // Target keeps its own `window` and receives only allowed keys.
    let written: Value = serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    assert_eq!(written["window"]["maximized"], true);
    assert_eq!(written["values"]["page"], "processes");
    assert!(written["values"].get("historyRange").is_none());
    assert!(written["values"].get("update.from").is_none());
    assert!(written["values"].get("unknownPref").is_none());

    // Source was never modified.
    assert_eq!(sha256_hex(&fs::read(&source).unwrap()), source_hash);

    // Undo restores exact prior target.
    let undo = undo_preferences(&target, &imports_root, &tx_id).unwrap();
    assert!(undo.restored_existed);
    let restored: Value = serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    assert_eq!(restored["window"]["maximized"], true);
    assert!(restored["values"].as_object().unwrap().is_empty());
}

#[test]
fn concurrent_modification_rejects_commit_and_undo_rejects_subsequent_edits() {
    let dir = TempDir::new("concurrency-undo");
    let source = dir.path().join("source.json");
    let target = dir.path().join("target.json");
    let imports_root = dir.path().join("imports");

    fs::write(
        &source,
        serde_json::to_vec(&json!({ "theme": "dark" })).unwrap(),
    )
    .unwrap();
    fs::write(
        &target,
        serde_json::to_vec(&json!({ "whatsNew": false })).unwrap(),
    )
    .unwrap();

    let preview = preview_settings(&source, &target).unwrap();

    // Simulate concurrent edit to target before commit.
    fs::write(
        &target,
        serde_json::to_vec(&json!({ "whatsNew": true })).unwrap(),
    )
    .unwrap();
    let err = commit_settings(
        &source,
        &target,
        &imports_root,
        &preview,
        &ImportSelection::default(),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        ImportError::ConcurrentModification { which: "target" }
    ));

    // Re-preview and commit cleanly.
    let preview2 = preview_settings(&source, &target).unwrap();
    let commit = commit_settings(
        &source,
        &target,
        &imports_root,
        &preview2,
        &ImportSelection::default(),
    )
    .unwrap();
    let tx_id = commit.tx_id.unwrap();

    // User makes a subsequent edit after import.
    fs::write(
        &target,
        serde_json::to_vec(&json!({ "whatsNew": true, "theme": "light" })).unwrap(),
    )
    .unwrap();

    // Undo must refuse to overwrite user's subsequent change.
    let undo_err = undo_settings(&target, &imports_root, &tx_id).unwrap_err();
    assert!(matches!(undo_err, ImportError::UndoTargetModified));
    let after: Value = serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
    assert_eq!(after["theme"], "light");
    // Backup file is preserved.
    assert!(
        imports_root
            .join(&tx_id)
            .join(ImportUnit::Settings.backup_file_name())
            .exists()
    );
}

#[test]
fn store_coordinated_commit_and_undo_sync_in_memory_settings() {
    let dir = TempDir::new("store-sync");
    let source = dir.path().join("source.json");
    let target = dir.path().join("target.json");
    let imports_root = dir.path().join("imports");

    fs::write(
        &source,
        serde_json::to_vec(&json!({ "theme": "dark" })).unwrap(),
    )
    .unwrap();

    let store = SettingsStore::load(target.clone());
    assert_eq!(store.get().theme, Theme::System);

    let preview = preview_settings(&source, &target).unwrap();
    let commit = commit_settings_with_store(
        &source,
        &store,
        &imports_root,
        &preview,
        &ImportSelection::default(),
    )
    .unwrap();
    assert_eq!(store.get().theme, Theme::Dark);

    let tx_id = commit.tx_id.unwrap();
    let undo = undo_settings_with_store(&store, &imports_root, &tx_id).unwrap();
    assert!(!undo.restored_existed);
    assert!(!target.exists());
    assert_eq!(store.get().theme, Theme::System);
}

#[test]
fn recover_interrupted_transactions_handles_prepared_states_safely() {
    let dir = TempDir::new("recovery");
    let settings_target = dir.path().join("settings.json");
    let prefs_target = dir.path().join("preferences.json");
    let imports_root = dir.path().join("imports");

    // Case 1: Prepared transaction where target already has post-commit bytes.
    let committed_bytes = br#"{"theme":"dark"}"#;
    fs::write(&settings_target, committed_bytes).unwrap();
    let tx1 = imports_root.join("settings-interrupted-committed");
    fs::create_dir_all(&tx1).unwrap();
    let rec1 = ImportTransactionRecord {
        tx_id: "settings-interrupted-committed".into(),
        unit: ImportUnit::Settings,
        state: TransactionState::Prepared,
        source_hash: "src1".into(),
        target_existed: false,
        target_hash_before: None,
        target_hash_after: Some(sha256_hex(committed_bytes)),
        applied_keys: vec!["theme".into()],
    };
    fs::write(
        tx1.join("transaction.json"),
        serde_json::to_vec(&rec1).unwrap(),
    )
    .unwrap();

    // Case 2: Prepared transaction where target was never updated.
    let tx2 = imports_root.join("preferences-interrupted-aborted");
    fs::create_dir_all(&tx2).unwrap();
    let rec2 = ImportTransactionRecord {
        tx_id: "preferences-interrupted-aborted".into(),
        unit: ImportUnit::Preferences,
        state: TransactionState::Prepared,
        source_hash: "src2".into(),
        target_existed: false,
        target_hash_before: None,
        target_hash_after: Some("never-written-hash".into()),
        applied_keys: vec!["page".into()],
    };
    fs::write(
        tx2.join("transaction.json"),
        serde_json::to_vec(&rec2).unwrap(),
    )
    .unwrap();

    let report =
        recover_interrupted_transactions(&imports_root, &settings_target, &prefs_target).unwrap();
    assert_eq!(
        report.finalized_committed,
        vec!["settings-interrupted-committed".to_string()]
    );
    assert_eq!(
        report.aborted_prepared,
        vec!["preferences-interrupted-aborted".to_string()]
    );
}

#[test]
fn malformed_source_returns_error_and_creates_no_bad_file() {
    let dir = TempDir::new("malformed-source");
    let source = dir.path().join("broken.json");
    let target = dir.path().join("target.json");

    fs::write(&source, b"{not valid json").unwrap();
    let err = preview_settings(&source, &target).unwrap_err();
    assert!(matches!(err, ImportError::InvalidSourceFormat));
    assert!(!source.with_extension("json.bad").exists());
    assert_eq!(fs::read(&source).unwrap(), b"{not valid json");
}
