use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use argus_core::history::{self, NEXUS_OWNER_FILE};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{SnapshotError, SnapshotOwnerRecord};

const HISTORY_MARKER: &str = ".argus-history";
const COPY_SENTINEL: &str = ".argus-history-copy";
const PUBLISH_SENTINEL: &str = ".argus-history-publish";
const ARGUS_SUBDIR: &str = "Argus History";
const MANIFEST_FILE: &str = "snapshot.json";
const REGISTRY_FILE: &str = "snapshots.json";
const STAGING_PREFIX: &str = "staging-";
const ARGH_V3_HEADER: &[u8; 5] = b"ARGH\x03";
const ARGH_V4_HEADER: &[u8; 5] = b"ARGH\x04";

static SNAPSHOT_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotFileDigest {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySnapshotManifest {
    pub tx_id: String,
    pub created_at_ms: i64,
    pub day_count: usize,
    pub range_start_ms: i64,
    pub range_end_ms: i64,
    pub total_bytes: u64,
    pub files: Vec<SnapshotFileDigest>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SnapshotRecoveryReport {
    pub removed_staging: Vec<String>,
    pub skipped: Vec<String>,
}

fn next_tx_id() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = SNAPSHOT_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("hist-{millis}-{seq}")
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

fn reject_reparse_ancestors(path: &Path) -> Result<(), SnapshotError> {
    for ancestor in path.ancestors() {
        if ancestor.as_os_str().is_empty() {
            break;
        }
        if is_symlink_or_reparse(ancestor)? {
            return Err(SnapshotError::UnsafePath);
        }
    }
    Ok(())
}

fn paths_overlap(a: &Path, b: &Path) -> bool {
    a == b || a.starts_with(b) || b.starts_with(a)
}

fn open_readonly_stable(path: &Path) -> Result<File, SnapshotError> {
    if is_symlink_or_reparse(path)? {
        return Err(SnapshotError::UnsafePath);
    }
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        // Share read-only so an active writer causes a sharing violation.
        opts.share_mode(1);
        opts.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
    }
    let file = match opts.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(SnapshotError::SourceNotFound),
        #[cfg(windows)]
        Err(e) if matches!(e.raw_os_error(), Some(32) | Some(33)) => {
            return Err(SnapshotError::SourceActive);
        }
        Err(e) => return Err(SnapshotError::Io(e)),
    };
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(SnapshotError::UnsafePath);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(SnapshotError::UnsafePath);
        }
    }
    Ok(file)
}

fn is_valid_day_stem(stem: &str) -> bool {
    stem.len() == 10
        && stem.as_bytes()[4] == b'-'
        && stem.as_bytes()[7] == b'-'
        && stem
            .bytes()
            .enumerate()
            .all(|(i, b)| matches!(i, 4 | 7) || b.is_ascii_digit())
}

