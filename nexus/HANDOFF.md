# Argus Nexus 会话交接

新会话先读项目根目录 `AGENTS.md`，再读本文件、`STATUS.md`、`COMPATIBILITY.md`、`UPDATE-GATE.md`、`../tasks/plan.md` 和 `../tasks/todo.md`。需要了解协作规则时再读 `WORKFLOW.md` 与 `PROMPTS.md`。随后检查 `git status --short --branch`、`git diff` 和 `git log --oneline -8`，确认实际工作区没有与记录冲突。

## 固定事实

- 开发目录：`Argus Nexus/` 内层仓库
- 上游：`https://github.com/Ray-lea/Argus.git`
- 上游标签：`v0.8.0`
- 基线提交：`ce337336127e43fd410759c22668ac285636fa7d`
- 基线提交数量：1,657
- 后续提交人：`worlt <2516930419@qq.com>`
- 许可证：`AGPL-3.0-or-later`
- 当前原则是保留上游历史，推送与发布按用户明确要求执行，身份和数据隔离依照兼容策略推进。

## 恢复顺序

1. 读根目录 `AGENTS.md` 及本次改动所在目录的 `AGENTS.md`。
2. 读本文件、`STATUS.md`、`COMPATIBILITY.md`、`UPDATE-GATE.md`、`tasks/plan.md` 和 `tasks/todo.md`。
3. 查看 Git 状态、差异和最近提交，保留已有未提交改动。
4. 读取用户最新消息，把它作为当前目标。用户可随时提出新需求，任务清单不构成等待条件。
5. 先完成已经授权且不依赖用户决定的工作。只有实质歧义、破坏性或外部操作等必要事项才提问。
6. 按改动风险选最少且足够的验证，完成后更新状态、任务清单和接续提示词。

## 当前开发身份

本地 Git 已设置为 `worlt` 和 `2516930419@qq.com`。上游远端只用于读取；推送地址已设置为无效保护地址，防止误推送。真正的 Nexus GitHub 远端必须在用户明确确定仓库地址后再配置。

## 本次交接结果

