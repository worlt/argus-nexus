# Install and update

This page explains the system requirements for Argus Nexus, the differences between the installed and portable editions, how to download, install, update, and uninstall the app, and where its data is stored.

## System requirements

Argus Nexus requires the following operating system and graphics support:

- Operating system: Windows 10 version 22H2 (build 19045) or later, including Windows 11. Both x64 and ARM64 are supported.
- Graphics: a graphics device and driver that support DirectX 11.

For feature and permission differences between Windows versions, see [Windows compatibility](../guide/hardware-data.md#system-compatibility).

## Choose an edition

Each release includes an installed and a portable edition for x64 and ARM64:

| Edition | Files | Features |
| --- | --- | --- |
| Installed (recommended) | `Argus.Nexus_<version>_x64-setup.exe`, `Argus.Nexus_<version>_arm64-setup.exe` | Installs for all users under Program Files and supports in-app updates |
| Portable | `Argus.Nexus_<version>_x64.exe`, `Argus.Nexus_<version>_arm64.exe` | A single executable that runs directly |

Both editions use the same settings and history data. Switching from the portable to the installed edition does not require setup again. The portable edition does not include:

- In-app updates
- Start menu shortcuts or an uninstall entry
- Automatic updates to the privileged service and Task Manager replacement components

> [!WARNING]
> Installing the privileged service from a portable edition in a folder writable by a standard user can allow the program to be replaced before elevation. Use the installed edition when you need the privileged service. See [Risks of the portable version](../guide/settings/permissions.md#risks-of-the-portable-version).

## Download and verify

Download the latest stable release or an earlier release from [Argus Nexus on GitHub Releases](https://github.com/worlt/argus-nexus/releases). Each release includes `SHA256SUMS.txt`, which lists the SHA-256 hash for every release file.

In PowerShell, run the command for the x64 or ARM64 installer you downloaded and compare its output with the matching value in `SHA256SUMS.txt`:

```powershell tab="x64"
Get-FileHash .\Argus.Nexus_<version>_x64-setup.exe -Algorithm SHA256
```

```powershell tab="ARM64"
Get-FileHash .\Argus.Nexus_<version>_arm64-setup.exe -Algorithm SHA256
```

## Install

Installing or upgrading requires administrator approval:

1. Run the installer and approve the Windows administrator prompt.
2. Confirm the installation location and select **Install now**.
3. When setup finishes, select **Launch Argus Nexus**, or open it later from the Start menu.

If an older version is installed, setup shows the current and target versions and offers **Upgrade now**. It installs over the existing version without uninstalling it first. You must uninstall a newer version before installing an older one.

For a new installation, setup explains when the selected location is not on a fixed local drive or has unsafe folder permissions. You can continue or choose another location. See [Install location permissions](../development/release.md#install-location-permissions) for the checks.

## Update

The installed edition can update itself:

- Automatic checks run about one minute after startup and then once a day. You can also check manually in **Settings → Updates**.
- The update channels are Stable and Beta. When the download route is **Automatic**, Argus Nexus tries GitHub and available acceleration proxies according to its configuration.
- Installers and update metadata are signature-checked. An installer that fails verification is not installed.

For update settings and download routes, see [Updates](../guide/settings/updates.md). For data handling when upgrading from a 0.x release, see [Upgrading from older versions and data](../guide/settings/updates.md#upgrading-from-older-versions-and-data).

The portable edition cannot update itself. Download the new version from [Argus Nexus on GitHub Releases](https://github.com/worlt/argus-nexus/releases) and replace the existing executable.

## Uninstall

Uninstall the installed edition from the Windows app list. The confirmation page lets you choose whether to remove app data as well.

> [!CAUTION]
> Removed app data cannot be recovered. Back up the history folder first if you need to keep its records.

1. In Windows 11, open **Settings → Apps → Installed apps**. In Windows 10, open **Settings → Apps → Apps & features**. Find Argus Nexus and select **Uninstall**.
2. Choose whether to remove app data on the confirmation page, then confirm.

If the privileged service is installed, the uninstaller also asks whether to remove it. When removing the service, setup first restores Windows Task Manager.

The portable edition has no uninstall entry. Delete its executable to remove it. Settings and history remain in the locations below and can be deleted manually.

## Data locations

The installed and portable editions use the same folders:

| Data | Location |
| --- | --- |
| Settings and interface preferences | `%APPDATA%\dev.worlt.argusnexus` |
| History | `%LOCALAPPDATA%\dev.worlt.argusnexus\history`; this location can be changed in Settings |
| Diagnostic logs | `%LOCALAPPDATA%\dev.worlt.argusnexus\logs\diagnostics` |

Open the log folder from the **About** page. Include relevant logs when reporting a problem.
