# G6 独立检出验证方案

准备日期：2026-12-12。源码依据为 G5 测试提交 `5ba65e24`，交接基点为 `4b76a32483eebc8d81845f71d052585fe5f63975`。本轮只完成方案与入口核对，没有创建工作树、切换契约、构建或启动 Nexus。实际任务状态只维护在 [tasks/todo.md](../tasks/todo.md)，缺口背景见 [ACTIVATION-GAPS.md](ACTIVATION-GAPS.md)。

## 目标与执行边界

后续用独立 Git 工作树编译 Nexus 身份，在自有临时根、完整测试标识与虚构数据下取得实际证据。主工作区始终保持 `upstreamManifest`、`Unconfigured`，不以修改后还原的方式临时切换。独立副本的实验性契约差异不能合回主工作区，也不代表允许最终激活。

本轮的方案准备不视为独立副本执行已获确认。后续执行轮先核对当时任务范围；若仍只要求准备方案，则继续准备。当前禁止访问真实用户配置、活动安装目录、真实服务、PawnIO、任务、IFEO 或卸载项的边界持续有效，包括只读核对。真实原版保护对照仍未补做，不为完成 G6 擅自扩大访问范围。

运行仅接受 `--test --identifier dev.worlt.argusnexus.test.<本轮唯一标签>`，同时显式传入绝对 `ARGUS_TEST_DATA_ROOT`。普通正式身份、开发默认身份即使是独立 EXE 也不启动；临时根覆盖仅服务于测试模式。构建开发和发行配置，不等于运行正式或默认开发身份。

## 检出、构建与记录顺序

| 顺序 | 后续执行动作 | 通过条件与停止条件 |
| --- | --- | --- |
| 1 固定起点 | 核对主工作区状态、完整提交号、契约及受保护配置的 Git blob 与 SHA-256；核对 `v0.8.0`、UPSTREAM.json、远端保护和项目级提交身份 | 不覆盖并发改动；有差异先识别归属。主工作区身份必须仍为上游，渠道必须关闭 |
| 2 独立检出 | 用仓库已有 `scripts/worktree.mjs add <唯一名称> <已记录的完整提交号>` 创建 detached 工作树 | 限定 `target/worktrees/<名称>`，核实最终路径和链接组件。保留完整历史，不从 ZIP 初始化；不共享主工作区 target |
| 3 实验差异 | 仅在独立工作树把契约 `activeIdentitySource` 改为 `nexus`，并为活动身份断言准备明确的实验补丁 | 记录 `git diff` 与哈希；保留双身份 fixture、上游兼容用例和 Unconfigured 断言。不修改版本、更新源、公钥、签名检查或分发门禁 |
| 4 编译身份检查 | 在独立工作树运行 G5 的活动配置矩阵、身份测试，以及快捷键、品牌、PE 元数据和任务栏的必要定向用例 | 必须验证 Nexus 编译分支，不能仅凭纯函数 fixture 或 Node 元数据通过；实验断言补丁与结果一同保留 |
| 5 构建产物 | 在独立工作树先运行 `scripts/build.mjs` 构建辅助程序和完整发行 EXE，再构建开发 EXE；单独构建本树带 capture 的窗口探针 | 每次使用前记录绝对 EXE 路径、profile、哈希、版本和 PE 字段。开发、发行、探针均来自本轮 Nexus 契约；失败不回退使用主工作区产物 |
| 6 隔离运行 | 为两个 profile 分配不同唯一标签和临时根，运行下表场景 | 启动前根、标识、fixture、EXE 和探针匹配；不满足即停止。前台违规、panic、跨根访问或归属错误均判失败，不靠重跑消除 |
| 7 收尾 | 保存报告与必要日志，停止本轮进程，清理精确测试目录；复核主工作区契约与受保护配置哈希 | 报告区分通过、失败、未执行；只声明已覆盖范围。不把构建成功、测试模式通过写成最终激活或完整并存验收 |

