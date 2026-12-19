use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::preferences;
use crate::settings::{BACKGROUND_INTERVALS, Language, Theme, Thresholds, TrayIcon, TrayMenu};

use super::{
    DiffKind, ExcludedItem, ExclusionReason, FieldDiff, ImportError, ImportUnit, UnitPreview,
};

/// Maximum size in bytes accepted when reading a source JSON file for import.
pub const MAX_IMPORT_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// Exact set of top-level `settings.json` keys eligible for import per
/// `nexus/COMPATIBILITY.md`.
pub const SETTINGS_ALLOWLIST: &[&str] = &[
    "language",
    "theme",
    "closeToTray",
    "trayIcon",
    "trayCard",
    "trayMenu",
    "minimizedInterval",
    "trayInterval",
    "thresholds",
    "whatsNew",
];

const SETTINGS_EXCLUDED_PATH_UPDATE_VERSION: &[&str] = &[
    "historyDir",
    "updateCheck",
    "updateNotify",
    "updateChannel",
    "updateRoute",
    "updateProxy",
    "seenVersion",
    "onboarding",
];

const SETTINGS_EXCLUDED_SIDE_EFFECT: &[&str] = &[
    "history",
    "historyKeepDays",
    "historyKeepBytes",
    "historyDetail",
    "historyRecord",
    "historyProcesses",
    "rules",
    "hotkey",
    "hotkeyEnabled",
    "kernelSensors",
    "aiAccess",
    "desktopMonitor",
    "taskbarMonitor",
];

const SETTINGS_EXCLUDED_MACHINE_SPECIFIC: &[&str] = &["graphicsAdapter", "hardwareAcceleration"];

const PREFS_ALLOWED_EXACT: &[&str] = &[
    "page",
    "startPage",
    "view",
    "connectionView",
    "detailsPanel",
    "navExpanded",
    "navWidth",
    "navPosition",
    "detailsWidth",
    "perfSideWidth",
    "overviewHardwareVisible",
    "overviewTipsExpanded",
    "openedConnectionApps",
    "keepOnTop",
    "interval",
    "perfDevice",
    "cpuMode",
    "cpuPage",
    "coreFilter",
    "kernelTime",
    "gpuEngines",
    "gpuEngineShare",
    "diskRawHex",
    "groupByUser",
    "collapsedUsers",
    "holdOrder",
    "historyRange",
    "sort",
    "uiScale",
    "fontSize",
    "density",
];

const PREFS_ALLOWED_PREFIXES: &[&str] = &[
    "sort.",
    "columns.",
    "colWidths.",
    "columnWidths.",
    "filter.",
    "filters.",
    "rowMarks.",
    "visibility.",
    "font.",
    "unit.",
];

const PREFS_EXCLUDED_PATH_UPDATE_VERSION: &[&str] = &["migrations"];
const PREFS_EXCLUDED_PREFIXES: &[&str] = &["update.", "star.", "portable.", "import."];

/// Returns whether a preference key inside `preferences.json` `"values"` is
/// registered in the Nexus import allowlist.
pub fn is_allowed_preference_key(key: &str) -> bool {
    if !preferences::valid_key(key) {
        return false;
    }
    if PREFS_EXCLUDED_PATH_UPDATE_VERSION.contains(&key)
        || PREFS_EXCLUDED_PREFIXES.iter().any(|p| key.starts_with(p))
    {
        return false;
    }
    PREFS_ALLOWED_EXACT.contains(&key) || PREFS_ALLOWED_PREFIXES.iter().any(|p| key.starts_with(p))
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Reads a source file strictly read-only with a hard byte limit. Never
/// creates, modifies, renames, or recovers the source file.
pub(crate) fn read_bounded_readonly(path: &Path) -> Result<(Vec<u8>, String), ImportError> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(ImportError::SourceNotFound),
        Err(e) => return Err(ImportError::Io(e)),
    };
    let meta = file.metadata()?;
    if meta.len() > MAX_IMPORT_FILE_BYTES {
        return Err(ImportError::SourceTooLarge {
            len: meta.len(),
            limit: MAX_IMPORT_FILE_BYTES,
        });
    }
    let mut buf = Vec::with_capacity(meta.len().min(MAX_IMPORT_FILE_BYTES) as usize);
    let mut limited = file.take(MAX_IMPORT_FILE_BYTES + 1);
    limited.read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_IMPORT_FILE_BYTES {
        return Err(ImportError::SourceTooLarge {
            len: buf.len() as u64,
            limit: MAX_IMPORT_FILE_BYTES,
        });
    }
    let hash = sha256_hex(&buf);
    Ok((buf, hash))
}

