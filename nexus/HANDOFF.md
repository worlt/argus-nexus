# Argus Nexus 会话交接

2026-12-13 `2bf8af25` 已提交全部 15 个暂存文件，已确认解除开发重建暂停。App 消息循环、显式退出、保存检查与第二个隐藏窗口恢复已接入。下一步按 `ULTRA-LIGHTWEIGHT-PHASE-3.md` 验收后台组件组合，然后接入主窗口销毁与重建。下方早期记录以本节和 `STATUS.md` 最新进度为准。

2026-12-13 产品名核对已完成，本地提交 `e7bb6ca0`。托盘、关于页、导出及安装提示等已统一使用 Argus Nexus。原版导入来源、上游社区与原始版权继续使用 Argus。验证和范围见 `STATUS.md`。下一步可接续极轻量后台第三阶段，下文提到的控制器与交互快照现已提交为 `66ccf009`。

2026-12-13 极轻量后台第三阶段仍在进行。`ae93a591` 已本地提交采样状态 HWND 解耦及隐藏消息 HWND 的 tray/hotkey/taskbar 消息迁移。工作树接续改动新增 Host 级合并唤醒请求、设置写盘回执跟踪、v1 交互快照并把关闭到托盘改为 UI 线程捕获快照；控制器定向测试 3 项、`cargo check`、隔离步骤 `tray-page` / `tray-reopen` 通过。工作树改动尚未提交；`cargo build` 已通过。重要限制：窗口不存在时尚无 GPUI App 消息泵消费唤醒；保存失败没有关闭门禁；UI 快照没有经过真实 Desktop 重建；用户勾选后台组件组合尚未重新验收。关闭仍只隐藏，不得调用 `remove_window()`；必须先补齐上述工作并通过隔离验收。状态与检查细节见 `STATUS.md` 顶部极轻量后台小节和 `../tasks/todo.md`。

新会话先读项目根目录 `AGENTS.md`，再读本文件、`STATUS.md`、`COMPATIBILITY.md`、`UPDATE-GATE.md`、`../tasks/plan.md` 和 `../tasks/todo.md`。需要了解协作规则时再读 `WORKFLOW.md` 与 `PROMPTS.md`。随后检查 `git status --short --branch`、`git diff` 和 `git log --oneline -8`，确认实际工作区没有与记录冲突。

## 项目基线

- 内层仓库 Argus Nexus/；来源为 Ray-lea/Argus 的 v0.8.0，保留 1,657 条上游提交及原作者信息。
- 许可证 AGPL-3.0-or-later；Nexus 新提交使用 worlt <2516930419@qq.com>。
- Git 已配置 origin 与受保护的 upstream；main 有本地未推送提交。未经用户明确要求不推送或发布，不重写历史。
- 固定 Rust/MSVC 环境和原版证据见本机环境说明与 BASELINE.md；需要 Cargo 时按根 AGENTS.md 点源加载脚本，不重复安装工具。

## 当前状态

- 2026-12-13 完成 **Task 1.20（完成普通权限并存与导入验收）**：新增 [验收矩阵](ACCEPTANCE-1.20.md)，修复验收中检出的 `app_command` 与 `commands` 模块依赖环。Node 36 项（含 `module-cycles`）、`scripts/i18n.mjs`（9 语各 3,112 键）、`argus-app --lib` 197 项（10 忽略）、`argus --lib` 67 项关键回归、主树开发构建（PE 属性 `Argus Nexus` / `Argus Nexus contributors`）及隔离窗口检查（`dev.worlt.argusnexus.test.task-1-20-acceptance`，6 张捕获、前台违规 0、临时根已清理）全部通过。更新渠道保持 `Unconfigured`，未访问真实配置/历史/服务/IFEO/PawnIO，安装与特权集成保留至 **Task 1.21**。

- 2026-12-12 完成 **Task 1.19（在历史页查看导入快照）**，实现提交 `a0b7f47c`：新增 `src-gpui/src/commands/history_snapshots.rs` 与 `src-gpui/src/frontend/pages/history/snapshots.rs`，接入快照列表/导入/移除与 5 个只读快照查询端口，并在历史页区分“当前记录”与“导入快照”、不合并日期/不混入实时进程或事件/不启动录制，补齐九语 21 组文案。`argus --lib history_snapshots`（1 项）与 `history::state::tests`（12 项）、`scripts/i18n.mjs`（9 语各 3,112 键）、`rustfmt` 与 `git diff --check` 通过。下一步推进 **Task 1.20（完成普通权限并存与导入验收）**。

- 2026-12-12 完成 **Task 1.18（复制并校验历史快照）**，实现提交 `1e55846c`：新增 `crates/argus-app/src/history_import/`，实现 v3/v4 白名单历史快照只读复制、反链接/父子目录校验、活动迁移与观察文件拒绝、复制后 `history::range` 校验、`imported-snapshot` 归属隔离、原子发布与 staging 中断恢复。`argus-app --lib history_import` 4 项新增测试、`rustfmt` 与 `git diff --check` 通过。下一步推进 **Task 1.19（在历史页查看导入快照）**。

