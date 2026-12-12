use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

use crate::preferences;
use crate::settings::{Settings, SettingsStore};

use super::allowlist::{read_bounded_readonly, read_optional_target, sha256_hex};
use super::{
    CommitResult, ImportError, ImportSelection, ImportTransactionRecord, ImportUnit,
    RecoveryReport, TransactionState, UndoResult, UnitPreview,
};

const RECORD_FILE_NAME: &str = "transaction.json";

static TX_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_tx_id(unit: ImportUnit) -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = TX_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{}-{millis}-{seq}", unit.unit_tag())
}

fn valid_tx_id(tx_id: &str) -> bool {
    !tx_id.is_empty()
        && tx_id.len() <= 96
        && tx_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn is_symlink_or_reparse(path: &Path) -> io::Result<bool> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if meta.file_type().is_symlink() {
        return Ok(true);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

fn safe_tx_dir(imports_root: &Path, tx_id: &str) -> Result<PathBuf, ImportError> {
    if !valid_tx_id(tx_id) || is_symlink_or_reparse(imports_root)? {
        return Err(ImportError::UnsafePath);
    }
    let dir = imports_root.join(tx_id);
    if is_symlink_or_reparse(&dir)? {
        return Err(ImportError::UnsafePath);
    }
    Ok(dir)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.partial");
    let result = fs::File::create(&tmp)
        .and_then(|mut f| {
            f.write_all(bytes)?;
            f.sync_all()
        })
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn write_record(tx_dir: &Path, record: &ImportTransactionRecord) -> Result<(), ImportError> {
    let bytes = serde_json::to_vec_pretty(record).map_err(io::Error::other)?;
    write_atomic(&tx_dir.join(RECORD_FILE_NAME), &bytes)?;
    Ok(())
}

fn read_record(tx_dir: &Path) -> Result<ImportTransactionRecord, ImportError> {
    let bytes = match fs::read(tx_dir.join(RECORD_FILE_NAME)) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(ImportError::InvalidTransactionState);
        }
        Err(e) => return Err(ImportError::Io(e)),
    };
    serde_json::from_slice(&bytes).map_err(|_| ImportError::InvalidTransactionState)
}

/// Commits a previewed `settings.json` import unit without a live
/// `SettingsStore` (useful for offline/unit tests or standalone flows).
pub fn commit_settings(
    source_path: &Path,
    target_path: &Path,
    imports_root: &Path,
    preview: &UnitPreview,
    selection: &ImportSelection,
) -> Result<CommitResult, ImportError> {
    commit_settings_inner(source_path, target_path, imports_root, preview, selection)
        .map(|(r, _)| r)
}

/// Commits a previewed `settings.json` import unit while holding
/// `SettingsStore`'s write lock so concurrent saves cannot race and in-memory
/// settings are updated atomically after disk commit.
pub fn commit_settings_with_store(
    source_path: &Path,
    store: &SettingsStore,
    imports_root: &Path,
    preview: &UnitPreview,
    selection: &ImportSelection,
) -> Result<CommitResult, ImportError> {
    store.with_write_lock(|target_path| {
        commit_settings_inner(source_path, target_path, imports_root, preview, selection)
    })
}

fn commit_settings_inner(
    source_path: &Path,
    target_path: &Path,
    imports_root: &Path,
    preview: &UnitPreview,
    selection: &ImportSelection,
) -> Result<(CommitResult, Option<Settings>), ImportError> {
    if preview.unit != ImportUnit::Settings {
        return Err(ImportError::InvalidTransactionState);
    }

    let selected = preview.selected_changes(selection);
    if selected.is_empty() {
        return Ok((
            CommitResult {
                unit: ImportUnit::Settings,
                tx_id: None,
                applied_keys: Vec::new(),
                no_op: true,
            },
            None,
        ));
    }

    // Re-verify source and target hashes before writing.
    let (_, current_source_hash) = read_bounded_readonly(source_path)?;
    if current_source_hash != preview.source_hash {
        return Err(ImportError::ConcurrentModification { which: "source" });
    }
    let current_target = read_optional_target(target_path)?;
    let current_target_hash = current_target.as_ref().map(|(_, h, _)| h.clone());
    if current_target_hash != preview.target_hash {
        return Err(ImportError::ConcurrentModification { which: "target" });
    }

    let (target_bytes_before, mut target_map) = match current_target {
        Some((bytes, _, map)) => (Some(bytes), map),
        None => (None, Map::new()),
    };

    let mut applied_keys = Vec::with_capacity(selected.len());
    for diff in selected {
        target_map.insert(diff.key.clone(), diff.source_value.clone());
        applied_keys.push(diff.key.clone());
    }

    // Validate the resulting JSON still deserializes cleanly into Settings.
    let new_bytes =
        serde_json::to_vec_pretty(&Value::Object(target_map)).map_err(io::Error::other)?;
    let parsed_settings: Settings =
        serde_json::from_slice(&new_bytes).map_err(|_| ImportError::InvalidTargetFormat)?;
    let target_hash_after = sha256_hex(&new_bytes);

    let tx_id = next_tx_id(ImportUnit::Settings);
    let tx_dir = safe_tx_dir(imports_root, &tx_id)?;
    fs::create_dir_all(&tx_dir)?;

    if let Some(ref backup_bytes) = target_bytes_before {
        write_atomic(
            &tx_dir.join(ImportUnit::Settings.backup_file_name()),
            backup_bytes,
        )?;
    }

    let mut record = ImportTransactionRecord {
        tx_id: tx_id.clone(),
        unit: ImportUnit::Settings,
        state: TransactionState::Prepared,
        source_hash: preview.source_hash.clone(),
        target_existed: target_bytes_before.is_some(),
        target_hash_before: current_target_hash,
        target_hash_after: Some(target_hash_after),
        applied_keys: applied_keys.clone(),
    };
    write_record(&tx_dir, &record)?;

    write_atomic(target_path, &new_bytes)?;

    record.state = TransactionState::Committed;
    write_record(&tx_dir, &record)?;

    log::info!(
        "settings_import: committed unit=settings tx={} applied={}",
        tx_id,
        applied_keys.len()
    );

    Ok((
        CommitResult {
            unit: ImportUnit::Settings,
            tx_id: Some(tx_id),
            applied_keys,
            no_op: false,
        },
        Some(parsed_settings),
    ))
}

/// Commits a previewed `preferences.json` import unit under the preference
/// store write lock.
pub fn commit_preferences(
    source_path: &Path,
    target_path: &Path,
    imports_root: &Path,
    preview: &UnitPreview,
    selection: &ImportSelection,
) -> Result<CommitResult, ImportError> {
    if preview.unit != ImportUnit::Preferences {
        return Err(ImportError::InvalidTransactionState);
    }

    let selected = preview.selected_changes(selection);
    if selected.is_empty() {
        return Ok(CommitResult {
            unit: ImportUnit::Preferences,
            tx_id: None,
            applied_keys: Vec::new(),
            no_op: true,
        });
    }

    preferences::with_write_lock(|| {
        let (_, current_source_hash) = read_bounded_readonly(source_path)?;
        if current_source_hash != preview.source_hash {
            return Err(ImportError::ConcurrentModification { which: "source" });
        }
        let current_target = read_optional_target(target_path)?;
        let current_target_hash = current_target.as_ref().map(|(_, h, _)| h.clone());
        if current_target_hash != preview.target_hash {
            return Err(ImportError::ConcurrentModification { which: "target" });
        }

        let (target_bytes_before, mut target_root) = match current_target {
            Some((bytes, _, map)) => (Some(bytes), map),
            None => (None, Map::new()),
        };

        let mut values_map = match target_root.remove("values") {
            Some(Value::Object(m)) => m,
            Some(_) => return Err(ImportError::InvalidTargetFormat),
            None => Map::new(),
        };

        let mut applied_keys = Vec::with_capacity(selected.len());
        for diff in selected {
            values_map.insert(diff.key.clone(), diff.source_value.clone());
            applied_keys.push(diff.key.clone());
        }
        target_root.insert("values".into(), Value::Object(values_map));

        let new_bytes =
            serde_json::to_vec_pretty(&Value::Object(target_root)).map_err(io::Error::other)?;
        let target_hash_after = sha256_hex(&new_bytes);

        let tx_id = next_tx_id(ImportUnit::Preferences);
        let tx_dir = safe_tx_dir(imports_root, &tx_id)?;
        fs::create_dir_all(&tx_dir)?;

        if let Some(ref backup_bytes) = target_bytes_before {
            write_atomic(
                &tx_dir.join(ImportUnit::Preferences.backup_file_name()),
                backup_bytes,
            )?;
        }

        let mut record = ImportTransactionRecord {
            tx_id: tx_id.clone(),
            unit: ImportUnit::Preferences,
            state: TransactionState::Prepared,
            source_hash: preview.source_hash.clone(),
            target_existed: target_bytes_before.is_some(),
            target_hash_before: current_target_hash,
            target_hash_after: Some(target_hash_after),
            applied_keys: applied_keys.clone(),
        };
        write_record(&tx_dir, &record)?;

        write_atomic(target_path, &new_bytes)?;

        record.state = TransactionState::Committed;
        write_record(&tx_dir, &record)?;

        log::info!(
            "settings_import: committed unit=preferences tx={} applied={}",
            tx_id,
            applied_keys.len()
        );

        Ok(CommitResult {
            unit: ImportUnit::Preferences,
            tx_id: Some(tx_id),
            applied_keys,
            no_op: false,
        })
    })
}

/// Undoes a committed `settings.json` transaction if and only if the target
/// file has not been modified since commit.
pub fn undo_settings(
    target_path: &Path,
    imports_root: &Path,
    tx_id: &str,
) -> Result<UndoResult, ImportError> {
    undo_settings_inner(target_path, imports_root, tx_id).map(|(r, _)| r)
}

/// Undoes a committed `settings.json` transaction while holding
/// `SettingsStore`'s write lock and refreshes in-memory settings.
pub fn undo_settings_with_store(
    store: &SettingsStore,
    imports_root: &Path,
    tx_id: &str,
) -> Result<UndoResult, ImportError> {
    store.with_write_lock(|target_path| undo_settings_inner(target_path, imports_root, tx_id))
}

fn undo_settings_inner(
    target_path: &Path,
    imports_root: &Path,
    tx_id: &str,
) -> Result<(UndoResult, Option<Settings>), ImportError> {
    let tx_dir = safe_tx_dir(imports_root, tx_id)?;
    let mut record = read_record(&tx_dir)?;
    if record.unit != ImportUnit::Settings || record.state != TransactionState::Committed {
        return Err(ImportError::InvalidTransactionState);
    }

    let expected_after = record
        .target_hash_after
        .as_deref()
        .ok_or(ImportError::InvalidTransactionState)?;
    let current_bytes = match fs::read(target_path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Err(ImportError::UndoTargetModified);
        }
        Err(e) => return Err(ImportError::Io(e)),
    };
    if sha256_hex(&current_bytes) != expected_after {
        return Err(ImportError::UndoTargetModified);
    }

    let restored_settings = if record.target_existed {
        let backup_bytes = fs::read(tx_dir.join(ImportUnit::Settings.backup_file_name()))?;
        let parsed: Settings =
            serde_json::from_slice(&backup_bytes).map_err(|_| ImportError::InvalidTargetFormat)?;
        write_atomic(target_path, &backup_bytes)?;
        parsed
    } else {
        match fs::remove_file(target_path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(ImportError::Io(e)),
        }
        Settings::default()
    };

    record.state = TransactionState::Undone;
    write_record(&tx_dir, &record)?;

    log::info!("settings_import: undone unit=settings tx={}", tx_id);

    Ok((
        UndoResult {
            unit: ImportUnit::Settings,
            tx_id: tx_id.to_string(),
            restored_existed: record.target_existed,
        },
        Some(restored_settings),
    ))
}

