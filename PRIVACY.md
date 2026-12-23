# 隐私策略 / Privacy policy

本隐私策略说明 Argus Nexus 当前应用与官网涉及的数据处理方式。应用本地处理行为沿用 Argus 0.8.0 的相关实现；Argus Nexus 已使用独立的 GitHub 更新发布渠道。网站由 Vercel 托管，软件发布文件由 GitHub Releases 提供。

This policy describes data handling for Argus Nexus and its website. The app's local processing behavior follows the relevant Argus 0.8.0 implementation. Argus Nexus uses its own GitHub release and update channel. Vercel hosts the website, and GitHub Releases distributes the software.

[简体中文](#简体中文) · [English](#english)

## 简体中文

Argus Nexus 在本机处理进程、硬件、网络连接与资源占用数据，设置、历史记录（默认保留 30 天）和诊断日志保存在本机。Argus Nexus 不内置使用行为遥测、广告追踪或自动崩溃上报，也不会自动上传进程列表、命令行、账户名、文件内容或历史记录。

### 联网功能与控制

| 功能 | 何时联网、访问对象与发送内容 | 控制方式 |
| --- | --- | --- |
| 检查与下载更新 | 自动检查默认开启：启动约 1 分钟后检查，此后每天检查，失败时约 6 小时后重试。Argus Nexus 只从其 GitHub Releases 获取更新清单及安装包，不连接 Argus 上游镜像。自动线路先尝试 GitHub，再按配置尝试内置或自定义代理；直连线路只访问 GitHub。接收请求的 GitHub 或代理服务可获知 IP 地址、请求时间、资源地址和应用发送的 `Argus/<版本>` User-Agent；资源地址包含更新通道或下载版本。 | 在“设置 → 更新”关闭“自动检查更新”后，仅手动检查触发新的检查；已有下载可能继续完成。选择直连线路可停用代理回退，也可指定代理。免安装版同样检查版本，下载由“前往下载”打开浏览器完成。 |
| 安装或升级 PawnIO | 手动开启内核传感器并授权安装或升级驱动时，根据需要从 PawnIO 官方 GitHub Releases 及其文件分发域名下载安装包；接收请求的服务可获知 IP 地址、请求时间、文件地址和 Argus Nexus 版本。 | 内核传感器为可选功能；保持关闭即可避免此下载。恢复已保存的设置不会自动下载安装驱动。 |
| 外部链接与反馈 | 单击项目主页、发布页、PawnIO 官网、QQ 群或 Telegram 频道链接时，由浏览器或相应应用访问该服务。提交 Issue、群消息、日志或截图时，接收方获得主动提交的内容及相应账号信息。 | 由用户打开链接、选择附件并提交。日志可能包含系统与硬件信息，以及与故障有关的实际路径（含用户目录名称）；提交前可检查并删去敏感内容。公开 Issue 及其附件可被其他人查看。 |

AI 访问默认关闭。开启后，本机同一 Windows 用户的 AI 客户端可读取进程、性能、历史记录、服务与启动项数据；Argus Nexus 不提供命令行、窗口标题、账户名、网络连接与地址：路径中当前用户的文件夹以环境变量代替，其他账户的文件夹名与网络共享的服务器名称或地址以占位符代替。AI 客户端可能把读取的数据发送给其使用的模型服务，适用该客户端的隐私规则。说明见 [AI 访问](docs/guide/settings/ai-access.md)。

官网和文档由 Vercel 托管。访问网站时，Vercel 及其基础设施提供方可能处理 IP 地址、请求时间、请求路径和浏览器发送的请求信息。文档搜索在浏览器本地执行。安装包与更新文件由 GitHub Releases 提供，访问时适用 GitHub 的隐私规则。详见 [Vercel 隐私政策](https://vercel.com/legal/privacy-policy)。

第三方服务按各自的隐私规则处理请求数据：

- GitHub 的更新下载、PawnIO 安装包下载及 Issue 反馈：[GitHub 隐私声明](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)。
- 内置或自定义更新代理由各自运营方管理，可能读取请求的 IP 地址、时间和目标地址。选择直连线路可避免向更新代理发送请求。
- 手动访问其他网站时，适用该网站公布的隐私政策。

操作说明见[更新设置](docs/guide/settings/updates.md)和[内核传感器](docs/guide/settings/kernel-sensors.md)。隐私问题可通过 [Argus Nexus GitHub Issues](https://github.com/worlt/argus-nexus/issues) 联系维护者；涉及漏洞或敏感材料时使用[私密安全报告](https://github.com/worlt/argus-nexus/security/advisories/new)。

## English

Argus Nexus processes information about processes, hardware, network connections, and resource usage locally. Settings, history (kept for 30 days by default), and diagnostic logs stay on the device. Argus Nexus includes no usage telemetry, advertising trackers, or automatic crash reporting, and does not automatically upload process lists, command lines, account names, file contents, or history.

### Network features and controls

| Feature | When it connects, recipients, and data sent | Controls |
| --- | --- | --- |
| Update checks and downloads | Automatic checks are enabled by default: about 1 minute after launch, then daily, with a retry after about 6 hours on failure. Nexus requests manifests and installers only from Argus Nexus GitHub Releases and does not connect to Argus upstream mirrors. The automatic route tries GitHub, then configured built-in or custom proxies; the direct route contacts GitHub only. GitHub or proxy services receiving requests can see the IP address, request time, resource URL, and the app's `Argus/<version>` User-Agent; URLs identify the update channel or download version. | Turn off Settings → Updates → Check for updates automatically to make subsequent checks manual; downloads already in progress may finish. Select Download source → GitHub only to disable proxy fallback, or choose a proxy. Portable copies also check for updates and open the browser for downloads. |
| PawnIO installation or upgrade | When kernel sensors are manually enabled and driver installation or upgrade is authorized, Argus Nexus downloads required installers from PawnIO's official GitHub Releases and asset delivery domains. Services receiving requests can see the IP address, request time, file URL, and Argus Nexus version. | Kernel sensors are optional; leaving them off avoids this download. Restoring saved settings does not automatically download or install drivers. |
| External links and feedback | Clicking the project, release, PawnIO, QQ group, or Telegram channel links opens the browser or associated application. Submitting issues, group messages, logs, or screenshots shares the submitted content and associated account information with the recipient. | The user opens links, selects attachments, and submits content. Logs may contain system and hardware information and paths involved in failures, including user directory names; sensitive content can be reviewed and removed before submission. Public issues and their attachments are visible to others. |

AI access is off by default. When it is on, AI clients run by the same Windows user on this computer can read process, performance, history, service, and startup item data. Argus Nexus does not provide command lines, window titles, account names, network connections, or addresses: paths show the current user's folders as environment variables and replace other accounts' folder names and file server names or addresses with placeholders. AI clients may send what they read to the model services they use, under those clients' privacy policies. See [AI access](docs/guide/settings/ai-access.md) (in Chinese).

Vercel hosts the website and documentation. Vercel and its infrastructure providers may process IP addresses, request times, request paths and information sent by the browser. Documentation search runs locally in the browser. GitHub Releases distributes installers and update files, subject to GitHub's privacy rules. See the [Vercel Privacy Policy](https://vercel.com/legal/privacy-policy).

Third-party services handle request data under their own privacy rules:

- GitHub update downloads, PawnIO installer downloads, and issue reports: [GitHub Privacy Statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
- Built-in or custom update proxies are operated by their respective providers and may see request IP addresses, times and destination URLs. Selecting the direct route avoids sending update requests to proxies.
- Other websites opened manually apply their own published privacy policies.

See [update settings](docs/guide/settings/updates.md) and [kernel sensors](docs/guide/settings/kernel-sensors.md) for instructions (in Chinese). Contact the maintainer through [Argus Nexus GitHub Issues](https://github.com/worlt/argus-nexus/issues) about privacy, or use a [private security report](https://github.com/worlt/argus-nexus/security/advisories/new) for vulnerabilities or sensitive material.