- 2026-12-12 完成 **Task 1.17（接通设置导入预览与撤销界面）**，实现提交 `fc5125a5`：新增 `src-gpui/src/commands/settings_import.rs` 与 `src-gpui/src/frontend/dialogs/settings_import.rs`，在设置页数据分组与首次向导首页接入显式导入入口，支持浏览/预览、历史默认不选说明、差异与冲突勾选、排除项分类展示、每单元独立提交结果与条件撤销，并补齐九语 39 组文案。`argus --lib settings_import` 定向测试、`scripts/i18n.mjs`（9 语各 3,091 键）、`rustfmt` 与 `git diff --check` 通过。下一步推进 **Task 1.18（复制并校验历史快照）**。

- 2026-12-12 完成 **Task 1.16（设置导入的允许清单与事务）**，实现提交 `0a42b672`：新增 `crates/argus-app/src/settings_import/`，实现只读限长解析、设置/偏好允许清单与排除分类、0.5+ 内存偏好迁移、独立每文件事务/备份/并发哈希核对/中断恢复/条件撤销，并在 `SettingsStore` 与 `preferences` 添加最小写锁接缝。`argus-app --lib` 193 项单元测试（含 8 项新增用例、10 项忽略）及 `rustfmt` 通过。下一步推进 **Task 1.17（接通设置导入预览与撤销界面）**。

- 2026-12-12 经用户明确授权完成 **Task 1.15（激活完整 Argus Nexus 产品身份）**，实现提交 `99cced5c`：`resources/nexus-identity.json` 的 `activeIdentitySource` 已切换为 `nexus`，同步活动身份测试断言并保留上游兼容测试与 `Distribution::Unconfigured` 更新门禁。Node 25 项、Rust `argus-app` 185 项（10 忽略）及 `argus` 58 项定向测试通过；主树开发版 `argus.exe` PE 属性为 `Argus Nexus` / `Argus Nexus contributors` / `© 2026 Argus contributors`，隔离测试根 `dev.worlt.argusnexus.test.task-1-15-about` 窗口检查通过、前台违规 0。下一步可进入 **Task 1.16（设置导入允许清单与事务）**。

- 2026-12-12 从干净主树 `4fa75692` 排查并修复 G6 仿任务栏读数布局失败：确认为 168 DPI（175% 缩放）下 `classic_tests.rs` 使用未缩放 `48` 物理像素导致 `Curves` 退化为单行文本、`tiles=0`，与 Nexus 身份无关。主树提交 `16b2b0a0` 按窗口 DPI 缩放夹具全部 96-DPI 逻辑尺寸，主树 `rustfmt --check` 与 3 项 `classic_bar_` 测试通过，同步至 G6 独立实验树后 3 项 `classic_bar_` 与 3 项任务栏身份测试均通过；开发 `48ebd340…`、发行 `04f4f49f…`、探针 `6493b88a…` 未变。G6 本地可隔离观测已齐备，主树保持 `upstreamManifest`、`Unconfigured`，等待用户决定是否推进 Task 1.15 最终身份切换。

- 2026-12-12 从干净主树 `2ed4f085` 补发行 fixture 下 `settings unread` 隔离只读观测：先归档 28 份实验源码、原差异与旧发行 EXE（`e9b78ff6…`），源码未改；正常 `scripts/build.mjs` 完整发行构建退出 0、560.126 秒。开启/关闭两轮四项窗口检查通过，确认 `developmentBuild=false`，`app.settingsUnread` 优先于渠道未配置、历史记录禁用、回退默认值、原 `settings.json` 字节完全保留且无 `.bad`/`.partial`，前端模拟 `ready`/`error` 不改变宿主观测，关闭开关返回 `null`；退出/前台违规均 0，6 份导出哈希/四哨兵/本轮临时根/PID 清理与主树保护复核通过。新发行 `04f4f49f…`，开发 `48ebd340…`、探针 `6493b88a…` 未变；档案为外层 `archives.local/2026-12-12/g6/settings-unread-release-2ed4f085/`。主树 `upstreamManifest`、`Unconfigured`，最终激活未完成。

- 2026-12-12 从干净主树 `6ecff08d` 补开发 fixture 下 `settings unread` 隔离只读观测：新增 `test_settings.rs`、`settings-lock.mjs`、`--hold-settings-lock` 及观测字段，启动时真实独占锁定测试 `settings.json` 并在显示窗口后释放。主树 Node 23 项与 Rust 4 项、G6 Nexus 4 项定向测试及开发构建（91.096 秒）通过；开启/关闭两轮四项窗口检查通过，`app.settingsUnread` 优先于渠道未配置、历史记录禁用、回退默认值、原 `settings.json` 字节完全保留且无 `.bad`/`.partial`，前端模拟 `ready`/`error` 不改变宿主观测，关闭开关返回 `null`；退出/前台违规均 0，导出/四哨兵/本轮临时根/PID 清理与主树保护复核通过。新开发 `48ebd340…`，发行 `e9b78ff6…`、探针 `6493b88a…` 未变；档案为外层 `archives.local/2026-12-12/g6/settings-unread-6ecff08d/`。建议下一步补发行构建同一 `settings unread` 只读观测。主树 `upstreamManifest`、`Unconfigured`，最终激活未完成。

