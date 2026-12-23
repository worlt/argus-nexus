<div align="center">

<img src="resources/logo.svg" width="112" height="112" alt="Argus Nexus 标志">

# Argus Nexus

**快速、现代、信息丰富的 Windows 任务管理器**

基于 Argus 0.8.0 的独立衍生项目，由 **worlt** 维护

<a href="https://github.com/worlt/argus-nexus"><img src="https://img.shields.io/badge/%E5%9F%BA%E7%BA%BF-Argus%200.8.0-2676d2" alt="上游基线 Argus 0.8.0"></a>
<a href="https://github.com/worlt/argus-nexus/releases/latest"><img src="https://img.shields.io/github/v/release/worlt/argus-nexus?label=%E6%9C%80%E6%96%B0%E7%89%88%E6%9C%AC&color=2ea44f" alt="Argus Nexus 最新版本"></a>
<a href="docs/guide/hardware-data.md"><img src="https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-Windows%2010%20%2F%2011%20%28x64%20%2F%20ARM64%29-0078D4" alt="支持 Windows 10 和 11，x64 与 ARM64"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF%E8%AF%81-AGPL--3.0--or--later-A42E2B?logo=gnu&logoColor=white" alt="AGPL-3.0-or-later 许可证"></a>

<br>

**简体中文** · [繁體中文](readme/README.zh-TW.md) · [English](readme/README.en.md) · [Español](readme/README.es.md) · [Deutsch](readme/README.de.md) · [日本語](readme/README.ja.md) · [한국어](readme/README.ko.md) · [Français](readme/README.fr.md) · [Русский](readme/README.ru.md)

