<div align="center">

<img src="resources/logo.svg" width="112" height="112" alt="Argus Nexus 标志">

# Argus Nexus

**快速、现代、信息丰富的 Windows 任务管理器**

基于 Argus 0.8.0 的独立衍生项目，由 **worlt** 维护

<a href="https://github.com/worlt/argus-nexus"><img src="https://img.shields.io/badge/%E5%9F%BA%E7%BA%BF-Argus%200.8.0-2676d2" alt="上游基线 Argus 0.8.0"></a>
<a href="#上游阅读"><img src="https://img.shields.io/badge/%E5%8F%91%E8%A1%8C%E7%8A%B6%E6%80%81-%E5%BC%80%E5%8F%91%E4%B8%AD-e67e22" alt="发行状态：开发中"></a>
<a href="docs/guide/hardware-data.md"><img src="https://img.shields.io/badge/%E5%B9%B3%E5%8F%B0-Windows%2010%20%2F%2011%20%28x64%20%2F%20ARM64%29-0078D4" alt="支持 Windows 10 和 11，x64 与 ARM64"></a>
<a href="LICENSE"><img src="https://img.shields.io/badge/%E8%AE%B8%E5%8F%AF%E8%AF%81-AGPL--3.0--or--later-A42E2B?logo=gnu&logoColor=white" alt="AGPL-3.0-or-later 许可证"></a>

<br>

**简体中文** · [繁體中文](readme/README.zh-TW.md) · [English](readme/README.en.md) · [Español](readme/README.es.md) · [Deutsch](readme/README.de.md) · [日本語](readme/README.ja.md) · [한국어](readme/README.ko.md) · [Français](readme/README.fr.md) · [Русский](readme/README.ru.md)