fn classify_whitelisted_file(name: &str) -> Option<(&str, &str)> {
    for ext in [".hist", ".proc", ".roll", ".idx"] {
        if let Some(stem) = name.strip_suffix(ext)
            && is_valid_day_stem(stem)
        {
            return Some((stem, ext));
        }
    }
    None
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.partial");
    let result = File::create(&tmp)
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

/// Resolves a user-selected directory to an actual Argus history directory
/// containing `.argus-history`. Checks the selected folder directly, or its
/// immediate `Argus History` child, without recursing arbitrarily.
pub fn resolve_source_history_dir(selected: &Path) -> Result<PathBuf, SnapshotError> {
    reject_reparse_ancestors(selected)?;
    if !selected.is_dir() {
        return Err(SnapshotError::SourceNotFound);
    }
    let direct_marker = selected.join(HISTORY_MARKER);
    if direct_marker.exists() {
        if is_symlink_or_reparse(&direct_marker)? {
            return Err(SnapshotError::UnsafePath);
        }
        return Ok(selected.to_path_buf());
    }
    let nested = selected.join(ARGUS_SUBDIR);
    if is_symlink_or_reparse(&nested)? {
        return Err(SnapshotError::UnsafePath);
    }
    let nested_marker = nested.join(HISTORY_MARKER);
    if nested.is_dir() && nested_marker.exists() {
        if is_symlink_or_reparse(&nested_marker)? {
            return Err(SnapshotError::UnsafePath);
        }
        return Ok(nested);
    }
    Err(SnapshotError::SourceNotFound)
}

/// Creates a verified, read-only history snapshot inside `<imports_root>/<tx_id>/history`
/// from `selected_source_dir`. Never modifies, recovers, or moves the source.
pub fn copy_history_snapshot(
    selected_source_dir: &Path,
    imports_root: &Path,
    product_id: &str,
    instance_id: &str,
) -> Result<HistorySnapshotManifest, SnapshotError> {
    let source_dir = resolve_source_history_dir(selected_source_dir)?;
    reject_reparse_ancestors(imports_root)?;
    fs::create_dir_all(imports_root)?;

    let canonical_source = fs::canonicalize(&source_dir)?;
    let canonical_imports = fs::canonicalize(imports_root)?;
    if paths_overlap(&canonical_source, &canonical_imports) {
        return Err(SnapshotError::UnsafePath);
    }

    // Hold read-only share_mode(1) on marker throughout scan & copy.
    let _marker_guard = open_readonly_stable(&source_dir.join(HISTORY_MARKER))?;

    let mut day_stems: BTreeSet<String> = BTreeSet::new();
    let mut sidecars: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for entry in fs::read_dir(&source_dir)? {
        let entry = entry?;
        let path = entry.path();
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name == COPY_SENTINEL || name == PUBLISH_SENTINEL || name.ends_with(".merge-tmp") {
            return Err(SnapshotError::MigrationInProgress);
        }
        if name == "watch" || name.ends_with(".watch") {
            return Err(SnapshotError::UnsupportedWatchFiles);
        }
        if let Some((stem, ext)) = classify_whitelisted_file(&name) {
            if is_symlink_or_reparse(&path)? {
                return Err(SnapshotError::UnsafePath);
            }
            if ext == ".hist" {
                day_stems.insert(stem.to_string());
            } else {
                sidecars.entry(stem.to_string()).or_default().push(name);
            }
        }
    }

    if day_stems.is_empty() {
        return Err(SnapshotError::EmptySource);
    }

    // Build deterministic list of whitelisted files to copy (only sidecars for present days).
    let mut files_to_copy: Vec<String> = Vec::new();
    for stem in &day_stems {
        files_to_copy.push(format!("{stem}.hist"));
        if let Some(extra) = sidecars.get(stem) {
            let mut sorted = extra.clone();
            sorted.sort();
            files_to_copy.extend(sorted);
        }
    }

    let tx_id = next_tx_id();
    let staging_dir = imports_root.join(format!("{STAGING_PREFIX}{tx_id}"));
    let staging_history = staging_dir.join("history");
    fs::create_dir_all(&staging_history)?;

    let copy_result = (|| -> Result<HistorySnapshotManifest, SnapshotError> {
        let mut digests = Vec::with_capacity(files_to_copy.len());
        let mut total_bytes: u64 = 0;

        for name in &files_to_copy {
            let src_path = source_dir.join(name);
            let mut src_file = open_readonly_stable(&src_path)?;
            let expected_len = src_file.metadata()?.len();

            // Validate ARGH v3/v4 header for .hist files before copying.
            let mut header = [0u8; 5];
            let mut dst_file = File::create(staging_history.join(name))?;
            let mut hasher = Sha256::new();
            let mut copied: u64 = 0;

            if name.ends_with(".hist") {
                if expected_len < 5 {
                    return Err(SnapshotError::UnsupportedFormat { file: name.clone() });
                }
                src_file
                    .read_exact(&mut header)
                    .map_err(|_| SnapshotError::UnsupportedFormat { file: name.clone() })?;
                if &header != ARGH_V3_HEADER && &header != ARGH_V4_HEADER {
                    return Err(SnapshotError::UnsupportedFormat { file: name.clone() });
                }
                dst_file.write_all(&header)?;
                hasher.update(header);
                copied += 5;
            }

            let mut buf = [0u8; 64 * 1024];
            loop {
                let n = src_file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                dst_file.write_all(&buf[..n])?;
                hasher.update(&buf[..n]);
                copied += n as u64;
            }
            dst_file.sync_all()?;

            // Verify file size remained stable during copy.
            let len_after = src_file.metadata()?.len();
            if copied != expected_len || len_after != expected_len {
                return Err(SnapshotError::SourceActive);
            }

            let hash_bytes = hasher.finalize();
            let mut hex = String::with_capacity(64);
            for b in hash_bytes {
                hex.push_str(&format!("{b:02x}"));
            }
            total_bytes = total_bytes.saturating_add(copied);
            digests.push(SnapshotFileDigest {
                name: name.clone(),
                bytes: copied,
                sha256: hex,
            });
        }

        // Write fresh marker and Nexus imported-snapshot owner record.
        let marker_file = File::create(staging_history.join(HISTORY_MARKER))?;
        marker_file.sync_all()?;

        let owner = SnapshotOwnerRecord::new(product_id, instance_id);
        let owner_bytes = serde_json::to_vec_pretty(&owner).map_err(io::Error::other)?;
        write_atomic(&staging_history.join(NEXUS_OWNER_FILE), &owner_bytes)?;

        // Post-copy verification: query the copied snapshot read-only via history::range.
        let Some((range_start_ms, range_end_ms)) = history::range(&staging_history) else {
            return Err(SnapshotError::VerificationFailed);
        };

        let created_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let manifest = HistorySnapshotManifest {
            tx_id: tx_id.clone(),
            created_at_ms,
            day_count: day_stems.len(),
            range_start_ms,
            range_end_ms,
            total_bytes,
            files: digests,
        };
        let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(io::Error::other)?;
        write_atomic(&staging_dir.join(MANIFEST_FILE), &manifest_bytes)?;
        Ok(manifest)
    })();

    let manifest = match copy_result {
        Ok(m) => m,
        Err(err) => {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(err);
        }
    };

    // Publish atomically on the same volume.
    let published_dir = imports_root.join(&tx_id);
    fs::rename(&staging_dir, &published_dir)?;

    // Register in snapshots.json.
    let mut registry = list_snapshots(imports_root)?;
    registry.push(manifest.clone());
    let reg_bytes = serde_json::to_vec_pretty(&registry).map_err(io::Error::other)?;
    write_atomic(&imports_root.join(REGISTRY_FILE), &reg_bytes)?;

    log::info!(
        "history_import: published snapshot tx={} days={} files={} bytes={}",
        manifest.tx_id,
        manifest.day_count,
        manifest.files.len(),
        manifest.total_bytes
    );

    Ok(manifest)
}

/// Lists all registered Nexus history snapshots under `imports_root`.
pub fn list_snapshots(imports_root: &Path) -> Result<Vec<HistorySnapshotManifest>, SnapshotError> {
    if is_symlink_or_reparse(imports_root)? {
        return Err(SnapshotError::UnsafePath);
    }
    let reg_path = imports_root.join(REGISTRY_FILE);
    let bytes = match fs::read(&reg_path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(SnapshotError::Io(e)),
    };
    let list: Vec<HistorySnapshotManifest> =
        serde_json::from_slice(&bytes).map_err(|_| SnapshotError::VerificationFailed)?;
    Ok(list)
}

/// Removes a Nexus-owned snapshot strictly inside `imports_root`.
pub fn remove_snapshot(imports_root: &Path, tx_id: &str) -> Result<bool, SnapshotError> {
    if !valid_tx_id(tx_id) || is_symlink_or_reparse(imports_root)? {
        return Err(SnapshotError::UnsafePath);
    }
    let target_dir = imports_root.join(tx_id);
    if is_symlink_or_reparse(&target_dir)? {
        return Err(SnapshotError::UnsafePath);
    }
    let existed = target_dir.exists();
    if existed {
        fs::remove_dir_all(&target_dir)?;
    }
    let mut registry = list_snapshots(imports_root)?;
    let before = registry.len();
    registry.retain(|m| m.tx_id != tx_id);
    if registry.len() != before {
        let reg_bytes = serde_json::to_vec_pretty(&registry).map_err(io::Error::other)?;
        write_atomic(&imports_root.join(REGISTRY_FILE), &reg_bytes)?;
    }
    Ok(existed || registry.len() != before)
}

/// Cleans up incomplete `staging-*` directories strictly inside `imports_root`.
/// Published snapshots and anything outside `imports_root` are never touched.
pub fn recover_interrupted_snapshots(
    imports_root: &Path,
) -> Result<SnapshotRecoveryReport, SnapshotError> {
    let mut report = SnapshotRecoveryReport::default();
    if is_symlink_or_reparse(imports_root)? {
        return Err(SnapshotError::UnsafePath);
    }
    let entries = match fs::read_dir(imports_root) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(report),
        Err(e) => return Err(SnapshotError::Io(e)),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(tx_id) = name.strip_prefix(STAGING_PREFIX) else {
            continue;
        };
        if !valid_tx_id(tx_id) || is_symlink_or_reparse(&path)? || !path.is_dir() {
            report.skipped.push(name);
            continue;
        }
        fs::remove_dir_all(&path)?;
        report.removed_staging.push(name);
    }
    Ok(report)
}
