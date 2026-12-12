# Task 1.15 激活前缺口盘点

盘点日期：2026-12-12。源码依据为 `38168df045903ec5aadb30acc553018d566e31d5`，包含更新产物与路由身份绑定提交 `ce4d2603`。本轮只做源码、配置和已有证据核对，没有修改或运行产品代码。当前任务和完成状态只维护在 [tasks/todo.md](../tasks/todo.md)，本文件保存具体依据与验收要求。

活动身份保持 `upstreamManifest`，渠道保持 `Unconfigured`。Task 1.15 仍未完成，不能将“只剩切换开关”作为当前结论。

## 已具备的前置支持

| 范围 | 已有支持与证据边界 |
| --- | --- |
| 正式、开发、测试身份 | [共享契约](../resources/nexus-identity.json)、[Rust 派生](../crates/argus-app/src/nexus_identity.rs)和 [Node 派生](../scripts/lib/nexus-identity.mjs)已定义 Nexus 身份；当前活动产品仍为上游 |
| 数据、历史与系统资源 | Task 1.5—1.14 已接入身份、历史 owner、服务、受保护目录、管理员授权、自动化、IFEO、安装维护和卸载边界；实现及定向检查见 [STATUS.md](STATUS.md)，系统级实测仍归 Task 1.21 |
| 主窗口与托盘 | [主窗口与托盘标题](../src-gpui/src/shell.rs#L208)共用配置标题；[正式标题](../crates/argus-app/src/config.rs#L134)取活动产品名；单实例和托盘 GUID 使用完整实例身份。开发标题和菜单文字仍有下表缺口 |
| 更新与公开入口 | `1f024784` 使 Nexus 信任集为空且不读取上游密钥；`ce4d2603` 使 Nexus 未配置发布产品时无法生成来源、地址或缓存名；Task 1.4 的缺失公开入口继续关闭 |
| 已有启动证据 | 2026-12-11 的构建、窗口探针及 visible/hidden 包装器检查使用上游活动身份；证明当前隔离启动可用，不证明 Nexus 身份启动已通过 |

## 六组激活前缺口

| 编号 | 源码或证据 | 缺口与完成要求 |
| --- | --- | --- |
| G1 默认快捷键 | [Settings 默认值](../crates/argus-app/src/settings.rs#L299)已按活动身份选择 | 已准备 Nexus 默认关闭分支，上游默认值保持原行为。组合键和显式保存值不变，也未新增迁移。定向测试验证两种身份的默认值、当前身份的缺字段行为、Nexus 默认下显式开启值会被保存，以及当前身份设置写盘后读取。活动身份仍为 upstreamManifest，Nexus 实际启动和配置读取仍待独立身份验收 |
| G2 普通品牌与提示 | [共享翻译入口](../crates/argus-core/src/i18n.rs)和[品牌分流模块](../crates/argus-core/src/i18n/branding.rs)已接入九语 `{product}`；开发标题、原生/桌面文案、服务显示名与说明共用入口，普通安装文案通过已有生成器展开产品变量 | 未启用准备完成；上游来源、社区、Star、许可及第三方名称保留。Nexus 两处更新来源说明使用渠道未配置提示；PawnIO 暂存路径错误使用现有通用安全提示，上游固定路径原文保留。共享翻译定向测试 8 项、安装文案生成测试 4 项及九语各 3,052 键检查通过；活动契约未变，实际 Nexus 界面、SCM 与安装器验收未执行 |
| G3 EXE 产品属性 | [PE 资源生成器](../build-support/app-resource.rs)通过[字段选择模块](../build-support/app-resource-metadata.rs)按活动契约选择产品名和 publisher，生成 `ProductName`、`FileDescription`、`CompanyName`；重建依赖包含清单、身份契约和图标 | 未启用准备完成；上游字段保持原值，Nexus 分支读取契约字段。版权始终取上游清单，版本派生未改。双身份字段选择与当前未激活断言有定向测试；Nexus 完整 EXE 的属性和运行验收仍归 G6，此项不涉及取得 Windows 签名资格 |
| G4 任务栏附属窗口 | [窗口身份模块](../src-gpui/src/shell/taskbar/identity.rs)按活动身份选择两个产品类名；[宿主](../src-gpui/src/shell/taskbar.rs)注册、创建与注销共用选择，标题取活动产品名 | 未启用准备完成；Nexus 类名使用兼容策略规定的 `ArgusNexusTaskbarMonitorControl` 与 `ArgusNexusTaskbarMonitor`。3 项定向测试覆盖双身份名称、未激活断言、隐藏临时窗口生命周期、父子关系、进程归属与标题。产品窗口经保存的 HWND 控制；探针按目标 PID 查找，未发现产品类名全局查找。Windows 类名与 `ArgusTestTaskbar` 替身保留；完整 Nexus 启动仍归 G6 |
| G5 激活相关测试断言 | [共享双身份 fixture](../crates/argus-app/tests/fixtures/identity-activation.json)、[Rust 活动配置测试](../crates/argus-app/src/config.rs)、[Rust 身份测试](../crates/argus-app/src/nexus_identity.rs)和 [Node 活动身份测试](../scripts/tests/nexus-identity.test.mjs) | `5ba65e24` 已完成测试准备：共享矩阵覆盖两种产品、四种模式、非法标识和跨产品拒绝；Rust 活动配置包装器与 Node 临时双契约分别核对实际入口。当前未激活断言保留；最终允许切换时仍须更新活动状态期望，并保留上游兼容用例。Rust Nexus 编译身份尚未执行，不计作实际启动证据 |
| G6 Nexus 构建与运行证据 | 已有 [Task 1.15 启动记录](STATUS.md#task-115-身份激活准备核对)使用 `dev.argus.taskmanager.test.*`；58 项更新测试覆盖路由、签名和门禁，不覆盖完整 Nexus 启动 | 先准备保持当前工作区契约不变的独立检出/构建验证方案，使用 Nexus 测试标识、虚构 fixture 与独立临时根验证开发/发行构建、窗口/锁/托盘和历史归属；检查更新与公开入口保持关闭、前台违规和清理结果。测试根只证明测试路径隔离，普通权限完整并存矩阵仍留到 Task 1.20。真实原版保护对照尚未补做，当前禁止访问真实配置、安装和系统资源的边界继续有效 |

G1—G5 准备已完成，当前活动产品行为须保持上游。G6 的 Nexus 编译身份验证与最终活动清单切换尚未执行，不能通过临时修改当前工作区契约绕过用户约束。独立验证方案不能自动启动普通正式身份、访问真实用户根或安装/连接服务。新标志或图标属于可另行安排的品牌设计，不因保留现有图标判定身份隔离失败，也不删除已有素材许可。

2026-12-12 已补 G6 实验断言补丁生成器、默认忽略的虚构历史写入器测试及清理前自有档案/哨兵导出入口。Node 23 项、当前 upstreamManifest 编译身份写入器 1 项通过；补丁仅生成并检查适用性，未应用、未修改契约。Nexus owner 分支、本树探针与开发/完整发行运行证据仍待补。详见 G6-VALIDATION-PLAN.md 和 STATUS.md 最新记录。

## 后续任务的边界

| 内容 | 归属与当前处理 |
| --- | --- |
| 显式设置/偏好导入与只读历史快照 | Task 1.16—1.19；当前未实现，不提前纳入身份激活完成声明 |
| 普通权限完整并存及导入矩阵 | Task 1.20；复用有效前置证据，补齐激活后实际运行与原版保护对照 |
| 安装、升级、卸载、服务、管理员任务、IFEO 和 PawnIO 实测 | Task 1.21；必须是真实可丢弃 Windows 环境，普通单元测试不替代系统验收 |
| 独立更新源、完整产品/架构/渠道/版本签名绑定、缓存归属和正式密钥 | Task 1.22；用户另行要求发布且条件具备后推进。当前 Nexus 空信任集与 `Unconfigured` 足以维持关闭状态，无需为身份准备生成密钥、伪造来源或开放渠道 |
| 网站、公开仓库、包索引和 Windows 代码签名 | 仍缺真实外部条件与明确授权，分发门禁继续关闭；不复制上游发布配置作为 Nexus 服务 |

## 本轮核对与建议顺序

Git 起点为干净 `main`、HEAD `38168df0`；`v0.8.0` 指向 `ce337336127e43fd410759c22668ac285636fa7d`，可达提交数为 1,657，且是 HEAD 的祖先。只有带推送保护的 `upstream`，项目级新提交身份正确；没有重新初始化或改写历史。

本轮静态核对范围覆盖共享契约、活动配置、默认设置、主窗口/托盘与任务栏窗口、PE 资源、语言目录、服务显示文本、安装元数据/页面/语言生成器和活动身份测试。既有 `ce4d2603` 的 58 项测试结果沿用 [STATUS.md](STATUS.md) 的历史记录，本轮没有重跑。5 份文档结构及链接检查、1,381 个文件的 docs 引用检查、提交首行和差异检查通过；没有新增构建、窗口、系统或真实数据检查证据。

G1 默认值、G2 品牌文案、G3 PE 属性、G4 任务栏窗口及 G5 双身份测试准备已完成。G6 [独立检出验证方案](G6-VALIDATION-PLAN.md)已准备，尚未创建工作树或取得 Nexus 构建/运行证据。下一步先准备本树探针、实验断言补丁、虚构历史写入与清理前导出入口。实际任务仍只在 [Task 1.15](../tasks/todo.md#task-115激活完整-nexus-身份) 跟踪；保持活动开关不变，等待允许最终切换和对应证据验证。

## G1 默认快捷键准备（2026-12-12）

`Settings::default` 按活动身份派生快捷键开关默认值：upstreamManifest 仍开启，Nexus 默认关闭。组合键不变，缺少 `hotkeyEnabled` 时沿用当前身份的默认值；保存仍只写入与当前身份默认值不同的设置，因此 Nexus 下显式开启会保留为 `true`，默认关闭会继续省略该字段。未增加设置迁移。

`ARGUS_LOCALE=en-US cargo test --locked -p argus-app --lib hotkey` 通过，5 项通过、0 失败，覆盖两种身份的默认值、当前 upstreamManifest 缺字段读取、显式 Nexus 开启值的保存表示，以及当前活动身份下 false/true 写盘后读取。`cargo fmt --check -p argus-app` 与 `git diff --check` 通过。活动契约保持不变；Nexus 实际身份下的完整启动与配置读取仍未验证，不计作 Task 1.15 激活验收。
