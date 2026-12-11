//! Exercise production entry points with mutable offers and injected effects.
use std::sync::atomic::{AtomicUsize, Ordering};

use futures_util::FutureExt;

use super::{
    Failed, Failure, Inner, Network, Pending, Ready, ReleaseSource, Update, UpdateChannel,
    UpdateNetwork, UpdatePhase, UpdateRoute, UpdateStatus, check_once, check_with, disabled_reason,
    download_installer, file_name, find, install_with, keep_in, launch, require_enabled,
    restore_from, sources, status, take_relaunch_hidden_with, update_found, update_status,
};
use crate::native_runtime::Host;
use crate::update_transport::Error;

#[derive(Default)]
struct NetworkSpy {
    manifests: AtomicUsize,
    downloads: AtomicUsize,
}

impl UpdateNetwork for NetworkSpy {
    async fn find(&self, _: UpdateChannel, _: &ReleaseSource) -> Result<Option<Update>, Failed> {
        self.manifests.fetch_add(1, Ordering::SeqCst);
        Ok(Some(Update::for_test()))
    }

    async fn download(
        &self,
        _: &Update,
        _: impl FnMut(usize, Option<u64>) + Send,
    ) -> Result<Vec<u8>, Error> {
        self.downloads.fetch_add(1, Ordering::SeqCst);
        Ok(b"an injected installer".to_vec())
    }
}

fn host(root: &std::path::Path) -> Host {
    crate::catalog::register();
    Host::for_test("dev.argus.taskmanager.test.update-gate", root)
}

fn forged_offer(app: &Host) {
    let mut inner = app.updates().0.lock().unwrap();
    *inner = Inner::new(UpdateStatus {
        state: UpdatePhase::Ready,
        version: Some("9.9.9".into()),
        ..Default::default()
    });
    inner.ready = Some(Ready {
        version: "9.9.9".into(),
        path: "installer.exe".into(),
        signature: String::new(),
        pq_signature: None,
    });
}

fn pending() -> Pending {
    Pending {
        version: "9.9.9".into(),
        channel: UpdateChannel::Stable,
        file: file_name("9.9.9").unwrap(),
        signature: String::new(),
        pq_signature: None,
        date: None,
        signed_notes: None,
        source: None,
    }
}

#[test]
fn distribution_disables_release_and_development_builds_with_existing_keys() {
    let key = argus_app::config::distribution().update_disabled_key();
    let expected = disabled_reason(key, false, false, false);
    assert!(expected.as_ref().is_some_and(|reason| !reason.is_empty()));
    for development in [false, true] {
        for missing_key in [false, true] {
            assert_eq!(
                disabled_reason(key, development, missing_key, false),
                expected
            );
        }
    }
    let (updates, worker) = super::init_updates("dev.argus.taskmanager.test.update-gate", false);
    assert!(!worker);
    assert!(*updates.1.borrow());
    assert_eq!(
        updates.0.lock().unwrap().status.state,
        UpdatePhase::Disabled
    );
}

#[test]
fn isolated_test_identity_never_checks_installed_image_state() {
    let identifier = format!("{}.test.update-isolation", argus_app::config::identifier());
    let mut inspected_install = false;
    assert!(super::portable_for_identity(&identifier, || {
        inspected_install = true;
        false
    }));
    assert!(!inspected_install);

    let mut checked_install = false;
    assert!(!super::portable_for_identity(
        argus_app::config::identifier(),
        || {
            checked_install = true;
            false
        }
    ));
    assert!(checked_install);
}

#[test]
fn saved_true_and_forged_ready_cannot_check_any_route_or_download() {
    let root = tempfile::tempdir().unwrap();
    let app = host(root.path());
    let network = NetworkSpy::default();
    for channel in [UpdateChannel::Stable, UpdateChannel::Beta] {
        for route in [UpdateRoute::Auto, UpdateRoute::Direct, UpdateRoute::Proxy] {
            app.settings()
                .update(|settings| {
                    settings.update_check = true;
                    settings.update_channel = channel;
                    settings.update_route = route;
                    settings.update_proxy = "https://proxy.example.org/".into();
                })
                .unwrap();
            forged_offer(&app);
            // An incomplete restore cannot make a disabled check wait forever.
            app.updates().1.send_replace(false);
            assert!(
                Box::pin(check_with(&app, &network))
                    .now_or_never()
                    .is_some()
            );
            forged_offer(&app);
            smol::block_on(check_once(&app, 0, &network));
            for source in sources(route, "https://proxy.example.org/") {
                forged_offer(&app);
                assert!(smol::block_on(find(&app, channel, &source, &network)).is_err());
            }
            forged_offer(&app);
            assert!(matches!(
                smol::block_on(download_installer(
                    &app,
                    0,
                    &Update::for_test(),
                    &network,
                    |_, _| { panic!("unexpected progress") }
                )),
                Err(Error::Unavailable(_))
            ));
            assert!(app.settings().get().update_check);
            let shown = status(&app);
            assert_eq!(shown.state, UpdatePhase::Disabled);
            assert!(shown.version.is_none() && shown.checked_at.is_none());
            assert!(app.updates().0.lock().unwrap().ready.is_none());
        }
    }
    assert_eq!(network.manifests.load(Ordering::SeqCst), 0);
    assert_eq!(network.downloads.load(Ordering::SeqCst), 0);
    // The real entry points share the gate as well; no worker starts.
    super::start(&app);
    smol::block_on(check_with(&app, &Network));
}

