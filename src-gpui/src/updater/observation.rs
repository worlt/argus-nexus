//! Opt-in inspection of the actual host, independent of frontend fixture answers.
use std::path::Path;

use serde_json::{Value, json};

use crate::{Options, native_runtime::Host};

pub(crate) fn snapshot(app: &Host, options: &Options) -> Value {
    let root = std::env::var_os("ARGUS_TEST_DATA_ROOT").map(std::path::PathBuf::from);
    if !allowed(
        app.config(),
        options,
        std::env::var_os("ARGUS_TEST_UPDATE_OBSERVE").is_some_and(|v| v == "1"),
        root.as_deref(),
    ) {
        return Value::Null;
    }
    inspect(app)
}

fn allowed(
    config: &crate::native_runtime::Config,
    options: &Options,
    opt_in: bool,
    root: Option<&Path>,
) -> bool {
    opt_in
        && options.test
        && options.fixture.is_some()
        && config.test_mode
        && options.identifier == config.identifier
        && argus_app::config::test_identifier_is_valid(&options.identifier)
        && root.is_some_and(Path::is_absolute)
}

fn inspect(app: &Host) -> Value {
    // status()/require_enabled() revoke offers and publish events. Never call
    // them here: even inconsistent mutable state must remain observable as-is.
    let reason = super::gate_reason(app);
    let reason_key = super::gate_reason_key(app);
    let settings = app.settings().get();
    let inner = app.updates().0.lock().unwrap();
    json!({
        "source": "actualHost",
        "identifier": app.config().identifier,
        "productId": argus_app::config::identifier(),
        "pid": std::process::id(),
        "developmentBuild": cfg!(debug_assertions),
        "distributionDisabledKey": argus_app::config::distribution().update_disabled_key(),
        "disabledReasonKey": reason_key,
        "gateEnabled": reason.is_none(),
        "disabledReason": reason,
        "settingsUnread": app.settings().unread(),
        "settingsStartFailureRecorded": app.settings().start_failure().is_some(),
        "historyRecordingAllowed": app.history_dir().recording_allowed,
        "savedUpdateCheck": settings.update_check,
        "minisignKeyPresent": !super::TrustedKeys::embedded().minisign.is_empty(),
        "releaseProductConfigured": super::ReleaseProduct::active().is_some(),
        "candidateSourceCount": super::sources(settings.update_route, &settings.update_proxy).len(),
        "status": inner.status,
        "hasReady": inner.ready.is_some(),
        "generation": inner.generation,
        "nextCheck": inner.next_check,
        "restoreWaitSatisfied": *app.updates().1.borrow(),
    })
}

#[cfg(test)]
mod tests {
    use super::{allowed, inspect};
    use crate::{
        Options,
        native_runtime::Host,
        update_state::{Ready, UpdatePhase},
    };

    fn options(identifier: String) -> Options {
        Options {
            hidden: true,
            identifier,
            fixture: Some("fictional.json".into()),
            page: String::new(),
            stop_after: None,
            test: true,
            control_stdin: false,
            width: 800.0,
            height: 600.0,
        }
    }

    #[test]
    fn observation_requires_opt_in_fixture_identity_and_absolute_root() {
        let root = tempfile::tempdir().unwrap();
        let id = format!(
            "{}.test.update-observation",
            argus_app::config::identifier()
        );
        let app = crate::native_runtime::Config {
            identifier: id.clone(),
            test_mode: true,
        };
        let mut opts = options(id);
        assert!(allowed(&app, &opts, true, Some(root.path())));
        assert!(!allowed(&app, &opts, false, Some(root.path())));
        assert!(!allowed(&app, &opts, true, None));
        assert!(!allowed(
            &app,
            &opts,
            true,
            Some(std::path::Path::new("relative"))
        ));
        opts.fixture = None;
        assert!(!allowed(&app, &opts, true, Some(root.path())));
        opts.fixture = Some("fictional.json".into());
        opts.test = false;
        assert!(!allowed(&app, &opts, true, Some(root.path())));
        opts.test = true;
        opts.identifier = format!("{}.test.other", argus_app::config::identifier());
        assert!(!allowed(&app, &opts, true, Some(root.path())));
        for id in [
            argus_app::config::identifier(),
            "dev.contoso.monitor.test.other",
        ] {
            let other = crate::native_runtime::Config {
                identifier: id.into(),
                test_mode: true,
            };
            assert!(!allowed(
                &other,
                &options(id.into()),
                true,
                Some(root.path())
            ));
        }
        let production = crate::native_runtime::Config {
            identifier: app.identifier.clone(),
            test_mode: false,
        };
        assert!(!allowed(
            &production,
            &options(app.identifier),
            true,
            Some(root.path())
        ));
    }