工具按根 [AGENTS.md](../AGENTS.md) 与本机环境说明发现，沿用固定 Rust/MSVC 和项目 Node；不升级或重装。工作树位于主仓库下，但 Cargo 输出必须属于独立树；检查并排除继承的 `CARGO_TARGET_DIR`、`ARGUS_BUILD_ASSETS` 等指向主树产物的覆盖，记录实际生效值。首次不使用 `--seed`，避免混入旧身份产物。`target/` 可被清空，实验补丁、命令记录与结果在移除工作树前保存到 `archives.local/<日期>/g6/`，并更新其 README.txt。

后续构建命令在独立树执行；命令核对依据为 [构建脚本](../scripts/build.mjs)、[主程序构建入口](../src-gpui/build.rs) 和[窗口探针规则](../tools/window-probe/AGENTS.md)。以下只是执行顺序，不是本轮已运行记录：

```text
corepack pnpm exec node scripts/build.mjs
cargo build --locked -p argus --bin argus
cargo build --locked --release -p argus-window-probe --features capture
```

发行构建须先构建本树辅助程序，不传 `--skip-helpers`，不加 `--installer` 或 `--bundle-only`。本轮不选 quick 代替完整发行证据，也不测量性能。离线依赖缺失时先按现有环境规则核实，不以换工具链或复用旧身份 EXE 解决。

## 必须先处理的入口限制

2026-12-12 已补准备入口，依据方案提交 91793570：scripts/g6-assertion-patch.mjs 生成六处实验活动断言补丁，包含原表之外的 PE 和历史 owner 断言，不应用补丁、不改契约。可先 git apply --check，再在获准的独立实验树审阅应用；当前主树断言保留。后续检出须使用包含本轮入口的完整提交号。

crates/argus-app/tests/g6_history_evidence.rs 是默认忽略的独立写入器测试，显式指定绝对空 ARGUS_TEST_DATA_ROOT 后运行 --test g6_history_evidence -- --ignored --exact g6_synthetic_history_writer_evidence。它只用虚构采样写入并读回日文件，不启动采集、服务或窗口；Nexus 编译身份下检查完整 owner。测试结束保留文件，同环境下运行 scripts/g6-profile-evidence.mjs 导出后精确清理；该报告只能计作写入器证据。

ui-shots 已支持 --profile-evidence <新输出目录> 与 --sentinels <相对 scratch 路径数组 JSON>，导出在探针退出、精确清理之前执行；哨兵启动前取基线。要求 fixture、绝对临时根、无步骤 env 覆盖，输出位于临时根之外；导出/哨兵失败保留目录。使用说明见 [界面验证](../docs/development/gpui/verification.md)。Node 23 项、当前上游编译身份写入器 1 项已通过；Nexus 分支、本树探针及完整运行矩阵仍未执行。原始准备档案在外层 archives.local/2026-12-12/g6/preparation/。

| 已核对入口 | 对后续执行的要求 |
| --- | --- |
| [探针校验](../tools/window-probe/src/windows.rs)依赖编译进探针的活动产品规则；[探针选择器](../scripts/lib/window-probe.mjs)允许回退主树探针 | 必须在 Nexus 独立树重编探针，并给 ui-shots 显式传 `--probe <本树绝对路径>`；不能让主树上游探针校验 Nexus 标识 |
| [ui-shots](../scripts/ui-shots.mjs)按脚本所在工作树契约派生 id，支持 `--executable` 和 `--fixture` | 脚本也从独立树执行；显式选本轮 EXE、探针和虚构 fixture。运行前验证临时根，禁止 `--live`；步骤中的 env 不得覆盖根或打开副作用 |
| [G5 活动配置断言](../crates/argus-app/src/config.rs)、[身份未激活断言](../crates/argus-app/src/nexus_identity.rs)、[任务栏活动断言](../src-gpui/src/shell/taskbar/identity.rs)与 [Node 活动断言](../scripts/tests/nexus-identity.test.mjs)仍要求上游活动身份 | 在实验副本中明确更新活动期望并保留补丁，或先提供同等强度的双身份测试支持；不得删除断言、跳过失败或声称原测试已全部通过。主树继续保留未激活断言 |
| [原生启动](../src-gpui/src/lib.rs)在 fixture 模式关闭真实采集；历史记录还受测试开关限制 | 快照窗口通过不能证明历史写盘。先核对虚构采样到真实历史写入器的可用链路，不以打开 `--live` 取得缺失证据 |
| [清理入口](../scripts/lib/owned-test.mjs)可按 logs 参数保留诊断日志，再删除精确测试 id 目录 | 历史 owner、设置与哨兵证据必须在自动清理前导出；不能测试结束后根据空目录推断未曾越界。若现有包装器不提供该时机，先补隔离的检查入口 |