pub(crate) type OptionalTarget = Option<(Vec<u8>, String, Map<String, Value>)>;

/// Reads an optional target file (missing file => `Ok(None)`).
pub(crate) fn read_optional_target(path: &Path) -> Result<OptionalTarget, ImportError> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ImportError::Io(e)),
    };
    let hash = sha256_hex(&bytes);
    let root: Map<String, Value> =
        serde_json::from_slice(&bytes).map_err(|_| ImportError::InvalidTargetFormat)?;
    Ok(Some((bytes, hash, root)))
}

fn validate_settings_field(key: &str, raw: &Value) -> Option<Value> {
    match key {
        "language" => {
            let tag = raw.as_str()?;
            let lang = Language::from(tag.to_string());
            serde_json::to_value(lang).ok()
        }
        "theme" => {
            let name = raw.as_str()?;
            if !matches!(name, "system" | "light" | "dark") {
                return None;
            }
            let theme = Theme::from(name.to_string());
            serde_json::to_value(theme).ok()
        }
        "closeToTray" | "trayCard" | "whatsNew" => raw.as_bool().map(Value::Bool),
        "trayIcon" => {
            let name = raw.as_str()?;
            if !matches!(name, "logo" | "load" | "share" | "number" | "runner") {
                return None;
            }
            let icon = TrayIcon::from(name.to_string());
            serde_json::to_value(icon).ok()
        }
        "trayMenu" => {
            let name = raw.as_str()?;
            if !matches!(name, "panel" | "menu") {
                return None;
            }
            let menu = TrayMenu::from(name.to_string());
            serde_json::to_value(menu).ok()
        }
        "minimizedInterval" | "trayInterval" => {
            let ms = raw.as_u64()?;
            if BACKGROUND_INTERVALS.contains(&ms) {
                Some(Value::from(ms))
            } else {
                None
            }
        }
        "thresholds" => {
            if !raw.is_object() {
                return None;
            }
            let parsed: Thresholds = serde_json::from_value(raw.clone()).ok()?;
            serde_json::to_value(parsed).ok()
        }
        _ => None,
    }
}

fn classify_excluded_settings_key(key: &str) -> ExclusionReason {
    if SETTINGS_EXCLUDED_PATH_UPDATE_VERSION.contains(&key) {
        ExclusionReason::PathUpdateVersion
    } else if SETTINGS_EXCLUDED_SIDE_EFFECT.contains(&key) {
        ExclusionReason::SideEffect
    } else if SETTINGS_EXCLUDED_MACHINE_SPECIFIC.contains(&key) {
        ExclusionReason::MachineSpecific
    } else {
        ExclusionReason::Unknown
    }
}

/// Builds a read-only preview of importing `source_path` (`settings.json`)
/// into `target_path`. Neither file is modified.
pub fn preview_settings(
    source_path: &Path,
    target_path: &Path,
) -> Result<UnitPreview, ImportError> {
    let (source_bytes, source_hash) = read_bounded_readonly(source_path)?;
    let source_root: Map<String, Value> =
        serde_json::from_slice(&source_bytes).map_err(|_| ImportError::InvalidSourceFormat)?;

    let target = read_optional_target(target_path)?;
    let target_hash = target.as_ref().map(|(_, h, _)| h.clone());
    let target_map = target.map(|(_, _, m)| m).unwrap_or_default();

    let mut diffs = Vec::new();
    let mut excluded = Vec::new();

    // Sort keys deterministically for stable previews and tests.
    let sorted: BTreeMap<&String, &Value> = source_root.iter().collect();
    for (key, raw_value) in sorted {
        if SETTINGS_ALLOWLIST.contains(&key.as_str()) {
            match validate_settings_field(key, raw_value) {
                Some(validated) => {
                    let target_value = target_map.get(key).cloned();
                    let kind = match &target_value {
                        None => DiffKind::FillMissing,
                        Some(existing) if existing == &validated => DiffKind::Unchanged,
                        Some(_) => DiffKind::Conflict,
                    };
                    diffs.push(FieldDiff {
                        key: key.clone(),
                        kind,
                        source_value: validated,
                        target_value,
                    });
                }
                None => {
                    excluded.push(ExcludedItem {
                        key: key.clone(),
                        reason: ExclusionReason::InvalidValue,
                    });
                }
            }
        } else {
            excluded.push(ExcludedItem {
                key: key.clone(),
                reason: classify_excluded_settings_key(key),
            });
        }
    }

    Ok(UnitPreview {
        unit: ImportUnit::Settings,
        source_hash,
        target_hash,
        diffs,
        excluded,
        migrations_applied: 0,
    })
}