    #[test]
    fn observation_preserves_offers_and_matches_the_enforcing_gate() {
        crate::catalog::register();
        let root = tempfile::tempdir().unwrap();
        let id = format!(
            "{}.test.update-observation",
            argus_app::config::identifier()
        );
        let app = Host::for_test(&id, root.path());
        {
            let mut inner = app.updates().0.lock().unwrap();
            inner.status.state = UpdatePhase::Ready;
            inner.status.version = Some("9.9.9".into());
            inner.ready = Some(Ready {
                version: "9.9.9".into(),
                path: root.path().join("fictional.exe"),
                signature: String::new(),
                pq_signature: None,
            });
            inner.generation = 7;
            inner.next_check = 42;
        }
        app.updates().1.send_replace(false);
        let first = inspect(&app);
        assert_eq!(first["status"]["state"], "ready");
        assert_eq!(first["gateEnabled"], false);
        assert_eq!(first["hasReady"], true);
        assert_eq!(first["generation"], 7);
        assert_eq!(first["nextCheck"], 42);
        assert_eq!(first["restoreWaitSatisfied"], false);
        assert_eq!(inspect(&app), first);
        let rejection = crate::updater::require_enabled(&app).unwrap_err();
        assert_eq!(first["disabledReason"], rejection);
        let enforced = inspect(&app);
        assert_eq!(enforced["status"]["state"], "disabled");
        assert_eq!(enforced["hasReady"], false);
        assert_eq!(enforced["generation"], 8);
    }

    #[cfg(windows)]
    #[test]
    fn observation_reports_unread_settings_precedence_and_preserves_file() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::sync::{Arc, RwLock};
        use std::time::Duration;

        use argus_app::settings::SettingsStore;
        use argus_core::{meta::MetaStore, services::ServiceCatalog};

        use crate::hotkey::HotkeyState;
        use crate::native_runtime::Config;
        use crate::sampler::Sampler;
        use crate::{AppState, HistoryDir, Latest};

        crate::catalog::register();
        let root = tempfile::tempdir().unwrap();
        let id = format!("{}.test.settings-unread", argus_app::config::identifier());
        let file = root.path().join("settings.json");
        let before = br#"{"updateCheck":false,"closeToTray":true,"theme":"light"}"#;
        std::fs::write(&file, before).unwrap();
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&file)
            .unwrap();
        let settings = SettingsStore::load_waiting(file.clone(), Duration::ZERO);
        let unread = settings.unread();
        let (updates, worker) = crate::updater::init_updates(&id, unread);
        assert!(!worker);
        let history = root.path().join("history");
        let app = Host::new(
            Config {
                identifier: id,
                test_mode: true,
            },
            AppState {
                sampler: Sampler::inactive(),
                elevated: false,
                task_manager_start: false,
                meta: MetaStore::inactive(),
                services: ServiceCatalog::default(),
                rules: Arc::new(argus_service::RuleRunner::inactive()),
            },
            settings,
            HotkeyState::default(),
            Latest::default(),
            HistoryDir {
                path: RwLock::new(history.clone()),
                default: history,
                recording_allowed: false,
            },
            updates,
        );
        let observed = inspect(&app);
        assert_eq!(observed["source"], "actualHost");
        assert_eq!(
            observed["distributionDisabledKey"],
            "updater.channelUnconfigured"
        );
        assert_eq!(observed["disabledReasonKey"], "app.settingsUnread");
        assert_eq!(observed["gateEnabled"], false);
        assert_eq!(observed["settingsUnread"], true);
        assert_eq!(observed["settingsStartFailureRecorded"], true);
        assert_eq!(observed["historyRecordingAllowed"], false);
        assert_eq!(observed["savedUpdateCheck"], true);
        assert_eq!(observed["status"]["state"], "disabled");
        assert_eq!(observed["status"]["error"], observed["disabledReason"]);
        drop(held);
        assert_eq!(inspect(&app), observed);
        assert!(app.settings().flush().is_err());
        assert_eq!(std::fs::read(&file).unwrap(), before);
        assert!(!file.with_extension("json.bad").exists());
        assert!(!file.with_extension("json.partial").exists());
    }
}
