use argus_app::commands as app_commands;

use super::HostShellPort;
use super::settings::settings_view;
use crate::native_runtime::Host;
use crate::settings::{SettingsView, UpdateChannel, UpdateRoute};
use crate::updater::{self, UpdateStatus};

pub fn update_status(app: &Host) -> UpdateStatus {
    updater::status(app)
}

/// Starts a check; progress arrives as `update-status` events.
pub fn check_update(app: &Host) -> UpdateStatus {
    if updater::require_enabled(app).is_err() {
        return updater::status(app);
    }
    let handle = app.clone();
    crate::async_runtime::spawn(async move { updater::check(&handle).await });
    updater::status(app)
}

/// Runs the downloaded installer; Argus exits and the installer relaunches it.
pub fn install_update(app: &Host) -> Result<(), updater::InstallError> {
    updater::install(app)
}

pub fn set_update_settings(
    app: &Host,
    check: bool,
    channel: UpdateChannel,
    route: UpdateRoute,
    proxy: String,
) -> Result<SettingsView, String> {
    updater::require_enabled(app)?;
    let proxy = updater::normalize_proxy(&proxy)?;
    let store = app.settings();
    let previous = store.get().update_channel;
    store
        .update(|s| {
            s.update_check = check;
            s.update_channel = channel;
            s.update_route = route;
            s.update_proxy = proxy;
        })
        .map_err(|e| argus_core::os_message::io_error(&e))?;
    // A downloaded update belongs to the old channel; look at the new one now.
    if previous != channel {
        updater::reset(app);
        let handle = app.clone();
        crate::async_runtime::spawn(async move { updater::check(&handle).await });
    }
    Ok(settings_view(app))
}

pub fn open_release_page(version: String) -> Result<(), String> {
    app_commands::open_release_page(
        &HostShellPort(None),
        argus_app::public_links::configured(),
        &version,
    )
}

pub fn open_sensor_driver_page() -> Result<(), String> {
    app_commands::open_sensor_driver_page(&HostShellPort(None))
}

/// Opens the configured Nexus homepage.
pub fn open_homepage() -> Result<(), String> {
    app_commands::open_homepage(&HostShellPort(None), argus_app::public_links::configured())
}

/// Opens the configured Nexus repository.
pub fn open_repository() -> Result<(), String> {
    app_commands::open_repository(&HostShellPort(None), argus_app::public_links::configured())
}

pub fn open_upstream_repository() -> Result<(), String> {
    app_commands::open_upstream_repository(&HostShellPort(None))
}

pub fn open_download_page() -> Result<(), String> {
    app_commands::open_download_page(&HostShellPort(None), argus_app::public_links::configured())
}

/// Opens an explicitly configured Nexus page.
pub fn open_project_page(page: String) -> Result<(), String> {
    app_commands::open_project_page(
        &HostShellPort(None),
        argus_app::public_links::configured(),
        page,
    )
}

pub fn open_latest_release() -> Result<(), String> {
    app_commands::open_latest_release(&HostShellPort(None), argus_app::public_links::configured())
}

pub fn open_community() -> Result<(), String> {
    app_commands::open_community(&HostShellPort(None), argus_app::public_links::configured())
}

pub fn open_channel() -> Result<(), String> {
    app_commands::open_channel(&HostShellPort(None), argus_app::public_links::configured())
}

pub fn open_upstream_community() -> Result<(), String> {
    app_commands::open_upstream_community(&HostShellPort(None))
}

pub fn open_upstream_channel() -> Result<(), String> {
    app_commands::open_upstream_channel(&HostShellPort(None))
}