- 2026-12-12 从干净主树 `fa0ff5a3` 补发行 fixture 下实际宿主更新门禁只读观测。24 份实验源码未改，差异及旧发行程序已归档；完整发行构建退出 0、552.462 秒。开启/关闭两轮四项窗口检查通过，保存自动检查 true 仍实际禁用，模拟 ready/error 不改变宿主观测，关闭开关返回 null；退出/前台违规均 0。导出哈希、哨兵、测试目录、本轮临时根/PID 清理和主树保护复核通过。新发行 `e9b78ff6…`，开发 `4488d9de…`、探针 `6493b88a…` 未变。档案为外层 archives.local/2026-12-12/g6/update-observation-release-fa0ff5a3/；下一步准备 settings unread 隔离只读观测。主树 upstreamManifest、Unconfigured，最终激活未完成。

- 2026-12-12 从 `331584e1` 补开发 fixture 下实际宿主更新门禁只读入口。两项定向测试、最终开发构建及开启/关闭两轮四项窗口检查通过，退出/前台违规均 0。保存 updateCheck=true 仍实际 disabled、渠道未配置、无 Ready/来源/minisign 公钥；前端模拟 ready/error 改变而宿主观测不变，关闭开关返回 null。导出/四哨兵/测试目录/本轮两个临时根/PID 清理通过。新开发 `4488d9de…`，发行 `5132ea38…`、探针 `6493b88a…` 保持原范围；档案为外层 `archives.local/2026-12-12/g6/update-observation-331584e1/`。建议下一步补发行同一只读入口；不将开发观测计作更新页真实后端接线、网络计数或完整命令矩阵。主树 upstreamManifest、Unconfigured，最终激活未完成。

- 2026-12-12 从干净主树 `3a6b805d` 补完整发行构建的同一虚构历史链路。已有实验源码不变，旧发行 EXE 和实验差异先归档；正常 build.mjs 包含辅助程序，退出 0、624.462 秒。发行窗口四 sample 的磁盘范围、CPU `12.5` 和完整 owner 读回通过，退出/前台违规均 0，导出、四哨兵、测试身份目录、本轮临时根及 PID 清理通过。新发行 EXE `5132ea38…`，开发 `d90a251e…`、探针 `6493b88a…` 未变，完整哈希见外层 `archives.local/2026-12-12/g6/history-release-3a6b805d/run/input.json`。旧发行 `1a27b071…` 只代表旧轮范围。实际结果见 `G6-VALIDATION-RESULTS.md` 首节；建议下一步准备 fixture 下实际宿主更新门禁的只读观测。真实采样/维护与历史页查询仍未验收，上轮开发哨兵根继续保留。主树 `upstreamManifest`、`Unconfigured`，最终切换未完成。

- 2026-12-12 从 `ce7a807e` 补开发窗口虚构历史写盘。新增显式 `ARGUS_TEST_FIXTURE_HISTORY=1`，同时要求 `ARGUS_TEST_HISTORY=1`、fixture、完整测试 id 和绝对临时根；拒绝自定义历史目录及链接。四个 sample 经窗口 Sampler 通道调用实际记录器，窗口存活时关闭写入器并从磁盘读回 CPU `12.5`、日文件范围和完整 Nexus owner。退出/前台违规均 0，导出、四哨兵、精确清理及 PID 审计通过。实验树已重建开发 EXE，最终哈希以外层 `archives.local/2026-12-12/g6/history-ce7a807e/v2/input.json` 为准，不能继续沿用旧开发哈希。探针 `6493b88a…` 与发行旧产物保持原范围。建议下一步补发行同一虚构链路；真实采样/维护与历史页后端查询未验收。主树保持 `upstreamManifest`、`Unconfigured`。

- 2026-12-12 在已有 Nexus 独立实验树运行三项仿任务栏宿主定向测试，两项通过，覆盖附着、尺寸调整、分离恢复和托盘位置跟随；一项读数数量布局断言失败。结果见 `G6-VALIDATION-RESULTS.md` 首节。未访问真实 Explorer/任务栏，实验树原有改动保持不变。

- 2026-12-12 从干净主树 7545acb9 补同时抢首锁与退出后接管，开发/发行各一轮通过：四轮八个进程退出码 0、前台违规 0，首锁唯一获锁者与退出 0 的转交者成立，首实例自然退出后后续实例重新建立接收窗口。四份档案导出、哨兵/目录精确清理、临时根删除和 PID 审计通过。实验探针 6493b88a…，上一轮 f1c67b55… 保留；档案为外层 archives.local/2026-12-12/g6/competition-7545acb9/，主树 upstreamManifest、Unconfigured。强制终止后的 abandoned mutex 仍未测，其他 G6 缺项保持原范围。

