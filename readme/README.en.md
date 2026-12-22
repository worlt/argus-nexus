<div align="center">

<img src="../resources/logo.svg" width="112" height="112" alt="Argus Nexus logo">

# Argus Nexus

**A fast, modern, information-rich Windows task manager**

An independent project based on Argus 0.8.0, maintained by **worlt**

[简体中文](../README.md) · [繁體中文](README.zh-TW.md) · **English** · [Español](README.es.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Français](README.fr.md) · [Русский](README.ru.md)

[Nexus features](#argus-nexus-features) · [Memory comparison](#memory-test-on-one-pc) · [Argus upstream](https://github.com/Ray-lea/Argus) · [Downloads](#downloads) · [Documentation](#documentation) · [Website](https://argus-nexus-silk.vercel.app)

<a href="https://github.com/worlt/argus-nexus/releases/latest"><img src="https://img.shields.io/github/v/release/worlt/argus-nexus?label=latest%20release&color=2ea44f" alt="Latest Argus Nexus release"></a>
<a href="../docs/guide/hardware-data.md"><img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20(x64%20%2F%20ARM64)-0078D4" alt="Windows 10 and 11, x64 and ARM64"></a>
<a href="../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--or--later-A42E2B?logo=gnu&logoColor=white" alt="AGPL-3.0-or-later license"></a>

</div>

Argus Nexus builds on Argus 0.8.0 and is maintained independently. This page separates Nexus additions from features inherited from upstream Argus.

## Argus Nexus features

### Ultra-lightweight background mode

When the main window is hidden, this mode releases interface resources while keeping enabled background monitoring active. Switch it from **Settings → Startup and background**, the tray quick panel, or the system tray menu.

<p align="center"><img src="../docs/images/nexus/ultra-lightweight-settings.png" width="100%" alt="Argus Nexus Startup and background settings with the ultra-lightweight mode option"></p>

### Memory test on one PC

These Task Manager screenshots were captured on the same Windows PC. The two Argus Nexus processes used about **101.9 MB** combined in normal mode and **12.5 MB** in ultra-lightweight mode, a difference of about **89.4 MB (87.7%)** in this test.

| Normal mode | Ultra-lightweight mode |
| --- | --- |
| <img src="../docs/images/nexus/memory-normal-mode.png" width="100%" alt="Task Manager showing 99.5 MB and 2.4 MB for the two Argus Nexus processes in normal mode"> | <img src="../docs/images/nexus/memory-ultra-lightweight.png" width="100%" alt="Task Manager showing 10.1 MB and 2.4 MB for the two Argus Nexus processes in ultra-lightweight mode"> |

This is a single test on one computer, intended to show the difference between modes. Actual memory use varies with hardware, Windows version, graphics drivers, enabled monitoring, and runtime. For a useful comparison, measure both modes on the same PC with the same monitoring settings after usage has stabilized. Ultra-lightweight mode releases main-window interface resources while enabled background monitoring continues.

### Other Nexus additions

- **Argus data import**: preview and select settings and interface preferences to import. Source files remain unchanged, and the import can be undone. History is not imported by default.
- **History snapshot management**: view and manage imported snapshots in read-only mode while keeping the original files unchanged.
- **Nexus installation identity**: the installed application uses `ArgusNexus.exe` and maintains compatibility with existing `argus.exe` launch entries and update settings.
- **File-lock lookup enhancements**: Argus 0.8.0 already supported dragging files and folders into the window to find processes using them. Nexus adds a page-bar lock button, Ctrl+L, typed paths in common formats, and confirmed batch ending.

### File path formats

The path field accepts these common forms. Environment variables are expanded first, and the resulting path must be absolute.

| Format | Example |
| --- | --- |
| Windows absolute path | `D:\Projects\demo.txt` |
| Explorer path in quotes | `"D:\Projects\demo file.txt"` |
| `file:` URL | `file:///D:/Projects/My%20Files/demo.txt` |
| Environment variable | `%USERPROFILE%\Downloads\demo.zip` |
| Forward slashes | `D:/Projects/demo.txt` |
| Repeated backslashes | `D:\\Projects\\demo.txt` |
| UNC network path | `\\server\share\demo.txt` |

Relative paths are rejected.

## Argus 0.8.0 upstream baseline

These capabilities are inherited from Argus 0.8.0 and are not Nexus-specific additions.

- **Processes and performance**: browse processes, process trees, and hardware readings, with search, sorting, batch actions, and monitoring.
- **History and file locks**: review recorded readings and find processes using files or folders.
- **Process rules and connections**: change process priority or efficiency mode, and find network connections by port.
- **Read-only AI access**: local AI clients can query processes, performance, history, services, and startup items through MCP. It is off by default. See the [guide (in Chinese)](../docs/guide/settings/ai-access.md).

## Downloads

Download the latest release from [GitHub Releases](https://github.com/worlt/argus-nexus/releases/latest). Releases provide x64 and ARM64 installers and portable executables, with SHA-256 checksums and signature files used by in-app updates.

Files ending in `-setup.exe` are installers. Other `.exe` files are portable builds. In-app updates verify release signatures before installing an update.

<a id="code-signing-policy"></a>

### Code signing policy

Nexus update packages and release notes are verified with Ed25519 and ML-DSA-65 signatures. This update-signing mechanism is separate from Windows Authenticode. The code-signing policy described in the [original Argus README](README.argus-v0.8.0.en.md#code-signing-policy) applies to upstream Argus only.

## System requirements

Windows 10 version 22H2 or later, on x64 or ARM64, with a graphics device and driver that support DirectX 11. See [hardware and system support](../docs/guide/hardware-data.md).

## Build from source

The build requires the Rust MSVC toolchain, Node.js, pnpm, and the **Desktop development with C++** workload from Visual Studio Build Tools. See the [development guide](../docs/development/README.md).

Run these commands from PowerShell at the repository root:

```powershell
.\start.bat       # Start the development build
.\start.bat build # Build the application
```

## Documentation

The detailed guides are currently in Chinese. The repository documentation covers setup, hardware support, development, architecture, and known issues.

| Getting started | Project information |
| --- | --- |
| [Quick start](../docs/start/quick-start.md) | [Source and attribution](../NOTICE.md) |
| [User guide](../docs/guide/README.md) | [Known issues](../docs/known-issues.md) |
| [Hardware support](../docs/guide/hardware-data.md) | [Privacy](../PRIVACY.md#english) |

## Upstream project

Argus Nexus is based on [Ray-lea/Argus v0.8.0](https://github.com/Ray-lea/Argus/tree/v0.8.0). Upstream commits, authorship, and license are preserved. See the [original Argus README](README.argus-v0.8.0.en.md) for upstream project information.

## License and contributions

Argus Nexus is licensed under [AGPL-3.0-or-later](../LICENSE). Project attribution and source details are in [NOTICE.md](../NOTICE.md), and third-party licenses are listed in [THIRD-PARTY-NOTICES.txt](../THIRD-PARTY-NOTICES.txt).

Contributions and bug reports are welcome through the [contribution guide](../.github/CONTRIBUTING.md). Report security issues privately according to the [security policy](../.github/SECURITY.md).
