# Argus Nexus 会话交接

新会话先读项目根目录 `AGENTS.md`，再读本文件、`STATUS.md`、`COMPATIBILITY.md`、`UPDATE-GATE.md`、`../tasks/plan.md` 和 `../tasks/todo.md`。需要了解协作规则时再读 `WORKFLOW.md` 与 `PROMPTS.md`。随后检查 `git status --short --branch`、`git diff` 和 `git log --oneline -8`，确认实际工作区没有与记录冲突。

## 项目基线

- 内层仓库 Argus Nexus/；来源为 Ray-lea/Argus 的 v0.8.0，保留 1,657 条上游提交及原作者信息。
- 许可证 AGPL-3.0-or-later；Nexus 新提交使用 worlt <2516930419@qq.com>。
- Git 只保留带保护的 upstream，未配置 origin；不得重写历史或推送。
- 固定 Rust/MSVC 环境和原版证据见本机环境说明与 BASELINE.md；需要 Cargo 时按根 AGENTS.md 点源加载脚本，不重复安装工具。

## 当前状态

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

2026-12-12 已完成 G5 双身份测试准备（`5ba65e24`）：Rust/Node 共用身份边界 fixture，覆盖双产品四种模式与跨产品拒绝；Rust 核对活动配置包装器，Node 临时双契约核对元数据及测试标识生成。Rust 21 项不同定向用例、Node 11 项通过；当前未激活与渠道关闭断言保留，活动契约未修改。开发自动重建暂停已解除。G1—G5 准备完成，下一步 G6 独立检出验证方案；Task 1.15 与最终切换仍未完成，不能把 fixture 结果当作 Nexus 编译或启动证据。

2026-12-12 已完成 G4 任务栏附属窗口身份准备（`ac6ec50e`）：注册、创建和注销按活动身份选择两个类名，附属窗口标题取活动产品名；系统类和测试替身保留。3 项定向测试通过，含双身份名称、当前未激活断言，以及消息窗口下隐藏父子窗口的重复创建销毁、进程和标题检查。完整 Nexus 启动未执行。当前 G1—G4 准备完成；下一步 G5 双身份测试，再推进 G6 独立检出验证。活动身份和渠道保持原约束，详见 STATUS.md。

保留上游历史与文件来源，新增能力优先放独立模块。使用虚构或临时目录；不访问真实用户配置、活动安装目录、真实服务或 PawnIO。保留签名、版本和更新校验；不运行安装器，不推送或发布。每个工作包按主要风险做一个必要检查，通过后停止；详细协作规则见 AGENTS.md、WORKFLOW.md 和 PROMPTS.md。

## 新会话接续

```text
继续 Argus Nexus。项目目录为 C:/D/A_code/Argus Nexus/Argus Nexus。先读项目根目录 AGENTS.md，再读 nexus/HANDOFF.md、nexus/STATUS.md、nexus/COMPATIBILITY.md、nexus/UPDATE-GATE.md、tasks/plan.md 和 tasks/todo.md，核对 git status、git diff 与最近提交。需要了解协作规则时读 nexus/WORKFLOW.md 和 nexus/PROMPTS.md。

Task 1.0—1.14 已完成，实现提交与边界见 nexus/STATUS.md。Task 1.15 已隔离 Nexus 更新信任根（1f024784），开发启动包装器已补上 --test（1c5c92bb），visible/hidden 均通过。2026-12-12 已完成 updater.rs 上游产物与路由的身份绑定（ce4d2603），更新相关定向测试 58 项通过。G1 快捷键默认值准备已在 f9790a29 完成，G2 九语品牌与提示准备已在 c22db9d8 完成，G3 PE 产品属性准备已在 9e84fb74 完成，G4 任务栏附属窗口身份准备已在 ac6ec50e 完成。G5 双身份测试准备已在 5ba65e24 完成，Rust 21 项不同用例、Node 11 项通过，当前未激活断言保留。下一步准备 G6 保持当前契约不变的独立检出验证方案，Nexus 实际构建/启动证据仍待办。活动身份保持 upstreamManifest，渠道保持 Unconfigured；最终切换仍待办，独立源及完整签名/缓存归属留到 Task 1.22。

遵循 AGENTS.md，保留上游历史和文件来源，新增能力优先放独立模块。使用虚构或临时数据；不访问真实用户配置、活动安装目录、真实服务或 PawnIO。活动身份保持 `upstreamManifest`，更新闸门保持关闭。保留签名和版本校验。不推送、不发布、不运行安装器。相关改动连续推进，每个工作包只做一个必要主检查，通过后停止；完成后更新状态、本地提交和交接。
```