- 2026-12-12 从干净主树 6275fdd5 补发行同路径、开发/发行跨路径竞争，三轮均通过：九个退出码 0、前台违规 0，同 id 转交及异 id 独立接收窗口成立。跨路径使用等哈希普通副本，仅探针重建（27.71 秒，f1c67b55…）；开发 b64d31a5…、发行 1a27b071…、fixture 与实验契约复用。六份档案导出、每轮四个虚构哨兵、精确清理和受保护文件/历史审计通过。档案为外层 archives.local/2026-12-12/g6/competition-6275fdd5/，旧 competition-65f1e895 及其探针均保留。下一步同时抢首锁与退出后接管；不把跨路径副本计作不同工作区构建。主树 upstreamManifest、Unconfigured，最终切换未完成。

- 2026-12-12 从干净主树 65f1e895 补独立桌面 competition 探针并完成开发 EXE 实测：同 id 第二进程退出 0、隐藏首实例变为可见且接收 HWND 不变；异 id 独立持锁、保持隐藏。三个退出码均 0、前台违规 0，未切换桌面；档案导出、四个虚构哨兵、精确清理和受保护文件审计通过。仅重建探针，开发 EXE 复用托盘 v2 的 b64d31a5… 新哈希。档案在外层 archives.local/2026-12-12/g6/competition-65f1e895/，新探针哈希见 input.json，旧探针已保留。发行/跨路径、同时首锁及退出后接管仍未测，建议下一步补发行/跨路径。主树 upstreamManifest、Unconfigured，未激活。

- 2026-12-12 从 9a8a691a 接续补托盘 GUID 只读观测。实际 Shell_NotifyIconW 结构/返回结果进入 inspectLayout.trayObservation；完整测试身份及 ARGUS_TEST_TRAY_OBSERVE=1 才显式创建自有测试托盘。实验树仅重建受影响开发程序，原探针/fixture/契约和发行证据复用。v2 两项观测通过，实际 ADD/SETVERSION 成功、GUID/HWND 稳定、PID/HWND 匹配探针，退出/前台违规均 0，导出/哨兵/精确清理通过。首轮默认跳过托盘创建导致三项断言失败，保留且不计通过。原始证据在外层 archives.local/2026-12-12/g6/tray-9a8a691a/（成功轮 v2/）。只覆盖一个开发测试实例注册，未确认最终删除回执、发行版新增入口、Explorer 重启或点击。下一步独立桌面锁竞争编排；开发 EXE 哈希已变化，见 v2/input.json，其他原产物哈希保持一致。主树 upstreamManifest、Unconfigured，Task 1.15/最终切换继续未完成。

- 2026-12-12 从 58acf0a6 接续，复用独立树已归档且哈希一致的 EXE/探针，补开发/发行 disabled 更新页 fixture 观测：18 项页面检查、16 张捕获通过，退出 0、前台违规 0，精确清理及哨兵通过。首轮无图标按钮缺少测试锚点的失败保留，v2 改用实际窗口模拟指针并打开本地说明确认输入有效。原始证据在外层 archives.local/2026-12-12/g6/observations-58acf0a6/；详情见 G6-VALIDATION-RESULTS.md。更新控件其他状态与真实宿主回答仍未验收；下一步按 [剩余观测入口](G6-REMAINING-OBSERVATIONS.md) 准备托盘 GUID 的只读测试观测及独立桌面的锁竞争编排。主树保持 upstreamManifest、Unconfigured。

