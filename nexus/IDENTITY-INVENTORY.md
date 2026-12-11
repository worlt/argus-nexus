# 产品身份字段盘点

记录日期：2026-12-10。Task 1.1 已完成。本清单按 54 组记录身份字段，依据内层仓库提交 `7c37ead8671c55ebbc1ae5ad180093d6cfd73030` 的实际源码，作为 [Task 1.2](../tasks/todo.md) 的输入。

这次只增加盘点和交接资料，未修改运行时代码、产品清单、安装器、语言资源、更新公钥或工作流。原版构建与启动证据仍见 [BASELINE.md](BASELINE.md)，不能据此声称 Nexus 身份已经隔离。

后续进展：Task 1.2 已在[兼容策略](COMPATIBILITY.md)选定独立标识、导入和更新规则，实施任务见 [todo](../tasks/todo.md)。除 R03 已于 2026-12-11 按 Task 1.7 更新外，本清单保留 Task 1.1 时的源码值与待设计问题；表中“待定”不表示后续设计仍未完成，也不表示源码已切换。

## 阅读方式

同一行表示一组必须一起检查的字段；“位置”链接指向当前值或其派生逻辑。表内路径使用环境变量和示意占位符，不记录本机真实配置。

| 标记 | 处理含义 |
| --- | --- |
| 直接 | 字段本身不持有旧数据或系统注册，可在既定授权内调整；运行时品牌仍按阶段顺序实施，本次不改 |
| 兼容 | 必须先设计并存、迁移、归属检查、清理或回退行为，不能单独替换字符串 |
| 待定 | 依赖真实仓库、域名、社区或独立签名条件；不得猜测可用地址或沿用上游账号身份 |
| 保留 | 上游来源、已有格式、接口或第三方身份，不属于必须改名的产品字段 |

“直接”不表示可以删除上游署名；“待定”不阻塞本地盘点与兼容设计。一个字段同时涉及多类要求时，在处理栏一起标明。

## 名称、品牌与开发包