[功能预览](#功能预览) · [从源码构建](#从源码构建) · [文档](#文档) · [上游阅读](#上游阅读) · [反馈与贡献](.github/CONTRIBUTING.md)

</div>

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/screenshot-dark.png">
  <img src="docs/images/screenshot-light.png" width="100%" alt="上游 Argus 0.8.0 进程页预览，展示应用列表与 CPU、内存、磁盘和网络读数">
</picture>

<p align="center"><sub>Argus 0.8.0 上游界面预览 · 支持浅色与深色主题</sub></p>

> **开发中** · Nexus 尚无正式发行版或自动更新渠道。当前提供未签名的 Windows 测试包，下载方式见下文。以下预览展示继承自 Argus 0.8.0 的基线能力。

## 功能预览

进程管理、硬件监控与历史回溯，集中在一个原生窗口中。

**极轻量后台模式**可减少主窗口隐藏后的界面资源占用，同时保留后台监控。可在**设置 → 启动与后台**、托盘快捷面板或系统托盘菜单中切换，详见[启动与后台](docs/guide/settings/startup.md)。

<table>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/features/processes-zh-CN-dark.svg"><img src="docs/images/features/processes-zh-CN-light.svg" width="390" alt="进程页从按应用视图切换到进程树，再搜索 code，筛选出 Visual Studio Code 及其子进程"></picture><br><b>进程</b>：按应用、进程树或列表查看，支持搜索、排序与结束进程树。可多选进程并批量结束或调整优先级。</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/features/performance-zh-CN-dark.svg"><img src="docs/images/features/performance-zh-CN-light.svg" width="390" alt="性能页显示 CPU 利用率、速度、温度与功耗，以及每个性能核与能效核的曲线"></picture><br><b>性能</b>：CPU 每核心、频率、温度与功耗，以及内存、磁盘、网络与 GPU</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/features/history-zh-CN-dark.svg"><img src="docs/images/features/history-zh-CN-light.svg" width="390" alt="在历史页的时间范围列表中选择 3 天，再先后单击曲线上的两个时段，下方列出各时段最忙的进程"></picture><br><b>历史回溯</b>：选择时间范围后单击曲线上的任意时刻，查看当时最忙的进程</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/features/files-zh-CN-dark.svg"><img src="docs/images/features/files-zh-CN-light.svg" width="390" alt="将表格文件拖入窗口后，对话框列出占用它的 Excel 与资源管理器，并结束其中一个进程"></picture><br><b>文件占用</b>：将文件或文件夹拖入窗口，列出占用它的进程</td>
</tr>
<tr>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/features/rules-zh-CN-dark.svg"><img src="docs/images/features/rules-zh-CN-light.svg" width="390" alt="右键单击 HandBrake，将优先级设为低，再开启效率模式"></picture><br><b>右键调整</b>：设置优先级、开启效率模式，或添加规则在每次启动时应用</td>
<td width="50%" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/features/ports-zh-CN-dark.svg"><img src="docs/images/features/ports-zh-CN-light.svg" width="390" alt="在连接页搜索 8080，找到监听该端口与连接该端口的进程，并断开连接"></picture><br><b>连接与端口</b>：按端口查找连接及所属进程，可直接断开</td>
</tr>
<tr>
<td colspan="2" valign="top"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/features/ai-zh-CN-dark.svg"><img src="docs/images/features/ai-zh-CN-light.svg" width="806" alt="AI 客户端询问昨天下午电脑为何变卡，经 MCP 调用 Argus 的两个工具后作答；旁边的 Argus 历史页标出 15:05–15:20，并列出这段时间最忙的进程"></picture><br><b>AI 访问</b>：本机的 AI 客户端可通过 MCP 只读查询进程、性能、历史记录、服务与启动项，默认关闭（<a href="docs/guide/settings/ai-access.md">使用说明</a>）</td>
</tr>
</table>

## 下载试用版

目前可下载 x64 与 ARM64 的未签名测试包，每个制品均包含安装版和免安装单文件。它们由 Windows runner 构建并通过安装、卸载及文件名迁移冒烟检查，不属于正式发行版。

| 架构 | 下载与验证记录 |
| --- | --- |
| x64 | [Package run 50231044238](https://github.com/worlt/argus-nexus/actions/runs/50231044238) |
| ARM64 | [Package run 50234624466](https://github.com/worlt/argus-nexus/actions/runs/50234624466) |

打开对应页面后，在 **Artifacts** 区下载压缩包。文件名带 `-setup.exe` 的是安装版，其他 `.exe` 是免安装版。当前制品基于提交 `1a3673a`，保留至 **2027 年 1 月 1 日**；GitHub 之后会自动删除。测试包不包含当前工作区尚未提交的改动。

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

[简体中文](README.argus-v0.8.0.md) · [繁體中文](readme/README.zh-TW.md) · [English](readme/README.en.md) · [Español](readme/README.es.md) · [Deutsch](readme/README.de.md) · [日本語](readme/README.ja.md) · [한국어](readme/README.ko.md) · [Français](readme/README.fr.md) · [Русский](readme/README.ru.md)

以下为上游 Argus 的官网与在线演示。

<a href="https://argustask.com/"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/website/zh-CN-dark.svg"><img src="docs/images/website/zh-CN-light.svg" alt="官网与在线体验"></picture></a>

</details>

<a id="code-signing-policy"></a>

<details>
<summary>上游代码签名说明</summary>

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

以上签名安排属于上游 Argus。上游 v0.8.0 正式版本使用未签署 Windows Authenticode 的文件，代码签名服务、审批人员和证书不属于 Nexus。上游代码维护与签名审批由 [@Ray-lea](https://github.com/Ray-lea) 负责。

</details>

## 许可与贡献

Argus Nexus 依据 [AGPL-3.0-or-later](LICENSE) 发布。项目来源与版权见 [NOTICE.md](NOTICE.md)，第三方组件许可见 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)。

欢迎按[贡献指南](.github/CONTRIBUTING.md)反馈问题或提交改进。安全问题请按[安全策略](.github/SECURITY.md)私下报告。
