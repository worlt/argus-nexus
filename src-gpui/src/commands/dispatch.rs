//! Carries out a host command: each `AppCommand` goes to the function that
//! does it, and what that returns becomes its `AppReply`. The commands and
//! replies themselves are in `app_command`, which names nothing here.

use crate::app_command::{
    AppCommand, AppReply, BatchItemResult, BatchItemValue, BatchOperation, BatchReply,
    HostActionError,
};
use crate::commands;
use crate::native_runtime::Host;
use crate::settings::Unsaved;
use crate::shell::hotkey::HotkeyChange;

/// A command carried out on the interface thread
/// (`AppCommand::is_main_thread`), with the save it leaves to do off it.
pub enum OnMain {
    /// Carried out.
    Done(Result<AppReply, HostActionError>),
    /// Answered, with the change in effect; [`commands::save_change`]
    /// saves it.
    Saving {
        reply: Result<AppReply, HostActionError>,
        unsaved: Unsaved,
        command: &'static str,
    },
    /// The hotkey, registered and changed in memory: answered once
    /// `unsaved` is saved and [`commands::finish_hotkey`] has completed it.
    Hotkey(HotkeyChange),
}

/// Carries out a command on the interface thread, leaving what writes the
/// settings to do off it.
pub fn execute_on_main(host: &Host, command: AppCommand) -> OnMain {
    if host.test_mode() && test_forbidden(&command) {
        return OnMain::Done(Err(test_mode_error()));
    }
    match command {
        AppCommand::SetLanguage { language } => {
            let (view, unsaved) = commands::set_language(host, language);
            OnMain::Saving {
                reply: Ok(AppReply::Settings(view)),
                unsaved,
                command: "set_language",
            }
        }
        AppCommand::SetTheme { theme } => {
            let (view, unsaved) = commands::set_theme(host, theme);
            OnMain::Saving {
                reply: Ok(AppReply::Settings(view)),
                unsaved,
                command: "set_theme",
            }
        }
        AppCommand::SetHotkey { hotkey } => match commands::set_hotkey(host, hotkey) {
            Ok(change) => OnMain::Hotkey(change),
            Err(error) => OnMain::Done(Err(error.into())),
        },
        AppCommand::SetHotkeyEnabled { enabled } => {
            match commands::set_hotkey_enabled(host, enabled) {
                Ok(change) => OnMain::Hotkey(change),
                Err(error) => OnMain::Done(Err(error.into())),
            }
        }
        command => OnMain::Done(execute(host, command)),
    }
}

impl OnMain {
    /// Completes the command on this thread, saves included, for callers
    /// that are not the interface thread.
    fn complete(self, host: &Host) -> Result<AppReply, HostActionError> {
        match self {
            OnMain::Done(reply) => reply,
            OnMain::Saving { reply, unsaved, .. } => {
                host.settings().save(&unsaved).map_err(|error| {
                    HostActionError::Message(argus_core::os_message::io_error(&error))
                })?;
                reply
            }
            OnMain::Hotkey(change) => {
                let saved = host.settings().save(&change.unsaved);
                let (result, undo) = commands::finish_hotkey(host, change.finish, saved);
                if let Some(undo) = undo {
                    // A failure is logged where the file is written.
                    let _ = host.settings().save(&undo);
                }
                Ok(AppReply::Settings(result?))
            }
        }
    }
}