/// Builds a read-only preview of importing `source_path` (`preferences.json`)
/// into `target_path`. Preserves 0.5+ preference migration semantics in memory
/// on the imported copy without modifying the source file or copying the
/// `migrations` counter.
pub fn preview_preferences(
    source_path: &Path,
    target_path: &Path,
) -> Result<UnitPreview, ImportError> {
    let (source_bytes, source_hash) = read_bounded_readonly(source_path)?;
    let source_root: Map<String, Value> =
        serde_json::from_slice(&source_bytes).map_err(|_| ImportError::InvalidSourceFormat)?;

    let target = read_optional_target(target_path)?;
    let target_hash = target.as_ref().map(|(_, h, _)| h.clone());
    let target_values: Map<String, Value> = target
        .and_then(|(_, _, mut m)| match m.remove("values") {
            Some(Value::Object(v)) => Some(v),
            _ => None,
        })
        .unwrap_or_default();

    let mut diffs = Vec::new();
    let mut excluded = Vec::new();

    for key in source_root.keys() {
        match key.as_str() {
            "values" => {}
            "window" => excluded.push(ExcludedItem {
                key: "window".into(),
                reason: ExclusionReason::WindowPlacement,
            }),
            other => excluded.push(ExcludedItem {
                key: other.into(),
                reason: ExclusionReason::Unknown,
            }),
        }
    }

    let source_values = match source_root.get("values") {
        Some(Value::Object(map)) => map.clone(),
        Some(_) => return Err(ImportError::InvalidSourceFormat),
        None => Map::new(),
    };

    // Apply existing 0.5+ preference migration in memory on the imported copy:
    // releases up to 0.5.0 saved `historyRange` without restoring it, so
    // `MIGRATIONS[0]` clears `historyRange` when `migrations < 1`.
    let source_migrated = source_values
        .get("migrations")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let mut migrations_applied = 0usize;
    let drop_legacy_history_range =
        source_migrated < 1 && source_values.contains_key("historyRange");
    if drop_legacy_history_range {
        migrations_applied = 1;
    }

    let sorted: BTreeMap<&String, &Value> = source_values.iter().collect();
    for (key, raw_value) in sorted {
        if PREFS_EXCLUDED_PATH_UPDATE_VERSION.contains(&key.as_str())
            || PREFS_EXCLUDED_PREFIXES.iter().any(|p| key.starts_with(p))
        {
            excluded.push(ExcludedItem {
                key: key.clone(),
                reason: ExclusionReason::PathUpdateVersion,
            });
            continue;
        }
        if drop_legacy_history_range && key == "historyRange" {
            continue;
        }
        if !is_allowed_preference_key(key) {
            excluded.push(ExcludedItem {
                key: key.clone(),
                reason: ExclusionReason::Unknown,
            });
            continue;
        }
        if raw_value.is_null() {
            excluded.push(ExcludedItem {
                key: key.clone(),
                reason: ExclusionReason::InvalidValue,
            });
            continue;
        }
        let target_value = target_values.get(key).cloned();
        let kind = match &target_value {
            None => DiffKind::FillMissing,
            Some(existing) if existing == raw_value => DiffKind::Unchanged,
            Some(_) => DiffKind::Conflict,
        };
        diffs.push(FieldDiff {
            key: key.clone(),
            kind,
            source_value: raw_value.clone(),
            target_value,
        });
    }

    Ok(UnitPreview {
        unit: ImportUnit::Preferences,
        source_hash,
        target_hash,
        diffs,
        excluded,
        migrations_applied,
    })
}
