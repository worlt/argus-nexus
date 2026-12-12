//! Read-only allowlisted import of Argus settings and UI preferences into
//! Argus Nexus, with independent per-file transactions, backups, concurrency
//! checks, crash recovery, and conditional undo.

mod allowlist;
mod transaction;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fmt;

pub use allowlist::{
    MAX_IMPORT_FILE_BYTES, SETTINGS_ALLOWLIST, is_allowed_preference_key, preview_preferences,
    preview_settings,
};
pub use transaction::{
    commit_preferences, commit_settings, commit_settings_with_store,
    recover_interrupted_transactions, undo_preferences, undo_settings, undo_settings_with_store,
};

/// Which configuration file an import unit operates on.
/// Settings and preferences are independent units so partial failures are
/// reported per file rather than masked as a single atomic operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImportUnit {
    Settings,
    Preferences,
}

impl ImportUnit {
    pub fn file_name(self) -> &'static str {
        match self {
            ImportUnit::Settings => "settings.json",
            ImportUnit::Preferences => "preferences.json",
        }
    }

    pub fn backup_file_name(self) -> &'static str {
        match self {
            ImportUnit::Settings => "backup.settings.json",
            ImportUnit::Preferences => "backup.preferences.json",
        }
    }

    pub fn unit_tag(self) -> &'static str {
        match self {
            ImportUnit::Settings => "settings",
            ImportUnit::Preferences => "preferences",
        }
    }
}

/// Why a key from the source file was excluded from import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExclusionReason {
    /// Path, update, version, onboarding, or migration-counter metadata.
    PathUpdateVersion,
    /// Side-effecting features (history recording, rules, hotkeys, monitors,
    /// kernel sensors, AI access).
    SideEffect,
    /// Machine-specific graphics selection.
    MachineSpecific,
    /// Window geometry is not imported; Nexus restores default placement.
    WindowPlacement,
    /// Unrecognized key; preserved in source but never activated in Nexus.
    Unknown,
    /// Allowed key whose value failed type or range validation.
    InvalidValue,
}

/// An excluded key reported in the preview without leaking sensitive payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcludedItem {
    pub key: String,
    pub reason: ExclusionReason,
}

/// How an allowed source key relates to the current Nexus target file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DiffKind {
    /// Target has not explicitly saved this key; imported by default.
    FillMissing,
    /// Target has explicitly saved a different value; requires explicit opt-in
    /// to overwrite.
    Conflict,
    /// Target already holds the same value; no-op.
    Unchanged,
}

/// A single allowed key's diff entry between source and target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldDiff {
    pub key: String,
    pub kind: DiffKind,
    pub source_value: Value,
    pub target_value: Option<Value>,
}

/// Read-only preview for a single import unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitPreview {
    pub unit: ImportUnit,
    /// SHA-256 hex digest of the source file bytes at preview time.
    pub source_hash: String,
    /// SHA-256 hex digest of the target file bytes at preview time (`None` when
    /// the target file did not exist).
    pub target_hash: Option<String>,
    /// Allowed keys parsed and validated from source.
    pub diffs: Vec<FieldDiff>,
    /// Excluded or invalid keys found in source.
    pub excluded: Vec<ExcludedItem>,
    /// Number of 0.5+ compatibility migration steps applied in memory to the
    /// imported copy (source is never modified).
    pub migrations_applied: usize,
}

impl UnitPreview {
    /// Keys that will be written under `selection`.
    pub fn selected_changes(&self, selection: &ImportSelection) -> Vec<&FieldDiff> {
        self.diffs
            .iter()
            .filter(|diff| match diff.kind {
                DiffKind::FillMissing => selection.include_missing,
                DiffKind::Conflict => selection.overwrite_keys.contains(&diff.key),
                DiffKind::Unchanged => false,
            })
            .collect()
    }
}

/// User selection for committing a previewed unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSelection {
    /// Fill allowed keys that the Nexus target has not explicitly saved.
    pub include_missing: bool,
    /// Explicit set of conflicting keys the user chose to overwrite.
    pub overwrite_keys: BTreeSet<String>,
}

impl Default for ImportSelection {
    fn default() -> Self {
        Self {
            include_missing: true,
            overwrite_keys: BTreeSet::new(),
        }
    }
}

/// Lifecycle state of a single-unit import transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransactionState {
    Prepared,
    Committed,
    Undone,
    Aborted,
}

/// Persisted metadata for one unit transaction under `<imports_root>/<tx_id>/`.
/// Contains no arbitrary file paths or deletion instructions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportTransactionRecord {
    pub tx_id: String,
    pub unit: ImportUnit,
    pub state: TransactionState,
    pub source_hash: String,
    pub target_existed: bool,
    pub target_hash_before: Option<String>,
    pub target_hash_after: Option<String>,
    pub applied_keys: Vec<String>,
}

/// Outcome of committing a single import unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitResult {
    pub unit: ImportUnit,
    pub tx_id: Option<String>,
    pub applied_keys: Vec<String>,
    /// True when no keys needed to be written (e.g. repeated identical import).
    pub no_op: bool,
}

/// Outcome of undoing a committed unit transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoResult {
    pub unit: ImportUnit,
    pub tx_id: String,
    pub restored_existed: bool,
}

/// Summary of crash recovery over `<imports_root>`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecoveryReport {
    pub finalized_committed: Vec<String>,
    pub aborted_prepared: Vec<String>,
    pub skipped: Vec<String>,
}

/// Errors returned by settings/preferences import and undo operations.
#[derive(Debug)]
pub enum ImportError {
    /// Source file was not found.
    SourceNotFound,
    /// Source file exceeded `MAX_IMPORT_FILE_BYTES`.
    SourceTooLarge { len: u64, limit: u64 },
    /// Source file is not valid JSON or does not have an object root.
    InvalidSourceFormat,
    /// Target file is malformed JSON and cannot be safely merged.
    InvalidTargetFormat,
    /// Source or target changed on disk between preview and commit.
    ConcurrentModification { which: &'static str },
    /// Target was modified after commit; undo refuses to overwrite user changes.
    UndoTargetModified,
    /// Transaction record is missing, malformed, or not in a state that can be
    /// undone.
    InvalidTransactionState,
    /// Transaction ID or path failed safety validation (e.g. traversal or link).
    UnsafePath,
    /// Underlying I/O error.
    Io(std::io::Error),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::SourceNotFound => write!(f, "import source file not found"),
            ImportError::SourceTooLarge { len, limit } => {
                write!(f, "import source exceeds size limit ({len} > {limit})")
            }
            ImportError::InvalidSourceFormat => write!(f, "import source is not valid JSON"),
            ImportError::InvalidTargetFormat => write!(f, "import target is not valid JSON"),
            ImportError::ConcurrentModification { which } => {
                write!(f, "import {which} changed since preview")
            }
            ImportError::UndoTargetModified => {
                write!(f, "target changed after import; refusing to overwrite")
            }
            ImportError::InvalidTransactionState => {
                write!(
                    f,
                    "import transaction cannot be undone in its current state"
                )
            }
            ImportError::UnsafePath => write!(f, "import path failed safety validation"),
            ImportError::Io(err) => write!(f, "import I/O error: {}", err.kind()),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<std::io::Error> for ImportError {
    fn from(err: std::io::Error) -> Self {
        ImportError::Io(err)
    }
}
