# What is Argus Nexus

Argus Nexus is an independent open-source Windows task manager based on Argus v0.8.0. It retains upstream process, performance, service, startup-app, connection, and history features, and adds an ultra-lightweight background mode, Argus data import, and Nexus update signing. This page explains the project, its features, origins, and scope.

## Goals

Argus Nexus is designed to be fast, modern, and information-rich. It is independently developed from Argus v0.8.0. The project retains upstream process, performance, history, service, startup-app, connection, file-lock, and read-only AI access features. It adds an ultra-lightweight background mode, Argus settings import, history snapshot management, and an independent update and signing trust chain. See the [upstream notice](../../NOTICE.md) for attribution and the scope of inherited work.

The interface uses Mica, follows the Windows accent color and light or dark theme, and renders charts that move continuously with the display refresh rate. The interface is available in nine languages: Simplified Chinese, Traditional Chinese, English, Spanish, German, Japanese, Korean, French, and Russian.

## Main features

The table below lists the main features of Argus Nexus. Features without a Nexus label come from the Argus upstream baseline.

| Feature | Description | Details |
| --- | --- | --- |
| Processes | View by apps, process tree, or flat list with search, sorting, and ending process trees | [Processes](../guide/processes.md) |
| Performance | Per-core CPU usage, clock speed, temperature, and power, plus memory, disk, network, and GPU | [Performance](../guide/performance.md) |
| History | Pick a time range and click any point on the chart to inspect the busiest processes at that moment | [History](../guide/history.md) |
| Services and startup | Start, stop, and delete services, change startup types; enable, disable, or delete startup apps | [Services and startup](../guide/services.md) |
| Connections | Look up connections and owning processes by port, and close connections directly | [Connections](../guide/connections.md) |
| File-lock lookup enhancements | Keeps upstream Argus drag-and-drop lookup and adds Ctrl+L, typed paths, and confirmed batch ending | [File locks](../guide/README.md#file-locks) |
| Process tuning | Set priority, enable efficiency mode, or add rules applied automatically on every launch | [Processes](../guide/processes.md) |
| Tray and monitors | Live CPU usage in the tray icon, plus persistent desktop monitor and taskbar monitor | [Background mode, tray, and shortcuts](../guide/resident-mode.md) |
| Replace Task Manager | Replace Windows Task Manager so Ctrl+Shift+Esc opens Argus Nexus | [Replace Task Manager](../guide/settings/task-manager.md) |
| In-app updates | Stable and Beta channels, background downloads, and built-in release notes | [Installation and updates](install.md) |
| Ultra-lightweight background mode (added by Nexus) | Exits the interface process when the window is hidden, while enabled components continue their background work | [Startup and background](../guide/settings/startup.md#ultra-lightweight-background-mode) |
| Argus data import and history snapshots (added by Nexus) | Preview and import settings and interface preferences, then view imported history snapshots as read-only data | [Settings](../guide/settings.md) |

## How it works

Argus Nexus is written in Rust and collects data directly through Windows NT native APIs and Win32 APIs without using WMI. The interface is rendered with native components built on GPUI Kit.

Argus Nexus can view all processes with standard user permissions. Operations that require administrator permissions can be performed in two ways:

- **Privileged service**: An optional Windows service that performs operations requiring administrator permissions while Argus Nexus runs as a standard user.
- **Run as administrator**: Starts Argus Nexus with administrator permissions.

Both options can be enabled during the welcome guide on first launch or in **Settings → Permissions**. See [Permissions](../guide/settings/permissions.md) for the scope of each mode.

Reading internal CPU sensors (such as per-core temperatures and voltages) requires enabling **Kernel sensors**, which relies on the privileged service and the signed PawnIO driver. See [Hardware data sources and limits](../guide/hardware-data.md) for data sources and limitations.

Settings, history, and diagnostic logs use Nexus's independent data directories. Existing Argus data can be migrated with the import feature. See the [Privacy Policy](../../PRIVACY.md) for network activity and data handling.

## License and name

Argus Nexus is released under the [GNU Affero General Public License v3.0 or later](../../LICENSE) (AGPL-3.0-or-later), with source code hosted at [worlt/argus-nexus](https://github.com/worlt/argus-nexus). The upstream Argus project is maintained at [Ray-lea/Argus](https://github.com/Ray-lea/Argus).