- 阶段 0、Task 1.0—1.14 已完成。Task 1.8 实现提交为 27d0a54e，嵌套旧兼容路径修复提交为 6d89ec96。Task 1.9 管理员授权隔离提交为 ec87c0e9，Task 1.10 自动化与诊断隔离提交为 64023fde，Task 1.11 IFEO 归属回归检查提交为 7d01d668。Task 1.12 安装注册与目标目录约束提交为 b59e05ad，Task 1.13 安装后维护已有 Nexus 副本提交为 f0855aff。Task 1.14 实现提交为 695b8da2，状态与交接提交为 adbbfe6b。
- 活动身份仍是 upstreamManifest，更新渠道仍为 Unconfigured；未切换 Nexus 身份。
- Task 1.15 已补上更新信任根隔离，实现提交 `1f024784`：Nexus 身份使用空信任集且不读取 Argus updater 公钥，上游身份保留原密钥；定向测试通过。身份准备记录提交为 `e2c51ffc`。2026-12-11 使用虚构 fixture 和独立临时根完成发布构建与窗口探针直接启动核对，退出码为 0，隐藏窗口创建且无前台违规；硬编码复核未发现当前活动路径将 Nexus 资源交叉写入 Argus。随后发现 `scripts/test-dev-startup.mjs` 漏传测试模式参数，导致应用在建窗前以 1 退出；已补上 `--test`，并在 `target` 隔离数据根下验证 visible/hidden 两种启动均通过、无前台违规。失败时也会保留探针 stdout。用户要求活动身份保持 upstreamManifest，因此最终切换仍待办；更新闸门继续关闭。
- 后续从 Task 1.15 可继续的准备工作及依赖开始；身份开关只在允许最终切换时修改。任务细节见 tasks/todo.md。
- 2026-12-12 已将 `updater.rs` 的上游产物和路由元数据绑定到活动身份，实现提交 `ce4d2603`：上游身份保留原仓库、镜像、代理顺序和安装包名；Nexus 未配置发布产品时不生成候选来源、清单/产物地址或缓存文件名。清单字段 `argus` 和签名协议保留。更新相关定向测试 58 项通过，开发自动重建暂停已解除。独立 Nexus 源与完整产品/架构/渠道签名绑定仍待后续实现，渠道未启用；实际检查见 STATUS.md。
- 2026-12-12 已补 G1 快捷键默认值准备：默认值随活动身份选择，upstreamManifest 仍开启、Nexus 默认关闭；组合键与显式选择保留，无迁移。快捷键定向测试 5 项通过，格式检查通过。测试没有切换活动身份；Nexus 实际启动和配置读取证据仍待补。G2—G6 继续待办，见 [ACTIVATION-GAPS.md](ACTIVATION-GAPS.md) 与 tasks/todo.md。
- 2026-12-12 已完成 G2 普通品牌与提示准备（`c22db9d8`）：九语普通品牌使用隐式 `{product}`，共享翻译入口按编译时活动契约选择产品名，覆盖开发标题、托盘、服务显示名与说明及操作错误；普通安装页使用已有 NSIS 产品变量。上游来源、社区、许可和第三方名称保留；Nexus 两处更新来源说明显示渠道未配置提示，PawnIO 安全提示不再显示上游固定目录。共享翻译定向测试 8 项、安装文案生成测试 4 项及九语键检查通过。活动契约未变，未构建或启动完整产品，G3—G6 继续待办。
- STATUS.md 保存实际检查与未覆盖风险；COMPATIBILITY.md 和 UPDATE-GATE.md 保存对应策略。
- 2026-12-12 已完成 G3 PE 产品属性准备（`9e84fb74`）：资源生成器按活动契约选择产品名、描述和 publisher，契约文件进入 Cargo 重建依赖；原版权和版本派生保留。PE 元数据定向 Rust 测试 5 项通过，当前上游资源编译成功，生成 RC 与 Cargo 依赖记录已核对。活动契约未变，未启动程序或验收 Nexus 完整 EXE；下一步继续 G4 任务栏附属窗口身份。

## 工作边界

2026-12-12 G6 已进入独立树实际执行，以下较早的“未创建/未启动”表述仅描述当时轮次。起点 bcc19ba4、主树补丁生成器补充 f54ab1ac；实际构建、运行、清理结果及未覆盖项统一见 [G6 验证记录](G6-VALIDATION-RESULTS.md)。后续先读该记录和本地归档，不直接重复构建。主树仍保持 upstreamManifest、Unconfigured，独立树实验差异不得合回作为激活。

2026-12-12 从 G6 方案提交 91793570 完成实验断言与隔离证据入口准备。补丁只生成不应用，覆盖配置、身份、历史 owner、任务栏、PE 与 Node 元数据；虚构历史集成测试默认忽略，要求显式空临时根；清理前导出自有档案及哨兵哈希，失败保留目录。Node 23 项、当前 upstreamManifest 编译身份虚构写入器 1 项通过，详见 STATUS.md 最新节。原始档案保存在外层 archives.local/2026-12-12/g6/preparation/，实际测试 id 已精确清理。未创建独立树、应用补丁或构建/运行 Nexus。下一步按当轮任务范围补独立树编译身份、本树 capture 探针、开发/完整发行及最小运行矩阵；主树 upstreamManifest、Unconfigured 和现有访问边界保持不变。

2026-12-12 已完成 G6 [独立检出验证方案](G6-VALIDATION-PLAN.md)准备，从干净 main、交接提交 `4b76a324` 接续，G5 测试提交 `5ba65e24` 已核对。方案明确独立树与主树契约分离、独立编译 Nexus 探针、实验活动断言补丁、开发/发行测试身份运行矩阵、虚构数据、清理前证据导出及精确清理。本轮仅修改文档，没有创建工作树、切换契约、构建或启动 Nexus。下一步先准备实验断言与隔离证据入口，再按下一执行轮范围补实际证据；活动身份保持 upstreamManifest，渠道保持 Unconfigured，Task 1.15 与最终切换仍未完成。