/// Undoes a committed `preferences.json` transaction if and only if the target
/// file has not been modified since commit.
pub fn undo_preferences(
    target_path: &Path,
    imports_root: &Path,
    tx_id: &str,
) -> Result<UndoResult, ImportError> {
    preferences::with_write_lock(|| {
        let tx_dir = safe_tx_dir(imports_root, tx_id)?;
        let mut record = read_record(&tx_dir)?;
        if record.unit != ImportUnit::Preferences || record.state != TransactionState::Committed {
            return Err(ImportError::InvalidTransactionState);
        }

        let expected_after = record
            .target_hash_after
            .as_deref()
            .ok_or(ImportError::InvalidTransactionState)?;
        let current_bytes = match fs::read(target_path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Err(ImportError::UndoTargetModified);
            }
            Err(e) => return Err(ImportError::Io(e)),
        };
        if sha256_hex(&current_bytes) != expected_after {
            return Err(ImportError::UndoTargetModified);
        }

        if record.target_existed {
            let backup_bytes = fs::read(tx_dir.join(ImportUnit::Preferences.backup_file_name()))?;
            write_atomic(target_path, &backup_bytes)?;
        } else {
            match fs::remove_file(target_path) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(ImportError::Io(e)),
            }
        }

        record.state = TransactionState::Undone;
        write_record(&tx_dir, &record)?;

        log::info!("settings_import: undone unit=preferences tx={}", tx_id);

        Ok(UndoResult {
            unit: ImportUnit::Preferences,
            tx_id: tx_id.to_string(),
            restored_existed: record.target_existed,
        })
    })
}

