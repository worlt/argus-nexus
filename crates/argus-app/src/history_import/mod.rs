//! Read-only history snapshot import from Argus into an isolated Nexus
//! snapshot directory (`%LOCALAPPDATA%\<id>\imports\<tx_id>\history`),
//! preserving original source files untouched and never entering active
//! history write, retention, or live-watch recovery paths.

mod snapshot;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::fmt;

pub use snapshot::{
    HistorySnapshotManifest, SnapshotFileDigest, SnapshotRecoveryReport, copy_history_snapshot,
    list_snapshots, recover_interrupted_snapshots, remove_snapshot, resolve_source_history_dir,
};

/// Errors returned by history snapshot import and management.
#[derive(Debug)]
pub enum SnapshotError {
    /// Source directory or `.argus-history` marker was not found.
    SourceNotFound,
    /// Source directory has no readable v3/v4 day files.
    EmptySource,
    /// Source contains an active migration sentinel (`.argus-history-copy`,
    /// `.argus-history-publish`, or `.merge-tmp`).
    MigrationInProgress,
    /// Source file is locked by an active writer or changed during copy.
    SourceActive,
    /// Source contains unsupported format (e.g., v1/v2 or invalid magic).
    UnsupportedFormat { file: String },
    /// Source contains watch/observation files not yet supported for read-only
    /// snapshot viewing.
    UnsupportedWatchFiles,
    /// Copied snapshot failed post-copy integrity or range verification.
    VerificationFailed,
    /// Path failed safety validation (symlink, reparse point, hard link,
    /// equal/parent-child overlap, or invalid transaction ID).
    UnsafePath,
    /// Underlying I/O error (e.g., permission denied or out of disk space).
    Io(std::io::Error),
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SnapshotError::SourceNotFound => write!(f, "history source directory not found"),
            SnapshotError::EmptySource => write!(f, "history source contains no readable days"),
            SnapshotError::MigrationInProgress => {
                write!(f, "history source has an active migration in progress")
            }
            SnapshotError::SourceActive => {
                write!(f, "history source is active or changed during copy")
            }
            SnapshotError::UnsupportedFormat { file } => {
                write!(f, "unsupported history format in {file}")
            }
            SnapshotError::UnsupportedWatchFiles => {
                write!(f, "history source contains unsupported watch files")
            }
            SnapshotError::VerificationFailed => {
                write!(f, "copied history snapshot failed verification")
            }
            SnapshotError::UnsafePath => write!(f, "history path failed safety validation"),
            SnapshotError::Io(err) => write!(f, "history snapshot I/O error: {}", err.kind()),
        }
    }
}

impl std::error::Error for SnapshotError {}

impl From<std::io::Error> for SnapshotError {
    fn from(err: std::io::Error) -> Self {
        SnapshotError::Io(err)
    }
}

/// Persisted Nexus owner metadata for an imported read-only snapshot.
/// Uses `purpose = "imported-snapshot"` so active-history writers and
/// retention maintenance will always refuse to touch it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotOwnerRecord {
    pub product_id: String,
    pub instance_id: String,
    pub purpose: String,
    pub layout_version: u32,
}

impl SnapshotOwnerRecord {
    pub const PURPOSE: &'static str = "imported-snapshot";
    pub const LAYOUT_VERSION: u32 = 1;

    pub fn new(product_id: impl Into<String>, instance_id: impl Into<String>) -> Self {
        Self {
            product_id: product_id.into(),
            instance_id: instance_id.into(),
            purpose: Self::PURPOSE.to_string(),
            layout_version: Self::LAYOUT_VERSION,
        }
    }
}