2026-12-12 已完成 G5 双身份测试准备（`5ba65e24`）：Rust/Node 共用身份边界 fixture，覆盖双产品四种模式与跨产品拒绝；Rust 核对活动配置包装器，Node 临时双契约核对元数据及测试标识生成。Rust 21 项不同定向用例、Node 11 项通过；当前未激活与渠道关闭断言保留，活动契约未修改。开发自动重建暂停已解除。G1—G5 准备完成，下一步 G6 独立检出验证方案；Task 1.15 与最终切换仍未完成，不能把 fixture 结果当作 Nexus 编译或启动证据。

2026-12-12 已完成 G4 任务栏附属窗口身份准备（`ac6ec50e`）：注册、创建和注销按活动身份选择两个类名，附属窗口标题取活动产品名；系统类和测试替身保留。3 项定向测试通过，含双身份名称、当前未激活断言，以及消息窗口下隐藏父子窗口的重复创建销毁、进程和标题检查。完整 Nexus 启动未执行。其后 G5 已完成，G6 进展见本节最新记录。活动身份和渠道保持原约束，详见 STATUS.md。

保留上游历史与文件来源，新增能力优先放独立模块。使用虚构或临时目录；不访问真实用户配置、活动安装目录、真实服务或 PawnIO。保留签名、版本和更新校验；不运行安装器，不推送或发布。每个工作包按主要风险做一个必要检查，通过后停止；详细协作规则见 AGENTS.md、WORKFLOW.md 和 PROMPTS.md。

## 新会话接续

最新接续：**Task 1.20 已完成**，普通权限并存与导入本地验收矩阵已齐备（见 `nexus/ACCEPTANCE-1.20.md`）。详见 STATUS.md 最新节与 tasks/todo.md。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。Task 1.20 已完成（详见 nexus/ACCEPTANCE-1.20.md）：修复 app_command 与 commands 模块依赖环，汇总普通权限并存与导入验收矩阵；Node 隔离与依赖环测试 36 项、scripts/i18n.mjs（9 语各 3,112 键）、argus-app --lib 197 项（10 忽略）、argus --lib 67 项关键回归、主树开发构建（PE 属性 Argus Nexus）及隔离窗口检查（dev.worlt.argusnexus.test.task-1-20-acceptance，前台违规 0，临时根已清理）均通过。更新渠道保持 Unconfigured，未访问真实配置/历史/服务/IFEO/PawnIO、未运行安装器、未推送或发布。下一步可准备 Task 1.21（在可丢弃 Windows 环境验收安装与系统集成），或按用户最新需求推进下一阶段工作。
```

以下为 Task 1.19 轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。Task 1.19 已完成（a0b7f47c）：新增 commands/history_snapshots.rs 与 frontend/pages/history/snapshots.rs，在历史页区分当前记录与 Argus 只读导入快照、接通列表/导入/移除与 5 个只读查询端口（校验 imported-snapshot 归属、丢弃跨源过期回复、不合并日期、不混入实时进程/事件、不启动录制），补齐九语 21 组文案；argus --lib history_snapshots（1 项）与 history::state::tests（12 项）、scripts/i18n.mjs（9 语各 3,112 键）、rustfmt 与 git diff --check 通过。更新渠道保持 Unconfigured，未访问真实配置/历史/服务/PawnIO、未运行安装器、未推送或发布。下一步推进 Task 1.20（完成普通权限并存与导入验收），汇总本地验收矩阵并补齐端到端隔离证据。
```

以下为 Task 1.18 轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。Task 1.18 已完成（1e55846c）：crates/argus-app/src/history_import/ 实现 v3/v4 白名单历史快照只读复制、反链接/父子目录/活动迁移/观察文件校验、复制后 history::range 校验、imported-snapshot 归属隔离、原子发布与 staging 中断恢复；argus-app --lib history_import 4 项新增测试、rustfmt 与 git diff --check 通过。更新渠道保持 Unconfigured，未访问真实配置/历史/服务/PawnIO、未运行安装器、未推送或发布。下一步推进 Task 1.19（在历史页查看导入快照），区分当前记录与导入快照、保持只读查询与九语完整。
```

以下为 Task 1.17 轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。Task 1.17 已完成（fc5125a5）：新增 commands/settings_import.rs 与 frontend/dialogs/settings_import.rs，在设置页数据分组与首次启动向导接通显式导入入口、差异/冲突勾选、排除项分类、每单元独立结果与条件撤销，补齐九语 39 组文案；argus --lib settings_import 定向测试、scripts/i18n.mjs（9 语各 3,091 键）与 rustfmt 通过。更新渠道保持 Unconfigured，未访问真实配置/服务/PawnIO、未运行安装器、未推送或发布。下一步推进 Task 1.18（复制并校验历史快照），遵循 nexus/COMPATIBILITY.md 的只读快照与反链接约束。
```