| 编号 | 字段及当前值 | 位置 | 处理与影响 |
| --- | --- | --- | --- |
| B01 | `productName = Argus` | [应用清单](../resources/app.json#L2)、[配置读取](../crates/argus-app/src/config.rs#L39)、[安装参数](../scripts/bundle.mjs#L57) | 兼容：同时决定正式窗口标题、安装目录、卸载项、启动项和快捷方式；不能当作纯显示文案修改 |
| B02 | `publisher = Argus contributors`、`copyright = © 2026 Argus contributors` | [应用清单](../resources/app.json#L5)、[PE 资源](../build-support/app-resource.rs#L5) | 兼容＋保留：publisher 还构成安装位置注册键；Nexus 可补充维护者说明，既有版权和来源署名保留 |
| B03 | 开发标题 `Argus 开发版`，欢迎页、托盘、关于页等 Argus 文案 | [原生文案](../locales/zh-CN/native.json#L4)、[欢迎文案](../locales/zh-CN/onboarding.json#L8)、[托盘文案](../locales/zh-CN/shell.json#L105) | 直接：普通品牌文案无需数据迁移；九种语言同步。包含路径、命令和应急恢复步骤的文案按对应兼容项处理 |
| B04 | `resources/logo.svg`、`resources/icons/icon.ico` 及各尺寸图标 | [主标志](../resources/logo.svg)、[资源嵌入](../build-support/app-resource.rs#L19)、[安装图标](../scripts/bundle.mjs#L137) | 直接：可替换品牌素材，需核对窗口、托盘和安装器显示；既有第三方素材的许可不随品牌替换删除 |
| B05 | npm 根包 `argus-nexus`，网站包 `@argus/website` | [根包](../package.json#L2)、[网站包](../website/package.json#L2) | 根包已隔离；网站包可直接调整，但须同步 workspace 过滤命令和锁文件，暂无改包名的必要 |
| B06 | Rust 包 `argus`、`argus-core`、`argus-service`、`argus-app`、`argus-view-logic`、`argus-update-signature`，工具 `argus-window-probe`、`argus-update-signer`；库名 `argus_native` | [工作区](../Cargo.toml#L3)、[原生包](../src-gpui/Cargo.toml#L2) | 保留：内部包名不等于对外产品身份；更名会影响 imports、脚本、构建缓存和工具路径，隔离阶段无需顺带重构 |
| B07 | Cargo `repository` 指向 `Ray-lea/Argus`，`homepage` 指向 `argustask.com`；authors 含原贡献者与维护者 | [工作区元数据](../Cargo.toml#L11) | 待定＋保留：真实 Nexus 远端确定后再调整项目网址，保留上游来源和作者署名 |
| B08 | 清单、Cargo、npm 版本均为 `0.8.0`；构建版本含提交元数据 | [应用清单](../resources/app.json#L3)、[构建版本入口](../src-gpui/build.rs#L9)、[版本流程](../scripts/release.mjs) | 保留：盘点不改版本；只在用户要求发布时通过 `pnpm release` 修改，不能借改名重写上游标签或版本记录 |

## 应用标识与系统入口

| 编号 | 字段及当前值 | 位置 | 处理与影响 |
| --- | --- | --- | --- |
| R01 | 正式标识 `dev.argus.taskmanager`；可由 `--identifier` 覆盖 | [应用清单](../resources/app.json#L4)、[启动参数](../src-gpui/src/lib.rs#L108) | 兼容：影响数据根目录、单实例、窗口应用 ID、管理员任务、自动化连接及安装钩子；Task 1.2 确定独立 Nexus 标识后一起实施 |
| R02 | 开发标识 `<正式标识>.devbuild.<工作区路径哈希>` | [Rust 派生](../crates/argus-app/src/config.rs#L50)、[开发脚本](../scripts/dev-data.mjs) | 兼容：Rust 与 Node 派生必须一致，不能与正式版或另一工作区共用设置和锁 |
| R03 | 测试标识 `<活动产品标识>.test.<标签>`；环境变量 `ARGUS_TEST_DATA_ROOT`、`ARGUS_TEST_IDENTIFIER` | [身份与启动校验](../crates/argus-app/src/nexus_test.rs)、[路径覆盖](../src-gpui/src/native_runtime.rs)、[精确目录清理](../scripts/lib/owned-test.mjs)、[时钟参数核验](../tools/window-probe/clock-hook-command.h) | Task 1.6/1.7 已同步启动、控制、打包查询和清理；探针传完整 id 给时钟钩子逐项核对。仅完整活动测试身份可覆盖目录，正式/开发 id 不受影响；当前活动产品仍是上游 Argus |
| R04 | 单实例 mutex `<id>-sim`，消息窗口类 `<id>-sic`、窗口名 `<id>-siw`，消息常量 `1542` | [单实例实现](../src-gpui/src/instance.rs#L143) | 兼容：保留旧名原本用于旧版激活；Nexus 必须使用独立 id，避免把启动请求交给 Argus |
| R05 | 主窗口 `app_id = identifier`；快捷方式 AppUserModelID 使用 `BUNDLEID`；托盘 GUID 由标识和程序路径派生 | [窗口参数](../src-gpui/src/frontend.rs#L852)、[快捷方式属性](../packaging/windows/utils.nsh#L74)、[托盘派生](../src-gpui/src/shell/tray_identity.rs#L9) | 兼容：任务栏分组、固定快捷方式、托盘身份与程序位置关联，需要和安装、管理员副本一起核对 |
| R06 | 登录启动项：`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 下名称 `Argus`，参数 `--hidden`；对应 StartupApproved 项 | [启动项实现](../src-gpui/src/autostart.rs#L17)、[写入逻辑](../src-gpui/src/autostart.rs#L141) | 兼容：项名来自产品名，安装位置来自卸载项；Nexus 不能接管或在卸载时删除 Argus 的启动项 |
| R07 | 服务 `ArgusPrivileged` / `ArgusPrivilegedDev`；显示名和描述来自语言资源 | [服务常量](../crates/argus-service/src/lib.rs#L46)、[服务文案](../locales/zh-CN/native.json#L122) | 兼容：名称和“是否自有服务”的判断独立硬编码；仅修改 app.json 或测试 id 不会隔离服务 |
| R08 | 特权管道 `\\.\pipe\Argus.Privileged.v1` / `Argus.Privileged.Dev.v1`；IPC `PROTOCOL = 13` | [服务管道与协议](../crates/argus-service/src/lib.rs#L57) | 兼容＋保留：管道需独立命名并检查对端身份；协议数字不是品牌，不能为改名随意递增或放松校验 |
| R09 | 管理员启动任务 `Argus.<id>.<SID>`；交接对象 `Local\Argus.Admin.<nonce>.<suffix>` | [任务命名](../crates/argus-service/src/admin/task.rs#L209)、[交接对象](../crates/argus-service/src/admin/ticket.rs#L105) | 兼容：任务、受保护副本、授权与撤销记录必须一致；不能导入或复用原版授权 |
| R10 | 自动化管道 `\\.\pipe\Argus.Automation.<id>.<session>.<SID>`；MCP `serverInfo.name = argus`，命令 `--mcp` | [自动化管道](../crates/argus-service/src/user_pipe.rs#L48)、[MCP 元信息](../crates/argus-app/src/automation/mcp.rs#L150)、[桥接入口](../src-gpui/src/automation.rs) | 兼容：客户端配置可能保存程序路径和服务名称；改名要保持同用户校验及默认关闭的授权边界，不扩展 AI 功能 |
| R11 | 任务管理器入口 `HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe`，`Debugger` 和恢复记录 | [IFEO 与恢复文件](../crates/argus-service/src/taskmgr/registry.rs#L25)、[冲突与回退](../crates/argus-service/src/taskmgr/state.rs#L109) | 兼容：这是系统共享入口，改产品名不能生成第二个独立入口；必须检查归属、拒绝覆盖其他替换并保留恢复能力 |
| R12 | 窗口类 `ArgusTaskbarMonitor`、`ArgusTaskbarMonitorControl`；网络会话 `<产品名> Network (<id>)` | [任务栏窗口](../src-gpui/src/shell/taskbar.rs#L522)、[网络会话](../src-gpui/src/lib.rs#L186) | 兼容：属于窗口查找和系统会话命名，先检查双方并存行为；隐藏窗口标题也不是可批量替换的普通翻译 |

## 安装、数据、日志与缓存

以下 `id` 在正式基线中均为 `dev.argus.taskmanager`。自定义目录和受保护副本是默认应用数据目录之外的额外边界。

| 编号 | 字段及当前值 | 位置 | 处理与影响 |
| --- | --- | --- | --- |
| D01 | 安装模式 `perMachine`，默认 `%ProgramFiles%\Argus`；主程序 `argus.exe`、卸载程序 `uninstall.exe` | [打包参数](../scripts/bundle.mjs#L62)、[默认目录](../packaging/windows/installer-template.nsi#L265) | 兼容：安装目录由产品名派生；可选目录也会恢复之前登记的位置，不可只改默认路径 |
| D02 | 卸载键 `HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Argus`；位置记录 `Software\Argus contributors\Argus` | [注册键派生](../packaging/windows/installer-template.nsi#L50)、[卸载信息](../packaging/windows/installer-template.nsi#L386)、[恢复安装位置](../packaging/windows/installer-template.nsi#L576) | 兼容：productName 与 publisher 都参与身份；更新器用卸载信息判断是否安装版，必须与 Nexus 安装器一致 |
| D03 | 桌面和开始菜单 `Argus.lnk`，目标为安装的 `argus.exe`，固定项使用应用 ID | [快捷方式清理](../packaging/windows/installer-template.nsi#L493)、[快捷方式工具](../packaging/windows/utils.nsh#L74) | 兼容：需独立名称、目标与 ID，并验证更新和卸载只处理本产品所属项 |
| D04 | `%APPDATA%\<id>\settings.json`；异常保留 `.json.bad`，写入暂存 `.json.partial` | [设置加载](../src-gpui/src/lib.rs#L218)、[设置存储](../crates/argus-app/src/settings/store.rs#L320) | 兼容：需要决定隔离、显式导入及失败回退；不能直接共享可写设置或只复制文件后沿用全部副作用设置 |
| D05 | `%APPDATA%\<id>\preferences.json`，含 `values` 和 `window`，暂存 `.json.tmp` | [界面加载](../src-gpui/src/frontend.rs#L865)、[偏好文件格式](../crates/argus-app/src/preferences.rs#L1)、[偏好迁移](../crates/argus-view-logic/src/prefs.rs#L47) | 兼容：窗口位置和界面偏好也属于数据，不是只有 settings.json；保留原有迁移与未知字段处理 |
| D06 | 默认历史 `%LOCALAPPDATA%\<id>\history`；`settings.historyDir` 可指向任意已选绝对目录 | [历史目录选择](../src-gpui/src/lib.rs#L295)、[设置字段](../crates/argus-app/src/settings.rs#L253) | 兼容：即使换了 id，导入 historyDir 仍可能让双方写同一目录，必须单独处理历史路径与写入归属 |
| D07 | 非空自定义位置中的子目录 `Argus History`；标记 `.argus-history`、迁移发布标记 `.argus-history-publish` | [历史目录规则](../crates/argus-core/src/history/directory.rs#L3)、[子目录命名](../crates/argus-core/src/history/directory.rs#L76)、[迁移标记](../crates/argus-core/src/history/migration.rs#L6) | 兼容＋保留：标记用于认领和恢复，不是外观；改子目录名不能删除对旧目录和未完成迁移的处理 |
| D08 | 历史日文件 `.hist`、`.proc`、`.roll`、`.idx`；格式头 `ARGH` v3 / v4 | [历史布局](../crates/argus-core/src/history/mod.rs#L1)、[v3 格式头](../crates/argus-core/src/history/mod.rs#L165)、[v4 格式头](../crates/argus-core/src/history/minute.rs#L10) | 保留：品牌隔离无需改变二进制格式；Task 1.2 另核对可读取版本与双写风险，不承诺所有历史版本都能直接导入 |
| D09 | `%LOCALAPPDATA%\<id>\logs\diagnostics\argus.log` 及轮转文件 | [日志根目录](../src-gpui/src/native_runtime.rs#L68)、[日志文件](../src-gpui/src/logging.rs#L108) | 兼容：目录随 id 改变；文件名可在独立目录内保留，反馈模板和日志附件入口必须一致 |
| D10 | 任务管理器助手 `taskmgr.log` 的日志目录单独硬编码为正式 id / `dev.argus.taskmanager.devbuild` | [助手日志目录](../crates/argus-service/src/taskmgr/entrypoints.rs#L534) | 兼容：未使用按工作区派生的开发 id，不能以“应用路径已改”推断助手日志也已隔离 |
| D11 | `%LOCALAPPDATA%\<id>\updates`，含 `pending.json` 和下载的安装包；重启标记为 `%LOCALAPPDATA%\<id>\relaunch-hidden` | [缓存常量](../src-gpui/src/updater.rs#L50)、[缓存路径](../src-gpui/src/updater.rs#L947)、[重启标记](../src-gpui/src/updater.rs#L1150) | 兼容：不得把上游待安装包或重启状态作为 Nexus 状态恢复；此处是明确的磁盘更新缓存，不虚构统一 cache 目录 |
| D12 | `%ProgramFiles%\Argus Privileged` / `Argus Privileged Dev`；含 `argus-service.exe`、任务管理器副本、`runtime`、`setup` | [受保护目录](../crates/argus-service/src/layout.rs#L1)、[服务文件名](../crates/argus-service/src/install/tx.rs#L10)、[任务管理器文件名](../crates/argus-service/src/taskmgr/mod.rs#L34) | 兼容：不受 app.json.identifier 控制；目录 ACL、服务注册、程序校验和卸载清理需共同隔离 |
| D13 | `runtime\<id>\<SID>` 下 `argus-admin.exe`、`argus-launcher.exe`、`argus.ico`、`grant.json`、`launch.json` | [管理员文件](../crates/argus-service/src/admin/mod.rs#L36)、[账户目录](../crates/argus-service/src/admin/mod.rs#L138) | 兼容：授权记录不是可迁移的个人偏好；需独立授权、撤销和副本维护流程 |
| D14 | 旧版 `%ProgramFiles%\Argus Runtime`、`Argus Sensor Setup`；旧服务和管理员副本的动态文件名 | [旧目录兼容](../crates/argus-service/src/layout.rs#L37)、[旧运行时名](../crates/argus-service/src/util.rs#L43)、[旧服务副本](../crates/argus-service/src/install/tx.rs#L115) | 保留＋兼容：现有升级兼容代码必须保留；Nexus 不应自动认领、迁移或清理原版目录，需审查清理归属 |
| D15 | 卸载可递归删除当前账户 `$APPDATA\${BUNDLEID}` 与 `$LOCALAPPDATA\${BUNDLEID}`；安装维护钩子只在 id 等于原版时启用 | [数据删除](../packaging/windows/installer-template.nsi#L536)、[钩子条件](../packaging/windows/installer-hooks.nsh#L15) | 兼容：换 id 会跳过原有服务维护钩子；保留 id 则存在数据与系统项交叉清理风险。外部自定义历史目录不在这两个删除目标内 |
| D16 | 安装失败日志 `%TEMP%\Argus-installer-<GUID>.log`；服务和传感器助手报告位于受保护的 `setup` | [安装日志](../crates/argus-app/src/installer.rs#L185)、[报告位置](../crates/argus-service/src/diagnostics.rs#L123) | 兼容：不是主应用日志目录；随独立受保护目录一起核对。临时日志前缀可单独调整，但不据此前缀清理其他文件 |

## 更新、签名与分发

| 编号 | 字段及当前值 | 位置 | 处理与影响 |
| --- | --- | --- | --- |
| U01 | 更新仓库 `https://github.com/Ray-lea/Argus`；清单为 `/releases/latest/download/latest.json`、`beta.json` | [更新源](../src-gpui/src/updater.rs#L38)、[清单 URL 生成](../src-gpui/src/updater.rs#L316) | 待定＋兼容：新正式标识不会改变更新源；Nexus 渠道准备好之前需要明确的禁用行为，不能让 Nexus 接受上游更新 |
| U02 | 镜像清单 `https://update.argustask.com`；下载 `https://dl.argustask.com`；Auto 路由含 GitHub、官方镜像和代理回退 | [镜像常量](../src-gpui/src/updater.rs#L39)、[源选择](../src-gpui/src/updater.rs#L368)、[代理预设](../crates/argus-app/src/config.rs#L2) | 待定＋兼容：改一个 URL 不会切断其余回退；代理不是产品所有权证明，需同步校验下载来源和路由行为 |
| U03 | 安装包 `Argus_<version>_<arch>-setup.exe`；免安装 `Argus_<version>_<arch>.exe` | [下载文件名](../src-gpui/src/updater.rs#L959)、[打包文件名](../scripts/bundle.mjs#L121)、[发布流程](../.github/workflows/release.yml#L173)、[下载表](../scripts/lib/release-downloads.md) | 兼容：打包器从 productName 生成安装包，但更新器和多处发布脚本硬编码 Argus，必须统一修改与校验 |
| U04 | `updater.pubkey` 为上游 minisign/Ed25519 公钥；`pqPubkeys` 有两把上游 ML-DSA-65 公钥；`pqRequired = false` | [公钥配置](../resources/app.json#L19)、[校验逻辑](../src-gpui/src/update_signature.rs#L30) | 待定＋兼容：独立更新信任链必须使用自有密钥；应用当前 PQ 为可选校验，发布侧有更严格要求。不能删校验、索取上游私钥或现在生成正式密钥 |
| U05 | minisign 签名绑定版本；PQ 上下文 `argus-update-v1`、密钥文本前缀 `argus-ml-dsa-65-seed:`；清单中的 `argus` 为已签名说明字段 | [更新签名](../src-gpui/src/update_signature.rs#L123)、[签名格式](../crates/argus-update-signature/src/lib.rs#L27)、[Node 校验](../scripts/lib/update-signature.mjs#L7)、[清单说明](../src-gpui/src/updater.rs#L64) | 保留：这些是数据和签名协议，不是纯品牌；换自有密钥即可建立独立信任来源，如要改协议需另行兼容设计 |
| U06 | 默认 `update_check = true`；开发构建、缺公钥或未读设置时禁用；CI 门禁不参与应用更新逻辑 | [默认设置](../crates/argus-app/src/settings.rs#L310)、[运行时禁用判断](../src-gpui/src/updater.rs#L167) | 兼容：只修改默认值不能阻止保存过的选择、手动检查或待安装包恢复；Task 1.2 明确未配置渠道时的完整行为 |
| U07 | 更新签名 Secrets `TAURI_SIGNING_PRIVATE_KEY`、`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`、`ARGUS_PQ_SIGNING_KEY`；传给签名工具的环境名为 `ARGUS_*` | [更新签名作业](../.github/workflows/release.yml#L103) | 待定：名称可为兼容保留，但值和账号归 Nexus 独立配置；本次仅检查源码中的键名，未读取任何 Secret |
| U08 | SignPath 测试组织 `82b3b085-ac3e-4e09-a287-9d29857fb8a6`、项目 `Argus`、策略 `test-signing`；使用 `SIGNPATH_API_TOKEN` | [测试签名配置](../.github/workflows/signpath-test.yml#L16)、[签名脚本](../scripts/signpath.mjs#L18)、[上游签名声明](../readme/README.en.md#L197) | 待定：Windows 代码签名与应用更新签名是两条配置链；上游测试签名条件及 README 中的审批身份不能作为 Nexus 已获签名资格的证明 |
| U09 | `NEXUS_DISTRIBUTION_ENABLED`、`NEXUS_WEBSITE_ENABLED`、`NEXUS_SIGNPATH_ENABLED`、`NEXUS_NIGHTLY_ENABLED` 均要求值为 `true` 才运行对应作业 | [分发门禁](../.github/workflows/release.yml#L18)、[网站门禁](../.github/workflows/website.yml#L19)、[签名门禁](../.github/workflows/signpath-test.yml#L22)、[定时门禁](../.github/workflows/nightly.yml#L36) | 保留：源码已有默认关闭的保护；不把它当作运行时更新开关，也未查询或修改远端变量 |

## 公开链接、网站与第三方边界

| 编号 | 字段及当前值 | 位置 | 处理与影响 |
| --- | --- | --- | --- |
| P01 | 应用官网 `https://argustask.com`；下载、更新日志、指南、AI 使用说明从此派生 | [清单首页](../resources/app.json#L7)、[页面路由](../crates/argus-app/src/commands.rs#L1211) | 待定：必须配置真实可用的 Nexus 入口，或明确保留为上游参考；不伪造域名 |
| P02 | 应用源码、Issue、Discussions、Release 来自更新器 `REPO`；Cargo 中另有仓库字段 | [应用链接](../src-gpui/src/commands/updates.rs#L70)、[仓库路由](../crates/argus-app/src/commands.rs#L1228) | 待定：改 Cargo.repository 或 Git remote 不会改变应用按钮；需在公开地址确定后同步 |
| P03 | QQ 邀请 `https://qm.qq.com/q/97YqJAQRNK`，群号 `453803497`；Telegram `https://t.me/argustask` | [应用社区配置](../resources/app.json#L8)、[网站社区入口](../website/src/components/home/OpenSource.tsx#L63) | 待定：均属于原版入口；Nexus 不能默认把反馈发给上游社区 |
| P04 | 网站 repo、origin、downloadOrigin、feedOrigin 在网站脚本另有配置；Cloudflare 项目名 `argustask-website`、`argustask-www`、`argustask-downloads`、`argustask-updates` | [网站来源配置](../website/scripts/release.mjs#L11)、[网站部署](../website/cloudflare/site.jsonc)、[www](../website/cloudflare/www.jsonc)、[下载](../website/cloudflare/downloads.jsonc)、[清单](../website/cloudflare/updates.jsonc) | 待定：需要独立账号、域名、路由及部署条件；修改 app.json 不会修改这些配置 |
| P05 | 网站联系邮箱 `contact@argustask.com`、安全邮箱 `security@argustask.com`；根隐私文档仍含上游反馈及私密报告链接 | [网站页脚](../website/src/components/site/Footer.tsx#L72)、[网站安全页](../website/src/views/Policy.tsx#L53)、[隐私文档](../PRIVACY.md) | 待定：公开前需与实际运营方式一致；不可将上游邮箱或服务承诺归给 Nexus |
| P06 | Nexus 安全策略及 Issue 选择页已指向维护邮箱 `2516930419@qq.com`；其他 Issue 表单仍含上游安全页和日志路径 | [Nexus 安全策略](../.github/SECURITY.md#L7)、[Issue 选择页](../.github/ISSUE_TEMPLATE/config.yml#L6)、[问题表单](../.github/ISSUE_TEMPLATE/bug_report.yml#L10)、[读数表单](../.github/ISSUE_TEMPLATE/data_reading.yml#L42) | 已部分隔离；兼容＋待定：后续同步新日志位置和仓库入口，私密报告功能启用前不宣称可用 |
| P07 | 网站生成 winget ID `Ray-lea.Argus`，目录 `winget/manifests/r/Ray-lea/Argus`；Scoop `scoop/argus.json`，快捷方式 `Argus` | [包管理器草稿生成](../website/scripts/distribution.mjs#L61) | 待定＋兼容：即使改安装器身份也不会自动改变包管理器 ID；需独立命名和自有下载源，本次未提交外部包索引 |
| P08 | 根 README 和八份译文主体保留上游下载、徽章、统计、赞助与签名政策；已有 Nexus 来源提示 | [根 README](../README.md#L3)、[英文 README](../readme/README.en.md#L18)、[管理文档](README.md) | 直接＋保留＋待定：可直接更新 Nexus 开发说明；保留来源事实，公开前区分上游数据与 Nexus 自有服务，不批量改作者和历史链接 |
| P09 | `LICENSE`、`THIRD-PARTY-NOTICES.txt`、上游 Git 历史、PawnIO 等第三方下载与设备身份 | [来源声明](SOURCE.md)、[来源校验值](UPSTREAM.json)、[PawnIO 供应资料](../crates/argus-service/vendor/pawnio/manifest.json) | 保留：许可证、第三方身份和上游历史不能作为改名目标；传感器仍限现有服务和固定模块，测试范围不因此扩大 |

## 可以直接调整的部分

普通界面品牌文案与标志素材（B03、B04）、Nexus 自身的开发说明（P08）无需迁移旧数据，可以拆成小改动。网站包名 B05 若确需调整也可直接处理依赖引用。B01 产品名、B02 publisher 和 R01 应用标识即使看起来像普通字符串，也必须先完成兼容设计。

当前根 npm 包、来源说明、本地提交身份、安全联系入口和工作流门禁已部分建立 Nexus 身份；这不等于安装或运行时身份已经完成。真实网址、社区和签名资格归“待定”，不能用批量替换补齐。

## Task 1.2 必须解决的关联

1. 为正式、开发和测试实例确定成组的独立身份，覆盖 R01—R10、D01—D05、D12—D15；测试 id 只能隔离现有测试路径，不能替代服务隔离。
2. 明确设置与偏好是否显式导入；单独处理 historyDir、自定义历史目录、历史写入与回退。原版数据、旧授权和待安装更新不能作为一个目录整体搬过去。
3. 明确未建立 Nexus 渠道时，自动检查、手动检查、下载、待安装包恢复、安装及浏览器下载按钮分别如何处理；U01—U08 与公开下载入口必须一致。
4. 决定独立服务和管理员启动的归属校验与撤销方式；任务管理器 IFEO 是共享入口，需明确冲突、切换、恢复与卸载行为。
5. 确定独立安装的升级、降级、卸载及失败回退方案，并安排一次性环境验证；不在开发机试装或自行提权。
6. 将方案拆成后续实施任务和相应验收；真实远端、域名、签名条件缺失时保留明确缺项，不阻塞可完成的本地设计。

以上为 Task 1.1 交接时的待设计问题。当时没有选定具体 Nexus identifier、迁移方式、服务名或发布地址，也没有生成密钥；当前已采纳的本地设计以兼容策略为准，真实发布条件仍缺失。

## 核对范围与限制

开始时 `main` 工作区干净；HEAD 与 [来源基线](UPSTREAM.json) 一致继承 `v0.8.0` 的 1,657 条提交，项目级作者为指定维护者，只有带推送保护的 upstream，无 origin。逐项查阅了清单读取、路径派生、系统注册、安装与清理、更新校验、脚本、工作流、网站及反馈配置。

本次验证按文档改动范围进行：复核字段值及 118 处带行号的源码与资料定位；`corepack pnpm docs:lint` 对本轮六份文档通过，工具同时检查指向 docs/ 的引用，共 1,363 个文件通过。提交首行 Conventional Commits 检查通过，Git 差异核对仅含盘点及交接资料。未重新构建或启动程序，Task 1.0 的原版证据仍可复用。

本清单记录仓库中的地址和配置，不证明外部服务目前可用或其所有权已转移；未读取远端 Secrets、用户配置内容，也未操作安装程序、服务、任务计划、注册表或真实设备。运行时隔离、迁移、安装与发布验收均留给后续对应任务。