#[test]
fn manual_commands_and_channel_changes_return_disabled_without_saving() {
    let root = tempfile::tempdir().unwrap();
    let app = host(root.path());
    app.settings()
        .update(|settings| settings.update_check = true)
        .unwrap();
    let before = std::fs::read(root.path().join("settings.json")).unwrap();
    forged_offer(&app);
    assert_eq!(
        crate::commands::check_update(&app).state,
        UpdatePhase::Disabled
    );
    for channel in [UpdateChannel::Stable, UpdateChannel::Beta] {
        for route in [UpdateRoute::Auto, UpdateRoute::Direct, UpdateRoute::Proxy] {
            forged_offer(&app);
            let result = crate::commands::set_update_settings(
                &app,
                true,
                channel,
                route,
                "https://proxy.example.org/".into(),
            );
            assert!(result.is_err_and(|reason| !reason.is_empty()));
        }
    }
    assert_eq!(
        std::fs::read(root.path().join("settings.json")).unwrap(),
        before
    );
    forged_offer(&app);
    super::reset(&app);
    assert_eq!(status(&app).state, UpdatePhase::Disabled);
}

#[test]
fn disabled_callbacks_cannot_publish_ready_or_restart_a_check() {
    let root = tempfile::tempdir().unwrap();
    let app = host(root.path());
    forged_offer(&app);
    let generation = app.updates().0.lock().unwrap().begin_check().unwrap();
    let applied = AtomicUsize::new(0);
    assert!(!update_found(&app, generation, |_| {
        applied.fetch_add(1, Ordering::SeqCst);
    }));
    update_status(&app, |_| {
        applied.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(applied.load(Ordering::SeqCst), 0);
    let mut inner = app.updates().0.lock().unwrap();
    assert!(!inner.current(generation));
    assert!(inner.end_check(generation).is_none());
    assert!(inner.begin_check().is_none());
    assert!(inner.start_install().is_none());
    assert!(inner.ready.is_none());
}

#[test]
fn cached_installers_are_neither_restored_overwritten_nor_removed() {
    let root = tempfile::tempdir().unwrap();
    let app = host(root.path());
    let dir = root.path().join("updates");
    std::fs::create_dir(&dir).unwrap();
    let pending = pending();
    let installer = dir.join(&pending.file);
    let record = dir.join(super::PENDING);
    let before = serde_json::to_vec(&pending).unwrap();
    std::fs::write(&record, &before).unwrap();
    std::fs::write(&installer, b"original cache sentinel").unwrap();
    forged_offer(&app);
    restore_from(&app, &dir);
    assert!(keep_in(&app, 0, pending, b"replacement", &dir).is_err());
    assert_eq!(std::fs::read(record).unwrap(), before);
    assert_eq!(
        std::fs::read(installer).unwrap(),
        b"original cache sentinel"
    );
    assert_eq!(std::fs::read_dir(dir).unwrap().count(), 2);
    assert_eq!(status(&app).state, UpdatePhase::Disabled);
}

#[test]
fn a_forged_installer_cannot_launch_or_consume_a_relaunch_marker() {
    let root = tempfile::tempdir().unwrap();
    let app = host(root.path());
    let launches = AtomicUsize::new(0);
    forged_offer(&app);
    let result = install_with(&app, |_, _| {
        launches.fetch_add(1, Ordering::SeqCst);
        Failure::Cancelled
    });
    assert!(result.is_err_and(|error| !error.cancelled && !error.message.is_empty()));
    assert_eq!(launches.load(Ordering::SeqCst), 0);
    let ready = Ready {
        version: "9.9.9".into(),
        path: root.path().join("absent-installer.exe"),
        signature: String::new(),
        pq_signature: None,
    };
    assert!(matches!(launch(&app, &ready), Failure::Unavailable(_)));
    let marker = root.path().join(super::RELAUNCH_HIDDEN);
    std::fs::write(&marker, b"original marker").unwrap();
    let takes = AtomicUsize::new(0);
    assert!(!take_relaunch_hidden_with(&app, || {
        takes.fetch_add(1, Ordering::SeqCst);
        std::fs::remove_file(&marker).is_ok()
    }));
    assert_eq!(takes.load(Ordering::SeqCst), 0);
    assert_eq!(std::fs::read(marker).unwrap(), b"original marker");
    assert!(require_enabled(&app).is_err());
}