以下为 Task 1.16 轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。Task 1.16 已完成（0a42b672）：crates/argus-app/src/settings_import/ 实现只读限长解析、允许清单与排除项、0.5+ 内存偏好迁移、每文件独立事务/备份/并发核对/中断恢复与条件撤销；argus-app --lib 193 项测试通过（含 8 项新增用例、10 项忽略），rustfmt 通过。更新渠道保持 Unconfigured，未访问真实配置/服务/PawnIO、未运行安装器、未推送或发布。下一步推进 Task 1.17（接通设置导入预览与撤销界面），保持九语、键盘与窄窗口完整。
```

以下为 Task 1.15 激活轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。Task 1.15 已完成（99cced5c）：主树 activeIdentitySource 已切换为 nexus，Node 25 项、Rust argus-app 185 项与 argus 58 项定向测试通过，主树开发构建 PE 属性为 Argus Nexus，隔离测试根 dev.worlt.argusnexus.test.task-1-15-about 窗口检查通过且前台违规 0。更新渠道保持 Unconfigured，未启用 live、未访问真实配置/服务/PawnIO、未运行安装器、未推送或发布。下一步推进 Task 1.16（实现设置导入的允许清单与事务），遵循 nexus/COMPATIBILITY.md 的兼容策略。
```

以下为仿任务栏修复轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。4fa75692 后已查明并修复 G6 仿任务栏读数布局失败（16b2b0a0）：168 DPI 下 classic_tests.rs 未缩放 48 物理像素导致 Curves 退化、tiles=0，按窗口 DPI 缩放夹具逻辑尺寸后，主树与 G6 独立树全部 3 项 classic_bar_ 测试及 G6 3 项任务栏身份测试均通过；开发 48ebd340…、发行 04f4f49f…、探针 6493b88a… 未变。G6 本地可隔离观测已齐备，下一步等待用户决定是否推进 Task 1.15 最终身份切换（或按需继续其余非激活准备）。保持主树 upstreamManifest、Unconfigured，实验契约及活动断言不得合回；不启用 live、不访问真实配置/服务/PawnIO，不运行安装器、不推送、不发布。
```

以下为发行 `settings unread` 观测轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。2ed4f085 后已补发行 fixture 下 settings unread 隔离只读观测：先归档 28 份实验源码、原差异与旧发行 EXE（e9b78ff6…），正常 build.mjs 完整发行构建退出 0（560.126 秒）；开启/关闭两轮四项窗口检查通过，developmentBuild=false、app.settingsUnread 优先于渠道未配置、历史禁用、原 settings.json 字节保留无 .bad/.partial，退出/前台违规 0，6 份导出/哨兵/本轮临时根/PID 清理与主树保护复核通过。新发行 04f4f49f…，开发 48ebd340…、探针 6493b88a…；证据见外层 archives.local/2026-12-12/g6/settings-unread-release-2ed4f085/。开发/发行 settings unread 观测已齐备，下一步可按 nexus/G6-REMAINING-OBSERVATIONS.md 排查 G6 仿任务栏读数布局失败，或等用户决定是否推进最终身份切换。保持主树 upstreamManifest、Unconfigured，实验契约及活动断言不得合回；不启用 live、不访问真实配置/服务/PawnIO，不运行安装器、不推送、不发布。
```

以下为开发 `settings unread` 观测轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。6ecff08d 后已补开发 fixture 下 settings unread 隔离只读观测（真实独占锁 + 启动等待覆盖）：主树与 G6 定向测试、开发构建及开启/关闭两轮四项窗口检查通过，app.settingsUnread 优先于渠道未配置、历史禁用、原 settings.json 字节保留无 .bad/.partial，退出/前台违规 0，导出/哨兵/本轮临时根/PID 清理通过。新开发 48ebd340…，发行 e9b78ff6…、探针 6493b88a…；证据见外层 archives.local/2026-12-12/g6/settings-unread-6ecff08d/。建议下一步补发行构建的 settings unread 同一只读观测（先归档实验差异与旧发行产物，再按正常 build.mjs 重建发行程序）。保持主树 upstreamManifest、Unconfigured，实验契约及活动断言不得合回；不启用 live、不访问真实配置/服务/PawnIO，不运行安装器、不推送、不发布。真实采样/维护、历史页查询、真实任务栏与仿宿主布局失败保留，最终激活未完成。
```

以下为发行更新门禁观测轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。fa0ff5a3 后发行 fixture 下实际宿主更新门禁只读观测已通过：完整发行构建退出 0，开启/关闭两轮四项检查通过，退出/前台违规 0，导出/哨兵/本轮临时根/PID 清理通过。新发行 e9b78ff6…，开发 4488d9de…、探针 6493b88a…；证据见外层 archives.local/2026-12-12/g6/update-observation-release-fa0ff5a3/。建议下一步准备 settings unread 隔离只读观测；不将现有证据当作网络计数、更新页真实后端接线或完整命令矩阵。保持主树 upstreamManifest、Unconfigured，实验契约及活动断言不得合回；不启用 live、不访问真实配置/服务/PawnIO，不运行安装器、不推送、不发布。真实采样/维护、历史页查询、真实任务栏与仿宿主布局失败保留，最终激活未完成。
```

