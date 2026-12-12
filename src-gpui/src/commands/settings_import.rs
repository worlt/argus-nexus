//! Host command handlers for allowlisted settings and UI preferences import
//! preview, independent per-unit commit, and conditional undo.

use std::path::{Path, PathBuf};

use argus_app::settings_import::{
    ImportError, ImportSelection, ImportUnit, UnitPreview, commit_preferences,
    commit_settings_with_store, preview_preferences, preview_settings,
    recover_interrupted_transactions, undo_preferences, undo_settings_with_store,
};
use argus_core::tr;
use serde::{Deserialize, Serialize};

use crate::native_runtime::Host;
use crate::settings::SettingsView;

/// Result of previewing a single import unit (`settings.json` or `preferences.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum UnitPreviewOutcome {
    Ready { preview: UnitPreview },
    NotFound,
    Error { code: String, message: String },
}

/// Combined read-only preview for both independent units in a source folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsImportPreviewReply {
    pub source_dir: String,
    pub settings: UnitPreviewOutcome,
    pub preferences: UnitPreviewOutcome,
}

/// Result of committing a single import unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum UnitCommitOutcome {
    Committed {
        tx_id: String,
        applied_keys: Vec<String>,
    },
    NoOp,
    Failed {
        code: String,
        message: String,
    },
}

/// Per-unit commit outcomes so partial failure is never masked as a single success.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsImportCommitReply {
    pub settings: Option<UnitCommitOutcome>,
    pub preferences: Option<UnitCommitOutcome>,
    pub settings_view: Option<SettingsView>,
    pub preferences_reloaded: bool,
}

/// Result of undoing a single committed import unit.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsImportUndoReply {
    pub unit: ImportUnit,
    pub tx_id: String,
    pub restored_existed: bool,
    pub settings_view: Option<SettingsView>,
    pub preferences_reloaded: bool,
}

fn error_code(err: &ImportError) -> &'static str {
    match err {
        ImportError::SourceNotFound => "sourceNotFound",
        ImportError::SourceTooLarge { .. } => "sourceTooLarge",
        ImportError::InvalidSourceFormat => "invalidSourceFormat",
        ImportError::InvalidTargetFormat => "invalidTargetFormat",
        ImportError::ConcurrentModification { which: "source" } => "sourceModified",
        ImportError::ConcurrentModification { .. } => "targetModified",
        ImportError::UndoTargetModified => "undoTargetModified",
        ImportError::InvalidTransactionState => "invalidTransactionState",
        ImportError::UnsafePath => "unsafePath",
        ImportError::Io(_) => "io",
    }
}

pub fn format_import_error(err: &ImportError) -> String {
    match err {
        ImportError::SourceNotFound => tr!("settings.import.error.sourceNotFound"),
        ImportError::SourceTooLarge { .. } => tr!("settings.import.error.sourceTooLarge"),
        ImportError::InvalidSourceFormat => tr!("settings.import.error.invalidSourceFormat"),
        ImportError::InvalidTargetFormat => tr!("settings.import.error.invalidTargetFormat"),
        ImportError::ConcurrentModification { which: "source" } => {
            tr!("settings.import.error.sourceModified")
        }
        ImportError::ConcurrentModification { .. } => tr!("settings.import.error.targetModified"),
        ImportError::UndoTargetModified => tr!("settings.import.error.undoTargetModified"),
        ImportError::InvalidTransactionState => {
            tr!("settings.import.error.invalidTransactionState")
        }
        ImportError::UnsafePath => tr!("settings.import.error.unsafePath"),
        ImportError::Io(io_err) => tr!(
            "settings.import.error.io",
            error = argus_core::os_message::io_error(io_err)
        ),
    }
}

fn import_paths(host: &Host) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let config_dir = host.path().app_config_dir().map_err(|e| e.to_string())?;
    let local_dir = host
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?;
    Ok((
        config_dir.join("settings.json"),
        config_dir.join("preferences.json"),
        local_dir.join("imports"),
    ))
}