[Nexus 新增功能](#argus-nexus-新增功能) · [极轻量模式实测](#极轻量模式内存实测) · [Argus 上游](https://github.com/Ray-lea/Argus) · [下载](#下载) · [文档](#文档) · [官网](https://argus-nexus-silk.vercel.app)

</div>

<br>

> Argus Nexus 是基于 Argus 0.8.0 开发的独立项目。下文分别说明 Nexus 新增内容与继承的上游功能。Windows 正式版可从 [GitHub Releases](https://github.com/worlt/argus-nexus/releases/latest) 下载。

## Argus Nexus 新增功能

以下界面图来自 Argus Nexus 隔离测试构建，展示本项目新增的设置入口与托盘面板。

<picture>
  <img src="docs/images/nexus/ultra-lightweight-settings.png" width="100%" alt="Argus Nexus 开发版的启动与后台设置页面，显示极轻量后台模式入口">
</picture>

<p align="center"><sub>Argus Nexus 开发版界面 · 设置 → 启动与后台</sub></p>

<table>
<tr>
<td width="50%" valign="top"><img src="docs/images/guide/tray-panel-light.png" width="300" alt="Argus Nexus 托盘快捷面板，底栏包含极轻量模式开关"></td>
<td width="50%" valign="top"><b>极轻量后台模式</b><br>主窗口隐藏后回收界面资源，同时保留已启用的后台监控。可从设置、托盘快捷面板或系统托盘菜单切换。<br><br><b>Argus 数据导入</b><br>先预览，再选择要导入的设置与界面偏好；来源文件保持不变，并可撤销本次导入。历史记录默认不导入。</td>
</tr>
<tr>
<td width="50%" valign="top"><b>历史快照管理</b><br>导入的历史快照可在应用内只读查看和管理，原始文件保持不变。</td>
<td width="50%" valign="top"><b>Nexus 安装身份与兼容</b><br>安装主程序使用 <code>ArgusNexus.exe</code>。升级时会刷新并保留旧 <code>argus.exe</code> 启动入口，同时兼容既有数据导入和更新设置。</td>
</tr>
<tr>
<td colspan="2" valign="top"><b>文件占用查询增强</b><br>延续 Argus v0.8.0 的拖放查询，新增页面栏锁形入口、Ctrl+L、多种路径输入格式和确认后批量结束。详见<a href="docs/guide/README.md#文件占用">文件占用指南</a>。</td>
</tr>
</table>

### 文件占用路径格式

可单击页面栏的锁形按钮或按 Ctrl+L 打开对话框，也可从“更多操作”进入并输入路径。常见格式如下：

| 格式 | 示例 |
| --- | --- |
| Windows 绝对路径 | `D:\Projects\demo.txt` |
| 资源管理器复制的带引号路径 | `"D:\Projects\demo file.txt"` |
| `file:` 网址 | `file:///D:/Projects/My%20Files/demo.txt` |
| 环境变量 | `%USERPROFILE%\Downloads\demo.zip` |
| 正斜杠 | `D:/Projects/demo.txt` |
| 重复反斜杠 | `D:\\Projects\\demo.txt` |
| UNC 网络路径 | `\\server\share\demo.txt` |

环境变量先展开。最终路径必须是绝对路径，相对路径会被拒绝。

<p align="center"><img src="docs/images/nexus/file-lock-enhancement.png" width="100%" alt="解除文件占用对话框显示路径输入、多个占用进程和全部结束按钮"></p>
<p align="center"><sub>Argus Nexus 隔离测试界面，结果为模拟数据</sub></p>

### 极轻量模式内存实测

以下截图来自同一台 Windows 电脑上的任务管理器。普通模式下两项 Argus Nexus 进程合计约 **101.9 MB**；启用极轻量模式后约 **12.5 MB**，本次测量减少约 **89.4 MB（87.7%）**。

| 普通模式 | 极轻量模式 |
| --- | --- |
| <img src="docs/images/nexus/memory-normal-mode.png" width="100%" alt="Windows 任务管理器显示 Argus Nexus 普通模式进程内存分别为 99.5 MB 和 2.4 MB"> | <img src="docs/images/nexus/memory-ultra-lightweight.png" width="100%" alt="Windows 任务管理器显示 Argus Nexus 极轻量模式进程内存分别为 10.1 MB 和 2.4 MB"> |

这是单台电脑、单次测试的结果，用于展示模式切换前后的差异。实际占用会受硬件、Windows 版本、显卡驱动、开启的监控项目和运行时长影响。比较时应在同一台电脑、相同监控设置下等待读数稳定后测量。极轻量模式会回收主窗口的界面资源，后台监控仍按已启用项目运行。

详见[极轻量模式设置](docs/guide/settings/startup.md)与[来源和许可说明](NOTICE.md)。

## Argus v0.8.0 上游基线

以下功能来自 Argus v0.8.0，属于 Nexus 继承的上游基线，不是 Nexus 新增项目。为避免把上游界面误认为 Nexus，本页不展示原版截图。

- **进程与性能**：查看进程列表、进程树和硬件状态，支持搜索、排序、批量操作与性能监控。
- **历史回溯与文件占用**：查看历史监控记录，并查找占用文件或文件夹的进程。
- **进程规则与连接管理**：调整进程优先级和效率模式，按端口查找网络连接及所属进程。
- **AI 只读访问**：本机 AI 客户端可通过 MCP 查询进程、性能、历史记录、服务与启动项，默认关闭（[使用说明](docs/guide/settings/ai-access.md)）。

## 下载

从 [GitHub Releases](https://github.com/worlt/argus-nexus/releases/latest) 下载最新版。发行包提供 x64 与 ARM64 架构的安装版和免安装版，并附 SHA-256 校验值及应用内更新所需的签名文件。

文件名带 `-setup.exe` 的是安装版，其他 `.exe` 是免安装版。应用内更新会校验发行签名后再安装更新。

## 从源码构建

准备 Rust MSVC 工具链、Node.js、pnpm，以及 Visual Studio Build Tools 的“使用 C++ 的桌面开发”组件。具体版本和配置见[开发指南](docs/development/README.md)。

在仓库根目录的 PowerShell 中运行以下命令。

```powershell
.\start.bat       # 启动开发版本
.\start.bat build # 构建程序
```

支持 Windows 10 22H2 及以上版本，x64 / ARM64 设备，并需要支持 DirectX 11 的图形设备和驱动。详细要求见[硬件与系统支持](docs/guide/hardware-data.md)。

## 文档

| 开始使用 | 参与开发 | 项目信息 |
| --- | --- | --- |
| [快速入门](docs/start/quick-start.md) | [构建与检查](docs/development/README.md) | [来源与修改声明](NOTICE.md) |
| [使用指南](docs/guide/README.md) | [架构文档](docs/architecture/README.md) | [已知问题](docs/known-issues.md) |
| [硬件与系统支持](docs/guide/hardware-data.md) | [设计文档](docs/design/README.md) | [隐私策略](PRIVACY.md) |

<details>
<summary><b>常用快捷键</b></summary>

| 操作 | 按键 |
| --- | --- |
| 切换页面 | <kbd>Ctrl</kbd>+<kbd>1</kbd> 至 <kbd>Ctrl</kbd>+<kbd>9</kbd> |
| 搜索进程 | <kbd>Ctrl</kbd>+<kbd>F</kbd> |
| 显示或隐藏窗口 | <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Esc</kbd> |

</details>

## 上游阅读

本项目基于 [Ray-lea/Argus v0.8.0](https://github.com/Ray-lea/Argus/tree/v0.8.0) 开发，保留上游提交历史、作者署名与许可。

**[阅读原作完整 README](README.argus-v0.8.0.md)** · 本仓库保存的完整原文，保留原作 logo。

<details>
<summary>原作多语言 README 与官网演示</summary>

[简体中文](README.argus-v0.8.0.md) · [繁體中文](readme/README.argus-v0.8.0.zh-TW.md) · [English](readme/README.argus-v0.8.0.en.md) · [Español](readme/README.argus-v0.8.0.es.md) · [Deutsch](readme/README.argus-v0.8.0.de.md) · [日本語](readme/README.argus-v0.8.0.ja.md) · [한국어](readme/README.argus-v0.8.0.ko.md) · [Français](readme/README.argus-v0.8.0.fr.md) · [Русский](readme/README.argus-v0.8.0.ru.md)

以下为上游 Argus 的官网与在线演示。

<a href="https://argustask.com/"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/website/zh-CN-dark.svg"><img src="docs/images/website/zh-CN-light.svg" alt="官网与在线体验"></picture></a>

</details>

<a id="code-signing-policy"></a>

## Nexus 更新包签名

Nexus 的更新安装包和更新说明使用 Ed25519 与 ML-DSA-65 双签名校验。该更新签名机制与 Windows Authenticode 代码签名不同。下方说明仅介绍上游 Argus 的 Authenticode 签名安排。

<details>
<summary>上游代码签名说明</summary>

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

以上签名安排属于上游 Argus。上游 v0.8.0 正式版本使用未签署 Windows Authenticode 的文件，代码签名服务、审批人员和证书不属于 Nexus。上游代码维护与签名审批由 [@Ray-lea](https://github.com/Ray-lea) 负责。

</details>

## 许可与贡献

Argus Nexus 依据 [AGPL-3.0-or-later](LICENSE) 发布。项目来源与版权见 [NOTICE.md](NOTICE.md)，第三方组件许可见 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)。

欢迎按[贡献指南](.github/CONTRIBUTING.md)反馈问题或提交改进。安全问题请按[安全策略](.github/SECURITY.md)私下报告。