## 运行场景与所需证据

| 场景 | 方法与必要证据 | 结论边界 |
| --- | --- | --- |
| 窗口与 PE | 开发、发行分别使用虚构 fixture，经 ui-shots 隐藏启动并无激活显示；记录退出码、PID、HWND、窗口类/标题、PE ProductName/FileDescription/CompanyName，保留上游版权和版本 | 标题允许现有开发/测试后缀；只捕获本实例窗口，不截桌面。旧图标不影响身份隔离结论 |
| 标识与锁 | 本树 G5 编译身份矩阵验证当前 Nexus 与跨产品拒绝；枚举锁/单实例辅助窗口时限定本轮 PID 与完整 id | 不在当前桌面触发二次启动转交、托盘点击或热键。需要竞争/转交测试时先准备不切换的独立桌面；静态推导不算实际竞争证据 |
| 托盘与任务栏 | 核对本实例托盘身份派生与标题、Nexus 两个任务栏类；复用隐藏消息窗口生命周期测试，补运行观测时仅操作测试 HWND | 不点击真实通知区域或改变 Explorer。缺少 GUID 或运行状态观测入口时记未覆盖，不以截图标题代替 GUID 证据 |
| 默认快捷键与配置 | 在 Nexus 编译身份下，用无 `hotkeyEnabled` 的临时设置验证默认 false，再验证显式 true/false 的保存与读取；保留本树定向测试结果 | fixture 的 settings 会覆盖部分界面回答；快照显示关闭不能证明默认读取。只验证值，不注册全局快捷键 |
| 历史写入归属 | 先核对[历史归属模块](../crates/argus-core/src/history/ownership.rs)与启动配置；虚构数据经实际写入器落在自有根，检查 `.argus-nexus-owner.json` 的产品、完整实例、用途与版本，并核对实际日文件 | 若完整模拟链路不能写盘，先补测试入口；临时树内编译身份测试只能记为写入器证据，不冒充完整窗口记录成功。禁止借用真实历史或开启真实采集 |
| 更新与公开入口 | 本树定向闸门测试加虚构窗口检查，核对 Unconfigured、Nexus 空信任集及无来源/产物路由；缺失公开操作保持禁用 | 不点击外部链接或请求真实更新网络，不生成密钥；不把旧上游测试结果直接算作 Nexus 分支已运行 |
| 根隔离与清理 | 在自建测试树放置虚构 Argus/其他标签哨兵，运行前后核对哈希；记录所用根及本轮两个精确 id 目录，结束后验证本轮进程退出与目录清理 | 哨兵只证明所覆盖的虚构对象未变，不能证明真实原版未受影响；不查询真实安装、服务或用户数据来补证 |

主窗口运行的共同通过条件为退出码 0、前台违规 0、无 panic、无被拒绝测试控制、预期窗口和检查结果存在。报告应保留 fixture 哈希、步骤文件、EXE/探针哈希、编译契约哈希与命令退出码。日志和原始输出只留本地，提交的结果说明使用虚构路径，不包含本机隐私。

## 失败、清理与下一工作包

失败先保存本轮 stdout/stderr、诊断和可复现输入，只修本场景相关问题。进程清理按本轮已记录 PID 与路径复核，不按 `argus.exe` 名称批量结束；保留开发者实例。目录清理优先使用自有测试清理器，不直接递归删除工作区父目录。移除工作树前核实其绝对路径、无本轮进程占用、实验差异已经归档；`scripts/worktree.mjs remove` 含强制移除逻辑，不在这些条件核实前调用。

下一工作包先准备实验断言补丁、历史虚构写入与清理前证据导出入口，再依次执行编译和最小运行矩阵。当前方案已准备，G6 构建/运行尚未执行，Task 1.15 保持未完成。真实原版对照与普通权限完整并存归 Task 1.20，安装、服务及管理员验收归 Task 1.21，发布渠道归 Task 1.22；最终活动身份切换继续等待用户允许。