fn preview_one(result: Result<UnitPreview, ImportError>) -> UnitPreviewOutcome {
    match result {
        Ok(preview) => UnitPreviewOutcome::Ready { preview },
        Err(ImportError::SourceNotFound) => UnitPreviewOutcome::NotFound,
        Err(err) => UnitPreviewOutcome::Error {
            code: error_code(&err).to_string(),
            message: format_import_error(&err),
        },
    }
}

/// Read-only preview of `settings.json` and `preferences.json` inside `source_dir`.
pub fn preview_settings_import(
    host: &Host,
    source_dir: &str,
) -> Result<SettingsImportPreviewReply, String> {
    let trimmed = source_dir.trim();
    if trimmed.is_empty() {
        return Err(tr!("settings.import.error.emptySource"));
    }
    let source_root = Path::new(trimmed);
    let (settings_target, prefs_target, imports_root) = import_paths(host)?;
    let _ = recover_interrupted_transactions(&imports_root, &settings_target, &prefs_target);

    let settings = preview_one(preview_settings(
        &source_root.join(ImportUnit::Settings.file_name()),
        &settings_target,
    ));
    let preferences = preview_one(preview_preferences(
        &source_root.join(ImportUnit::Preferences.file_name()),
        &prefs_target,
    ));

    Ok(SettingsImportPreviewReply {
        source_dir: trimmed.to_string(),
        settings,
        preferences,
    })
}

/// Commits the selected units independently, returning per-unit results.
pub fn commit_settings_import(
    host: &Host,
    source_dir: &str,
    settings_preview: Option<UnitPreview>,
    settings_selection: Option<ImportSelection>,
    preferences_preview: Option<UnitPreview>,
    preferences_selection: Option<ImportSelection>,
) -> Result<SettingsImportCommitReply, String> {
    let source_root = Path::new(source_dir.trim());
    let (settings_target, prefs_target, imports_root) = import_paths(host)?;
    let _ = recover_interrupted_transactions(&imports_root, &settings_target, &prefs_target);

    let mut settings_view = None;
    let settings = match (settings_preview, settings_selection) {
        (Some(preview), Some(selection)) => {
            let source_path = source_root.join(ImportUnit::Settings.file_name());
            match commit_settings_with_store(
                &source_path,
                host.settings(),
                &imports_root,
                &preview,
                &selection,
            ) {
                Ok(res) if res.no_op => Some(UnitCommitOutcome::NoOp),
                Ok(res) => {
                    let view = super::settings::settings_view(host);
                    crate::catalog::set_locale(view.settings.language.resolve());
                    settings_view = Some(view);
                    Some(UnitCommitOutcome::Committed {
                        tx_id: res.tx_id.unwrap_or_default(),
                        applied_keys: res.applied_keys,
                    })
                }
                Err(err) => Some(UnitCommitOutcome::Failed {
                    code: error_code(&err).to_string(),
                    message: format_import_error(&err),
                }),
            }
        }
        _ => None,
    };

    let mut preferences_reloaded = false;
    let preferences = match (preferences_preview, preferences_selection) {
        (Some(preview), Some(selection)) => {
            let source_path = source_root.join(ImportUnit::Preferences.file_name());
            match commit_preferences(
                &source_path,
                &prefs_target,
                &imports_root,
                &preview,
                &selection,
            ) {
                Ok(res) if res.no_op => Some(UnitCommitOutcome::NoOp),
                Ok(res) => {
                    preferences_reloaded = true;
                    Some(UnitCommitOutcome::Committed {
                        tx_id: res.tx_id.unwrap_or_default(),
                        applied_keys: res.applied_keys,
                    })
                }
                Err(err) => Some(UnitCommitOutcome::Failed {
                    code: error_code(&err).to_string(),
                    message: format_import_error(&err),
                }),
            }
        }
        _ => None,
    };

    Ok(SettingsImportCommitReply {
        settings,
        preferences,
        settings_view,
        preferences_reloaded,
    })
}