/// Recovers any interrupted (`Prepared`) transactions strictly inside
/// `imports_root`. Never touches source files or paths outside `imports_root`.
pub fn recover_interrupted_transactions(
    imports_root: &Path,
    settings_target: &Path,
    preferences_target: &Path,
) -> Result<RecoveryReport, ImportError> {
    let mut report = RecoveryReport::default();
    if is_symlink_or_reparse(imports_root)? {
        return Err(ImportError::UnsafePath);
    }
    let entries = match fs::read_dir(imports_root) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(report),
        Err(e) => return Err(ImportError::Io(e)),
    };

    for entry in entries {
        let entry = entry?;
        let tx_dir = entry.path();
        if is_symlink_or_reparse(&tx_dir)? || !tx_dir.is_dir() {
            continue;
        }
        let Some(name) = tx_dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !valid_tx_id(name) {
            report.skipped.push(name.to_string());
            continue;
        }
        let Ok(mut record) = read_record(&tx_dir) else {
            report.skipped.push(name.to_string());
            continue;
        };
        if record.state != TransactionState::Prepared {
            continue;
        }

        let target_path = match record.unit {
            ImportUnit::Settings => settings_target,
            ImportUnit::Preferences => preferences_target,
        };
        let current_hash = match fs::read(target_path) {
            Ok(bytes) => Some(sha256_hex(&bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(_) => {
                report.skipped.push(record.tx_id);
                continue;
            }
        };

        if record.target_hash_after.is_some() && current_hash == record.target_hash_after {
            record.state = TransactionState::Committed;
            write_record(&tx_dir, &record)?;
            report.finalized_committed.push(record.tx_id);
        } else {
            record.state = TransactionState::Aborted;
            write_record(&tx_dir, &record)?;
            report.aborted_prepared.push(record.tx_id);
        }
    }

    Ok(report)
}