pub fn execute(host: &Host, command: AppCommand) -> Result<AppReply, HostActionError> {
    if host.test_mode() && test_forbidden(&command) {
        return Err(test_mode_error());
    }
    let app = host.app();
    let dir = host.history_dir();
    match command {
        command @ (AppCommand::SetLanguage { .. }
        | AppCommand::SetTheme { .. }
        | AppCommand::SetHotkey { .. }
        | AppCommand::SetHotkeyEnabled { .. }) => execute_on_main(host, command).complete(host),
        AppCommand::DesktopShell => Ok(AppReply::DesktopShell(commands::desktop_shell())),
        AppCommand::RestartExplorer { pid, create_time } => {
            commands::restart_explorer(pid, create_time)?;
            Ok(AppReply::Unit)
        }
        AppCommand::RunTask(options) => {
            commands::run_task(host, options)?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenUserAccounts => {
            commands::open_user_accounts(host)?;
            Ok(AppReply::Unit)
        }
        AppCommand::SignOutUser {
            user,
            domain,
            sessions,
        } => {
            commands::sign_out_user(app, user, domain, sessions)?;
            Ok(AppReply::Unit)
        }
        AppCommand::TaskManagerStatus => {
            Ok(AppReply::TaskManagerStatus(commands::task_manager_status()?))
        }
        AppCommand::OpenNativeTaskManager => {
            commands::open_native_task_manager()?;
            Ok(AppReply::Unit)
        }
        AppCommand::ManageTaskManager { action } => Ok(AppReply::TaskManagerStatus(
            commands::manage_task_manager(action)?,
        )),
        AppCommand::TaskManagerReady => {
            commands::task_manager_ready(host);
            Ok(AppReply::Unit)
        }
        AppCommand::SetInterval { ms } => {
            commands::set_interval(app, ms);
            Ok(AppReply::Unit)
        }
        AppCommand::SetPaused { paused } => {
            commands::set_paused(app, paused);
            Ok(AppReply::Unit)
        }
        AppCommand::ProcessDetails { pid, path } => Ok(AppReply::ProcessDetails(
            commands::process_details(pid, path),
        )),
        AppCommand::DiskDetails { index } => Ok(AppReply::DiskDetails(Box::new(
            commands::disk_details(index),
        ))),
        AppCommand::KillProcess {
            pid,
            create_time,
            force,
        } => {
            commands::kill_process(app, pid, create_time, force)?;
            Ok(AppReply::Unit)
        }
        AppCommand::CreateDump { pid, create_time } => Ok(AppReply::Text(commands::create_dump(
            app,
            pid,
            create_time,
        )?)),
        AppCommand::RegisteredDebugger => {
            Ok(AppReply::OptionalText(commands::registered_debugger()))
        }
        AppCommand::DebugProcess { pid, create_time } => {
            commands::debug_process(app, pid, create_time)?;
            Ok(AppReply::Unit)
        }
        AppCommand::ControlProcessWindow {
            pid,
            create_time,
            window,
            action,
        } => {
            commands::control_process_window(app, pid, create_time, window, action)?;
            Ok(AppReply::Unit)
        }
        AppCommand::RevealInExplorer { path } => {
            commands::reveal_in_explorer(path)?;
            Ok(AppReply::Unit)
        }
        AppCommand::GetSettings => Ok(AppReply::Settings(commands::get_settings(host))),
        AppCommand::PrivilegedServiceStatus => Ok(AppReply::PrivilegedServiceStatus(
            commands::privileged_service_status()?,
        )),
        AppCommand::ManagePrivilegedService { action } => Ok(AppReply::PrivilegedServiceStatus(
            commands::manage_privileged_service(app, action)?,
        )),
        AppCommand::AdministratorStatus => Ok(AppReply::AdministratorStatus(
            commands::administrator_status(host),
        )),
        AppCommand::SetAdministratorMode {
            enabled,
            defer,
            repair,
        } => Ok(AppReply::AdministratorStatus(
            commands::set_administrator_mode(host, enabled, defer, repair)?,
        )),
        AppCommand::ApplyAdministratorMode => {
            commands::apply_administrator_mode(host)?;
            Ok(AppReply::Unit)
        }
        AppCommand::CompleteOnboarding { version } => Ok(AppReply::Settings(
            commands::complete_onboarding(host, version)?,
        )),
        AppCommand::SetWhatsNew { enabled } => {
            Ok(AppReply::Settings(commands::set_whats_new(host, enabled)?))
        }
        AppCommand::SetUpdateNotify { enabled } => Ok(AppReply::Settings(
            commands::set_update_notify(host, enabled)?,
        )),
        AppCommand::SetHardwareAcceleration { enabled } => Ok(AppReply::Settings(
            commands::set_hardware_acceleration(host, enabled)?,
        )),
        AppCommand::SetGraphicsAdapter { adapter } => Ok(AppReply::Settings(
            commands::set_graphics_adapter(host, adapter)?,
        )),
        AppCommand::NoteVersionSeen => Ok(AppReply::Settings(commands::note_version_seen(host)?)),
        AppCommand::SetCloseToTray { enabled } => Ok(AppReply::Settings(
            commands::set_close_to_tray(host, enabled)?,
        )),
        AppCommand::SetUltraLightweight { enabled } => Ok(AppReply::Settings(
            commands::set_ultra_lightweight(host, enabled)?,
        )),
        AppCommand::SetAiAccess { enabled } => {
            Ok(AppReply::Settings(commands::set_ai_access(host, enabled)?))
        }
        AppCommand::AiAccessStatus => {
            Ok(AppReply::AiAccessStatus(commands::ai_access_status(host)))
        }
        AppCommand::SetTray { icon, card, menu } => Ok(AppReply::Settings(commands::set_tray(
            host, icon, card, menu,
        )?)),
        AppCommand::SetDesktopMonitor(patch) => Ok(AppReply::Settings(
            commands::set_desktop_monitor(host, patch)?,
        )),
        AppCommand::SetTaskbarMonitor(patch) => Ok(AppReply::Settings(
            commands::set_taskbar_monitor(host, patch)?,
        )),
        AppCommand::SetThresholds(patch) => {
            Ok(AppReply::Settings(commands::set_thresholds(host, patch)?))
        }
        AppCommand::SetBackgroundIntervals { minimized, tray } => Ok(AppReply::Settings(
            commands::set_background_intervals(host, minimized, tray)?,
        )),
        AppCommand::SuspendHotkey => {
            commands::suspend_hotkey(host);
            Ok(AppReply::Unit)
        }
        AppCommand::ResumeHotkey => Ok(AppReply::Settings(commands::resume_hotkey(host))),
        AppCommand::SetAutostart { enabled } => {
            Ok(AppReply::Settings(commands::set_autostart(host, enabled)?))
        }
        AppCommand::SetRules { rules } => Ok(AppReply::Settings(commands::set_rules(host, rules)?)),
        AppCommand::RuleStats => Ok(AppReply::RuleStats(commands::rule_stats(app))),
        AppCommand::HistoryRange => Ok(AppReply::HistoryRange(commands::history_range(dir))),
        AppCommand::HistoryPoints {
            from,
            to,
            bucket,
            origin,
            keys,
        } => Ok(AppReply::Series(commands::history_points(
            dir, from, to, bucket, origin, keys,
        ))),
        AppCommand::HistoryEvents { from, to } => Ok(AppReply::HistoryEvents(
            commands::history_events(dir, from, to)?,
        )),
        AppCommand::HistoryChannels { from, to } => Ok(AppReply::HistoryChannels(
            commands::history_channels(dir, from, to),
        )),
        AppCommand::HistoryFrame { ts } => {
            Ok(AppReply::HistoryFrame(commands::history_frame(dir, ts)))
        }
        AppCommand::HistoryTable {
            from,
            to,
            trend,
            points,
        } => Ok(AppReply::HistoryTable(commands::history_table(
            dir, from, to, trend, points,
        )?)),
        AppCommand::HistoryUsage => Ok(AppReply::HistoryUsage(commands::history_usage(host))),
        AppCommand::WatchProcess { action } => Ok(AppReply::WatchProcess(commands::watch_process(
            host, action,
        )?)),
        AppCommand::WatchPoints {
            pid,
            create_time,
            from,
            to,
            bucket,
            origin,
            keys,
        } => Ok(AppReply::Series(commands::watch_points(
            dir,
            pid,
            create_time,
            from,
            to,
            bucket,
            origin,
            keys,
        )?)),
        AppCommand::SetHistoryEnabled { enabled } => Ok(AppReply::Settings(
            commands::set_history_enabled(host, enabled)?,
        )),
        AppCommand::SetHistoryOptions { options } => Ok(AppReply::Settings(
            commands::set_history_options(host, options)?,
        )),
        AppCommand::HistoryMove { dir, move_records } => Ok(AppReply::Settings(
            commands::history_move(host, dir, move_records)?,
        )),
        AppCommand::HistoryResetDir { move_records } => Ok(AppReply::Settings(
            commands::history_reset_dir(host, move_records)?,
        )),
        AppCommand::HistoryOpenDir => {
            commands::history_open_dir(host).map_err(super::history::history_error_message)?;
            Ok(AppReply::Unit)
        }
        AppCommand::SetKernelSensors { enabled } => Ok(AppReply::Settings(
            commands::set_kernel_sensors(host, enabled)?,
        )),
        AppCommand::ClearHistory => {
            commands::clear_history(host)?;
            Ok(AppReply::Unit)
        }
        AppCommand::Quit => {
            commands::quit(host);
            Ok(AppReply::Unit)
        }
        AppCommand::UpdateStatus => Ok(AppReply::UpdateStatus(commands::update_status(host))),
        AppCommand::CheckUpdate => Ok(AppReply::UpdateStatus(commands::check_update(host))),
        AppCommand::InstallUpdate => {
            commands::install_update(host)?;
            Ok(AppReply::Unit)
        }
        AppCommand::SetUpdateSettings {
            check,
            channel,
            route,
            proxy,
        } => Ok(AppReply::Settings(commands::set_update_settings(
            host, check, channel, route, proxy,
        )?)),
        AppCommand::OpenReleasePage { version } => {
            commands::open_release_page(version)?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenSensorDriverPage => {
            commands::open_sensor_driver_page()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenHomepage => {
            commands::open_homepage()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenRepository => {
            commands::open_repository()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenUpstreamRepository => {
            commands::open_upstream_repository()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenDownloadPage => {
            commands::open_download_page()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenProjectPage { page } => {
            commands::open_project_page(page)?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenLatestRelease => {
            commands::open_latest_release()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenCommunity => {
            commands::open_community()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenChannel => {
            commands::open_channel()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenUpstreamCommunity => {
            commands::open_upstream_community()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenUpstreamChannel => {
            commands::open_upstream_channel()?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenLogDir => {
            commands::open_log_dir(host)?;
            Ok(AppReply::Unit)
        }
        AppCommand::ListServices => Ok(AppReply::Services(commands::list_services(app)?)),
        AppCommand::ControlService { name, action } => {
            commands::control_service(app, name, action)?;
            Ok(AppReply::Unit)
        }
        AppCommand::SetServiceStartType { name, start_type } => {
            commands::set_service_start_type(app, name, start_type)?;
            Ok(AppReply::Unit)
        }
        AppCommand::DeleteService { name } => Ok(AppReply::ServiceDeletion(
            commands::delete_service(app, name)?,
        )),
        AppCommand::SetServiceStartTypeRegistry { name, start_type } => {
            commands::set_service_start_type_registry(app, name, start_type)?;
            Ok(AppReply::Unit)
        }
        AppCommand::OpenServicesConsole => {
            commands::open_services_console()?;
            Ok(AppReply::Unit)
        }
        AppCommand::ListStartup => Ok(AppReply::Startup(commands::list_startup(app))),
        AppCommand::SetStartupEnabled { id, enabled } => {
            commands::set_startup_enabled(id, enabled)?;
            Ok(AppReply::Unit)
        }
        AppCommand::DeleteStartupItem { id } => {
            commands::delete_startup_item(id)?;
            Ok(AppReply::Unit)
        }
        AppCommand::ListConnections => Ok(AppReply::Connections(commands::list_connections())),
        AppCommand::CloseConnection {
            local_address,
            local_port,
            remote_address,
            remote_port,
        } => {
            commands::close_connection(
                app,
                local_address,
                local_port,
                remote_address,
                remote_port,
            )?;
            Ok(AppReply::Unit)
        }
        AppCommand::FindLockers { paths } => {
            Ok(AppReply::LockReport(commands::find_lockers(paths)?))
        }
        AppCommand::PickPath { folder, task } => Ok(AppReply::OptionalText(commands::pick_path(
            host, folder, task,
        ))),
        AppCommand::PreviewSettingsImport { source_dir } => Ok(AppReply::SettingsImportPreview(
            commands::preview_settings_import(host, &source_dir)?,
        )),
        AppCommand::CommitSettingsImport {
            source_dir,
            settings_preview,
            settings_selection,
            preferences_preview,
            preferences_selection,
        } => Ok(AppReply::SettingsImportCommit(
            commands::commit_settings_import(
                host,
                &source_dir,
                settings_preview,
                settings_selection,
                preferences_preview,
                preferences_selection,
            )?,
        )),
        AppCommand::UndoSettingsImport { unit, tx_id } => Ok(AppReply::SettingsImportUndo(
            commands::undo_settings_import(host, unit, &tx_id)?,
        )),
        AppCommand::ListHistorySnapshots => Ok(AppReply::HistorySnapshots(
            commands::list_history_snapshots(host)?,
        )),
        AppCommand::ImportHistorySnapshot { source_dir } => Ok(AppReply::HistorySnapshotImported(
            commands::import_history_snapshot(host, &source_dir)?,
        )),
        AppCommand::RemoveHistorySnapshot { tx_id } => Ok(AppReply::HistorySnapshots(
            commands::remove_history_snapshot(host, &tx_id)?,
        )),
        AppCommand::SnapshotHistoryRange { tx_id } => Ok(AppReply::HistoryRange(
            commands::snapshot_history_range(host, &tx_id)?,
        )),
        AppCommand::SnapshotHistoryPoints {
            tx_id,
            from,
            to,
            bucket,
            origin,
            keys,
        } => Ok(AppReply::Series(commands::snapshot_history_points(
            host, &tx_id, from, to, bucket, origin, keys,
        )?)),
        AppCommand::SnapshotHistoryChannels { tx_id, from, to } => Ok(AppReply::HistoryChannels(
            commands::snapshot_history_channels(host, &tx_id, from, to)?,
        )),
        AppCommand::SnapshotHistoryFrame { tx_id, ts } => Ok(AppReply::HistoryFrame(
            commands::snapshot_history_frame(host, &tx_id, ts)?,
        )),
        AppCommand::SnapshotHistoryTable {
            tx_id,
            from,
            to,
            trend,
            points,
        } => Ok(AppReply::HistoryTable(commands::snapshot_history_table(
            host, &tx_id, from, to, trend, points,
        )?)),
        AppCommand::ProcessBatch(batch) => {
            let command_name = batch.operation.command_name().to_owned();
            let results = batch
                .targets
                .into_iter()
                .map(|target| {
                    let result = match &batch.operation {
                        BatchOperation::KillProcess { force } => {
                            commands::kill_process(app, target.pid, target.create_time, *force)
                                .map(|()| BatchItemValue::Done)
                        }
                        BatchOperation::KillProcessTree => {
                            commands::kill_process_tree(app, target.pid, target.create_time)
                                .map(BatchItemValue::TreeKill)
                        }
                        BatchOperation::SetPriority(priority) => {
                            commands::set_priority(app, target.pid, target.create_time, *priority)
                                .map(BatchItemValue::Priority)
                        }
                        BatchOperation::SetEfficiencyMode(on) => {
                            commands::set_efficiency_mode(app, target.pid, target.create_time, *on)
                                .map(|()| BatchItemValue::Done)
                        }
                        BatchOperation::SetIoPriority(priority) => commands::set_io_priority(
                            app,
                            target.pid,
                            target.create_time,
                            *priority,
                        )
                        .map(|()| BatchItemValue::Done),
                        BatchOperation::SetMemoryPriority(priority) => {
                            commands::set_memory_priority(
                                app,
                                target.pid,
                                target.create_time,
                                *priority,
                            )
                            .map(|()| BatchItemValue::Done)
                        }
                        BatchOperation::SetSuspended(suspend) => {
                            commands::set_suspended(app, target.pid, target.create_time, *suspend)
                                .map(|()| BatchItemValue::Done)
                        }
                    };
                    BatchItemResult {
                        pid: target.pid,
                        result,
                    }
                })
                .collect();
            Ok(AppReply::Batch(BatchReply {
                kind: batch.kind,
                command: command_name,
                name: batch.name,
                priority: batch.priority,
                on: batch.on,
                picked: batch.picked,
                results,
            }))
        }
    }
}

fn test_forbidden(command: &AppCommand) -> bool {
    matches!(
        command,
        AppCommand::RestartExplorer { .. }
            | AppCommand::RunTask(_)
            | AppCommand::OpenUserAccounts
            | AppCommand::SignOutUser { .. }
            | AppCommand::TaskManagerStatus
            | AppCommand::OpenNativeTaskManager
            | AppCommand::ManageTaskManager { .. }
            | AppCommand::TaskManagerReady
            | AppCommand::KillProcess { .. }
            | AppCommand::CreateDump { .. }
            | AppCommand::RegisteredDebugger
            | AppCommand::DebugProcess { .. }
            | AppCommand::ControlProcessWindow { .. }
            | AppCommand::PrivilegedServiceStatus
            | AppCommand::ManagePrivilegedService { .. }
            | AppCommand::AdministratorStatus
            | AppCommand::SetAdministratorMode { .. }
            | AppCommand::ApplyAdministratorMode
            | AppCommand::SetHotkey { .. }
            | AppCommand::SetHotkeyEnabled { .. }
            | AppCommand::SuspendHotkey
            | AppCommand::ResumeHotkey
            | AppCommand::SetAutostart { .. }
            | AppCommand::SetKernelSensors { .. }
            | AppCommand::ListServices
            | AppCommand::ControlService { .. }
            | AppCommand::SetServiceStartType { .. }
            | AppCommand::DeleteService { .. }
            | AppCommand::SetServiceStartTypeRegistry { .. }
            | AppCommand::OpenServicesConsole
            | AppCommand::ListStartup
            | AppCommand::SetStartupEnabled { .. }
            | AppCommand::DeleteStartupItem { .. }
            | AppCommand::HistoryMove { .. }
            | AppCommand::HistoryResetDir { .. }
            | AppCommand::HistoryOpenDir
            | AppCommand::RevealInExplorer { .. }
            | AppCommand::PickPath { .. }
            | AppCommand::SetAiAccess { .. }
            | AppCommand::CheckUpdate
            | AppCommand::InstallUpdate
            | AppCommand::SetUpdateSettings { .. }
            | AppCommand::OpenSensorDriverPage
            | AppCommand::OpenReleasePage { .. }
            | AppCommand::OpenHomepage
            | AppCommand::OpenRepository
            | AppCommand::OpenUpstreamRepository
            | AppCommand::OpenDownloadPage
            | AppCommand::OpenProjectPage { .. }
            | AppCommand::OpenLatestRelease
            | AppCommand::OpenCommunity
            | AppCommand::OpenChannel
            | AppCommand::OpenUpstreamCommunity
            | AppCommand::OpenUpstreamChannel
            | AppCommand::OpenLogDir
            | AppCommand::CloseConnection { .. }
            | AppCommand::ProcessBatch(_)
            | AppCommand::ClearHistory
    )
}

fn test_mode_error() -> HostActionError {
    HostActionError::Action(argus_core::actions::ActionError::Refused)
}

#[cfg(test)]
mod tests {
    use super::{OnMain, execute, execute_on_main, test_forbidden};
    use crate::{app_command::AppCommand, native_runtime::Host};

    #[test]
    fn test_mode_blocks_system_changes_before_both_dispatch_paths() {
        let root = tempfile::tempdir().unwrap();
        let identifier = format!("{}.test.dispatch", argus_app::config::identifier());
        let host = Host::for_test(identifier, root.path());
        for command in [
            AppCommand::SetAutostart { enabled: true },
            AppCommand::SetKernelSensors { enabled: true },
            AppCommand::SetAiAccess { enabled: true },
            AppCommand::ApplyAdministratorMode,
            AppCommand::ManageTaskManager {
                action: argus_service::taskmgr::ManageTaskmgrAction::Enable,
            },
            AppCommand::KillProcess {
                pid: 1,
                create_time: 1,
                force: true,
            },
            AppCommand::CloseConnection {
                local_address: "127.0.0.1".into(),
                local_port: 1,
                remote_address: "127.0.0.1".into(),
                remote_port: 2,
            },
            AppCommand::HistoryMove {
                dir: r"C:\fixture\source".into(),
                move_records: true,
            },
            AppCommand::OpenServicesConsole,
        ] {
            assert!(test_forbidden(&command));
            assert!(execute(&host, command).is_err());
        }

        let result = execute_on_main(
            &host,
            AppCommand::SetHotkey {
                hotkey: "Ctrl+Alt+KeyK".into(),
            },
        );
        assert!(matches!(result, OnMain::Done(Err(_))));
    }

    #[test]
    fn test_mode_keeps_local_controls_and_process_exit_available() {
        assert!(!test_forbidden(&AppCommand::SetPaused { paused: true }));
        assert!(!test_forbidden(&AppCommand::Quit));
    }
}
