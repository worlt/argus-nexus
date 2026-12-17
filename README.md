# Argus Nexus

<img src="resources/logo.svg" width="88" height="88" alt="Argus Nexus 标志">

Argus Nexus 是基于 [Argus 0.8.0](https://github.com/Ray-lea/Argus/tree/v0.8.0) 开发的独立衍生项目，由 **worlt** 维护。项目保留上游提交历史、作者署名和 [AGPL-3.0-or-later](LICENSE) 许可。

当前程序仍基于 Argus 0.8.0，Nexus 尚未发布独立安装包或自动更新渠道。下方介绍的是继承自 Argus 的现有能力，不代表 Nexus 已发布独立产品。

**简体中文** · [繁體中文](readme/README.zh-TW.md) · [English](readme/README.en.md) · [Español](readme/README.es.md) · [Deutsch](readme/README.de.md) · [日本語](readme/README.ja.md) · [한국어](readme/README.ko.md) · [Français](readme/README.fr.md) · [Русский](readme/README.ru.md)

上游 Argus 的官方网站与在线演示

<a href="https://argustask.com/"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/website/zh-CN-dark.svg"><img src="docs/images/website/zh-CN-light.svg" alt="官网与在线体验"></picture></a>

## 项目入口

- [Argus 0.8.0 原版完整 README](README.argus-v0.8.0.md)：本仓库保存的上游完整版，配套保留原版 logo。
- [来源与修改声明](NOTICE.md)：项目来源、基线版本和维护信息。
- [开发指南](docs/development/README.md)：开发环境、构建和检查命令。
- [快速入门](docs/start/quick-start.md)与[使用指南](docs/guide/README.md)：上游基线的安装、界面与操作说明。
- [架构文档](docs/architecture/README.md)与[设计文档](docs/design/README.md)：代码分层和界面实现说明。
- [问题反馈](.github/CONTRIBUTING.md)与[安全问题报告](.github/SECURITY.md)。

## Argus 基线功能

以下能力来自上游 Argus 0.8.0。完整功能说明、使用限制和原版项目信息见[原版完整 README](README.argus-v0.8.0.md)。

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

## 系统要求

Argus 0.8.0 基线支持 Windows 10 22H2 及以上版本、x64 与 ARM64 设备，并需要支持 DirectX 11 的图形设备和驱动。详细兼容范围见[硬件与系统支持](docs/guide/hardware-data.md#系统兼容范围)。

## 从源码构建

准备 Rust MSVC 工具链、Node.js 和 pnpm，以及 Visual Studio Build Tools 的“使用 C++ 的桌面开发”组件。版本要求和环境配置见[开发指南](docs/development/README.md)。

在仓库根目录的 PowerShell 中运行：

```powershell
.\start.bat       # 启动开发版本
.\start.bat build # 构建程序
```

当前构建基于 Argus 0.8.0。构建成功不代表 Nexus 已提供独立发行版本。

## 常用快捷键

| 操作 | 按键 |
| --- | --- |
| 切换页面 | <kbd>Ctrl</kbd>+<kbd>1</kbd> 至 <kbd>Ctrl</kbd>+<kbd>9</kbd> |
| 搜索进程 | <kbd>Ctrl</kbd>+<kbd>F</kbd> |
| 显示或隐藏窗口 | <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Esc</kbd> |

更多操作见[使用指南](docs/guide/README.md)。

## 文档

- [快速入门](docs/start/quick-start.md)
- [使用指南](docs/guide/README.md)
- [开发指南](docs/development/README.md)
- [架构](docs/architecture/README.md)
- [设计](docs/design/README.md)
- [已知问题](docs/known-issues.md)

## 贡献与隐私

欢迎通过[贡献指南](.github/CONTRIBUTING.md)反馈问题或提交改进。安全问题请按[安全策略](.github/SECURITY.md)私下报告。联网行为及数据处理方式见[隐私策略](PRIVACY.md#简体中文)。

<a id="code-signing-policy"></a>

## 上游代码签名说明

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

以上签名安排属于上游 Argus。上游 v0.8.0 正式版本使用未签署 Windows Authenticode 的文件，代码签名服务、审批人员和证书不属于 Nexus。上游代码维护与签名审批由 [@Ray-lea](https://github.com/Ray-lea) 负责。

## 许可

Argus Nexus 依据 [AGPL-3.0-or-later](LICENSE) 发布。上游来源、版权和衍生项目说明见 [NOTICE.md](NOTICE.md)，第三方组件许可见 [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt)。