- 阶段 0 完成：来源历史、维护者与版权声明、README、工作流开关、开发流程和全部阶段提示词已保存为本地提交。
- 准备阶段验证见 [VERIFICATION.md](VERIFICATION.md)，Task 1.0 的实际构建与启动证据见 [BASELINE.md](BASELINE.md)。
- Git bundle 和外层入口备份在外层 `archives.local/`，恢复说明与最终提交见该目录的 `README.txt`。bundle 不保存仓库本地配置。
- Task 1.0 完成：固定 Rust `1.100.1-x86_64-pc-windows-msvc` 已安装，已有 MSVC/SDK 已复用；环境加载方式在本机开发环境说明中。Machine/User 环境变量保持原样，自定义 rustup home 未设置默认工具链。不要重复安装工具或重新初始化仓库。
- 构建源码提交为 `60b9abbc`，主程序版本 `0.8.0+1661.g60b9abb`。原版发行构建、辅助程序和窗口探针通过；两轮隔离启动均退出 `0`，前台抢占、被拒绝控制与 panic 均为 `0`，保留 53 张窗口截图。
- 自建测试实例和配置均已清理，原有安装与配置保护核对通过。内层本地归档 `archives.local/2026-12-10/task-1.0/` 保存命令日志、环境加载脚本副本、产物校验值、测试事件与诊断日志。
- Task 1.1 已完成，结果提交 `0854ef1d`：[IDENTITY-INVENTORY.md](IDENTITY-INVENTORY.md) 保存字段当前值、源码位置、直接/兼容/待定/保留分类及关联，盘点依据提交为 `7c37ead8`。
- 核心关联：productName 和 publisher 参与安装注册；identifier 关联数据、单实例、窗口与自动化；服务和助手日志还有独立硬编码；安装维护钩子只接受原版 id；更新源、公钥及已缓存安装包不会因改名自动隔离。
- Task 1.2 已完成，结果提交 `8de79591`：[COMPATIBILITY.md](COMPATIBILITY.md) 以 `0854ef1d` 源码复核，已采纳设计并追加 N-005—N-009 决策，当时未修改应用、安装或发布配置。标识选定为 `dev.worlt.argusnexus`，开发与测试分别按工作区哈希和专属前缀隔离；服务、受保护目录、任务和自动化独立命名。
- 数据策略：不自动扫描或迁走 Argus 数据；设置/偏好显式允许清单复制，分文件备份和有条件撤销。historyDir 和副作用/授权不导入；历史复制到 Nexus 独立只读快照，不调用会删除来源的 move_records，也不把来源交给会重建旧格式的写入器。
- 已采纳的更新策略：未配置渠道时全部自动/手动检查、镜像代理回退、下载、pending 恢复、安装与下载外壳入口关闭。应用内闸门已由 Task 1.3 实施，Task 1.4 已完成公开入口隔离。将来使用真实 Nexus 源及自有签名，产品/架构/渠道/版本说明需纳入签名覆盖；上游公钥不能成为 Nexus 信任根。现在不生成密钥。
- 系统策略：不复用原版服务、grant 和管理员任务；IFEO 他方占用拒绝覆盖，切换先由原程序恢复。卸载默认保留数据，显式清理不删除外部历史、其他账户、原版资源或 PawnIO；恢复失败保留必要工具。驱动并发未验证前拒绝原版服务运行时的 Nexus 内核采样。
- Task 1.3 已完成，实现提交 `80ef2e9f`，证据见 [UPDATE-GATE.md](UPDATE-GATE.md)。当前 distribution 固定 Unconfigured，用户设置和 CI 开关不能开启。初始化、检查、源选择、下载、回调、缓存恢复、安装与重启标记共用闸门；禁用时内存 Ready 和旧代次失效，磁盘设置、缓存与旧标记保留。签名、版本和反链接校验保留，更新卡片九语提示与禁用控件已实现。
- 本轮 58 项相关 Rust 测试、格式、主程序开发构建、九语及行为文档检查通过。最终两轮隔离窗口共 5 张有效截图，2 项布局和 4 项控件断言通过；网络/安装启动注入计数为零，窗口退出码均为 0，前台抢占、拒绝控制、stderr 和残留测试配置均无异常。构建版本 `0.8.0+1664.g8de7959` 来自起始 HEAD 加本轮源码，不是实现提交号。
- Task 1.4 已完成，实现提交 `b99c2360`。`resources/nexus-public-links.json` 中所有 Nexus 地址保持空值；各浏览器入口要求显式、有效的 HTTPS 配置，缺失时界面隐藏或禁用，命令层拒绝调用外壳。Argus 上游仓库、QQ 群和 Telegram 频道保留并明确标注。
- Task 1.4 的 argus-app 测试 163 项通过、10 项忽略，更新器相关测试 35 项通过；主程序构建、格式、九语检查、依赖清单检查及 `about-links`、`ai-access`、`portable-notice` 隔离窗口步骤通过。更新闸门、签名覆盖与版本校验保留。
- Task 1.5 已完成，实现提交 `6ea18588`。`resources/nexus-identity.json` 是 Rust 与 Node 共用的正式、开发和测试身份契约，定义路径、服务、安装和受保护根派生规则。活动身份来源仍为上游清单。
- Task 1.5 的上游源码改动仅接入 `crates/argus-app/src/config.rs` 与 `src-gpui/src/lib.rs`，保留原版 `resources/app.json`、内部包名和上游历史。更新仍固定 Unconfigured，签名与版本校验保留。
- Task 1.5 验证：`cargo fmt --all --check`、`cargo test --locked -p argus-app --lib`（169 项通过、10 项忽略）、`cargo check --locked -p argus --bin argus`、三份 Node 文件的 `node --check`，以及身份、开发数据和测试目录相关 Node 测试（11 项）通过。路径测试只使用虚构根目录。资源配置 Biome 检查通过并检查 1 个文件；Biome 忽略 `scripts/`，定向脚本检查报告 0 个文件并退出 1，因此没有脚本 lint 通过结果。没有访问真实用户配置或活动安装目录。
- Task 1.5.1 已完成，实现提交 `8a865441`。新增独立历史归属模块和应用适配，owner 绑定 Nexus 产品标识、完整实例 id、用途及布局版本。仅 Nexus 活跃身份启用核验；当前上游身份仍然生效。
- Nexus 启动、选目录、移动、日记录、观察数据和保留清理都验证 owner。拒绝认领带原版 marker 或无法核验既有归属的目录、不同实例和新布局，拒绝父子目录与 Windows 重解析点路径别名；非空自定义父目录使用 `Argus Nexus History` 子目录，空目录可明确选用。原版模式对 owner 文件保持不知情，原有 marker 行为及 ARGH v3/v4 格式保留。
- Task 1.5.1 验证：历史模块 95 项通过、4 项忽略；argus-app 单元测试 171 项通过、10 项忽略；主程序 `cargo check`、Rust 格式检查、差异空白检查和 Conventional Commit 检查通过。测试仅操作虚构/临时目录，没有读取真实用户配置或活动安装目录；没有运行完整工作区测试、启动程序或安装器。
- 更新闸门、`resources/app.json`、签名与版本校验、依赖锁文件及安装器均未改。没有生成正式密钥、配置或推送远端、发布或运行安装器。
- 完整验证未全绿：工作区测试有 2 项启动项/任务栏测试失败，4 个卸载 smoke 子测试以临时程序退出码 101 失败；两个无关录制型 UI 步骤因 `record` 探针参数错误未完成。自动验证器内的裸 `pnpm` 不可发现，固定 Rust 工具链未安装 Clippy；其余相关检查使用 Corepack 入口补跑。详情见 [STATUS.md](STATUS.md)。
- Task 1.4 同时将上游跟进规则写入根 `AGENTS.md`：保留历史与文件来源、优先独立模块、限制原文件接入点、按功能提交，并在同步上游后复核接缝和隔离回归。
- 固定 minimal Rust 工具链经核实后补装同版本 rustfmt，本机环境说明已同步；没有切换默认工具链或持久 PATH，不要因此重装整个工具链。
- 下一步是唯一任务清单 `tasks/todo.md` 的 Task 1.6，同步 Node 启动与清理保护，按完整 Nexus 身份限制开发数据及测试目录。Task 1.3—Task 1.14 完成保护和前置支持后，Task 1.15 才激活完整 Nexus 身份，随后实施设置与历史导入；每个任务有依赖、验收与检查范围。不要提前批量改名或把预留开发服务当作已获安装授权。
- 实际收尾验证见 [STATUS.md](STATUS.md)，本轮原始证据保存在内层 `archives.local/2026-12-10/task-1.3/`。Task 1.21 的安装/管理员/驱动验证须使用真正可丢弃环境；Task 1.22 的远端、签名与发布条件尚未建立，不阻塞前面的本地实施。
- 当前构建与运行测试仍为原版身份。未安装或发布 Nexus 程序，未创建 `origin`；工作区全量测试已有两项失败，安装/升级/卸载实机及管理员路径仍未验收。
- 协作流程、验证分级和分阶段提示词见 [WORKFLOW.md](WORKFLOW.md) 与 [PROMPTS.md](PROMPTS.md)。用户不需要填写技术需求卡，也不需要等任务清单完成才能提出目标。