以下为开发观测轮的历史接续记录。

```text
继续 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并检查 Git。331584e1 后已补开发 fixture 下实际宿主更新门禁只读观测：两项测试和开启/关闭两轮四项窗口检查通过，退出/前台违规 0，导出/哨兵/本轮临时根/PID 清理通过。新开发 4488d9de…，发行 5132ea38…、探针 6493b88a…；完整哈希与源码见外层 archives.local/2026-12-12/g6/update-observation-331584e1/。下一步补发行构建的同一只读观测，先归档实验差异和旧发行产物，再重建受影响程序；实验身份和活动断言不得合回主树。保持主树 upstreamManifest、Unconfigured，不启用 live，不访问真实配置/服务/PawnIO，不运行安装器、不推送、不发布。真实采样/维护、历史页查询、真实任务栏及仿宿主布局失败保留，最终激活未完成。
```

以下为发行历史写盘轮的接续记录，当前下一步以上段更新观测为准。

```text
继续 Argus Nexus，项目目录 C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/todo.md 并核对 Git。从 3a6b805d 后已补完整发行窗口虚构历史写盘，正常发行构建、四 sample 的日文件/完整 owner、退出 0、前台违规 0、导出/哨兵/本轮临时根及 PID 清理通过。最新发行 5132ea38…、开发 d90a251e…、探针 6493b88a…，完整哈希见外层 archives.local/2026-12-12/g6/history-release-3a6b805d/run/input.json；实验树原差异保留。下一步准备 fixture 下实际宿主更新门禁的只读观测，先读 G6-VALIDATION-RESULTS.md 首节及 G6-REMAINING-OBSERVATIONS.md。真实采样/维护、历史页真实查询、真实任务栏及仿宿主读数布局失败仍未解决；上轮开发哨兵根保持保留。不启用 live，不访问真实配置/服务/PawnIO。主树 upstreamManifest、Unconfigured，最终激活未完成。不推送、不发布、不运行安装器。
```

以下为 7545acb9 后独立桌面竞争轮的历史接续记录；其中产物哈希和当时未覆盖项不代表最新状态。最新接续以上段发行历史写盘结果为准。

本轮收尾：从 7545acb9 增加 `initial-race` 与 `owner-takeover` 模式，开发/发行各一轮通过，八个进程退出码均为 0，四份档案导出/哨兵/目录清理通过。详见 G6-VALIDATION-RESULTS.md 最新节。下一步处理剩余 G6 观测；主树与最终激活约束不变。

```text
继续 Argus Nexus。项目目录为 C:/D/A_code/Argus Nexus/Argus Nexus。先读项目根目录 AGENTS.md，再读 nexus/HANDOFF.md、nexus/STATUS.md、nexus/COMPATIBILITY.md、nexus/UPDATE-GATE.md、tasks/plan.md 和 tasks/todo.md，核对 git status、git diff 与最近提交。需要了解协作规则时读 nexus/WORKFLOW.md 和 nexus/PROMPTS.md。

Task 1.0—1.14 已完成，G1—G5 准备已完成。G6 独立树起点 bcc19ba4；58acf0a6 记录原构建，9a8a691a 记录 disabled 更新页，65f1e895 记录托盘，6275fdd5 记录首轮开发同路径竞争。7545acb9 后同时抢首锁与退出后接管已补齐，开发/发行各一轮，四轮八个进程退出码均 0、前台违规 0，档案/哨兵/清理通过。结果见 nexus/G6-VALIDATION-RESULTS.md 末节、nexus/G6-REMAINING-OBSERVATIONS.md 与 STATUS.md。新档案在外层 archives.local/2026-12-12/g6/competition-7545acb9/，实验探针 6493b88a…，上一轮 f1c67b55… 保留，开发 EXE 沿用托盘 v2 的 b64d31a5…，发行沿用 1a27b071…，无需重建主程序。复用已有证据，不在当前桌面二次启动。保留强制终止后的 abandoned mutex、托盘最终删除回执/重启/点击、更新其他状态、真实任务栏附着与完整窗口历史写盘缺项。实验契约及活动断言不得合回主树。主树 upstreamManifest、Unconfigured，Task 1.15 与最终切换未完成。真实原版保护/完整并存归 Task 1.20，安装/特权归 Task 1.21，独立发布链归 Task 1.22，不扩大现有访问边界。

遵循 AGENTS.md，保留上游历史和文件来源，新增能力优先放独立模块。使用虚构或临时数据；不访问真实用户配置、活动安装目录、真实服务或 PawnIO。活动身份保持 `upstreamManifest`，更新闸门保持关闭。保留签名和版本校验。不推送、不发布、不运行安装器。相关改动连续推进，每个工作包只做一个必要主检查，通过后停止；完成后更新状态、本地提交和交接。
```