/// Conditionally undoes a previously committed unit transaction.
pub fn undo_settings_import(
    host: &Host,
    unit: ImportUnit,
    tx_id: &str,
) -> Result<SettingsImportUndoReply, String> {
    let (_settings_target, prefs_target, imports_root) = import_paths(host)?;
    match unit {
        ImportUnit::Settings => {
            let res = undo_settings_with_store(host.settings(), &imports_root, tx_id)
                .map_err(|err| format_import_error(&err))?;
            let view = super::settings::settings_view(host);
            crate::catalog::set_locale(view.settings.language.resolve());
            Ok(SettingsImportUndoReply {
                unit,
                tx_id: res.tx_id,
                restored_existed: res.restored_existed,
                settings_view: Some(view),
                preferences_reloaded: false,
            })
        }
        ImportUnit::Preferences => {
            let res = undo_preferences(&prefs_target, &imports_root, tx_id)
                .map_err(|err| format_import_error(&err))?;
            Ok(SettingsImportUndoReply {
                unit,
                tx_id: res.tx_id,
                restored_existed: res.restored_existed,
                settings_view: None,
                preferences_reloaded: true,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    use argus_app::settings_import::{ImportSelection, ImportUnit};

    use super::{
        UnitCommitOutcome, UnitPreviewOutcome, commit_settings_import, preview_settings_import,
        undo_settings_import,
    };
    use crate::native_runtime::Host;

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "argus-nexus-import-cmd-test-{}-{}-{}",
            name,
            std::process::id(),
            TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn preview_commit_partial_failure_and_undo_are_independent_per_unit() {
        let root = temp_dir("partial");
        let host_root = root.join("host");
        let source_dir = root.join("source");
        fs::create_dir_all(&host_root).unwrap();
        fs::create_dir_all(&source_dir).unwrap();

        fs::write(
            source_dir.join("settings.json"),
            r#"{"theme":"light","history":true,"hotkeyEnabled":true,"unknownKey":1}"#,
        )
        .unwrap();
        fs::write(
            source_dir.join("preferences.json"),
            r#"{"migrations":3,"values":{"navPosition":"top"}}"#,
        )
        .unwrap();

        let host = Host::for_test("dev.worlt.argusnexus.test.import-cmd", &host_root);
        let preview =
            preview_settings_import(&host, source_dir.to_str().unwrap()).expect("preview ok");

        let settings_preview = match preview.settings {
            UnitPreviewOutcome::Ready { preview } => preview,
            other => panic!("expected Ready settings preview, got {other:?}"),
        };
        let prefs_preview = match preview.preferences {
            UnitPreviewOutcome::Ready { preview } => preview,
            other => panic!("expected Ready preferences preview, got {other:?}"),
        };
        assert!(!settings_preview.excluded.is_empty());

        // Simulate active source modifying preferences.json after preview while
        // settings.json stays unchanged -> settings must succeed, preferences must fail.
        fs::write(
            source_dir.join("preferences.json"),
            r#"{"migrations":3,"values":{"navPosition":"side"}}"#,
        )
        .unwrap();

        let commit = commit_settings_import(
            &host,
            source_dir.to_str().unwrap(),
            Some(settings_preview),
            Some(ImportSelection::default()),
            Some(prefs_preview),
            Some(ImportSelection::default()),
        )
        .expect("commit reply");

        let settings_tx_id = match commit.settings {
            Some(UnitCommitOutcome::Committed {
                tx_id,
                applied_keys,
            }) => {
                assert_eq!(applied_keys, vec!["theme".to_string()]);
                tx_id
            }
            other => panic!("expected Committed settings outcome, got {other:?}"),
        };
        match commit.preferences {
            Some(UnitCommitOutcome::Failed { code, .. }) => {
                assert_eq!(code, "sourceModified");
            }
            other => panic!("expected Failed(sourceModified) preferences outcome, got {other:?}"),
        }
        assert!(commit.settings_view.is_some());
        assert!(!commit.preferences_reloaded);

        // Undo committed settings succeeds.
        let undone = undo_settings_import(&host, ImportUnit::Settings, &settings_tx_id)
            .expect("undo settings ok");
        assert_eq!(undone.unit, ImportUnit::Settings);
        assert!(undone.settings_view.is_some());

        // Second undo is rejected.
        assert!(undo_settings_import(&host, ImportUnit::Settings, &settings_tx_id).is_err());

        let _ = fs::remove_dir_all(&root);
    }
}