## 新会话接续

```text
继续 Argus Nexus。项目目录为 C:/D/A_code/Argus Nexus/Argus Nexus。先读项目根目录 AGENTS.md，再读 nexus/HANDOFF.md、nexus/STATUS.md、nexus/COMPATIBILITY.md、nexus/UPDATE-GATE.md、tasks/plan.md 和 tasks/todo.md，核对 git status、git diff 与最近提交。需要了解协作规则时读 nexus/WORKFLOW.md 和 nexus/PROMPTS.md。

Task 1.5.1 已完成，实现提交 8a865441，交接记录提交 65d6db09。当前活动身份来源仍为上游清单，Nexus 身份配置与历史归属适配尚未激活，更新闸门保持关闭。若我没有提出新的目标，请从唯一任务清单的 Task 1.6 开始，同步 Node 启动与清理保护，按完整 Nexus 身份限制开发数据和测试目录。任务清单只安排工作顺序，我可以随时提出新需求。

遵循 AGENTS.md 的上游跟进规则，保留历史、作者信息和文件来源，新增能力优先放独立模块，只改少量明确的上游接入点。使用虚构或临时目录验证，不读取或写入真实用户配置及活动安装目录。保留原版历史格式、更新闸门及签名和版本校验。不生成正式密钥，不配置或推送远端，不发布或运行安装器。按改动风险选择最少且足够的验证，完成状态与任务更新、本地提交和交接，并说明实际检查、限制和建议下一步。
```
