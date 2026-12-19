# 更新渠道状态与安全闸门

日期：2026-12-10，进展更新：2026-12-19。

> **2026-12-19 状态更新**：Argus Nexus 已切换为 **纯 GitHub Releases + 免费代理（零服务器成本）** 独立更新渠道：
>
> - `argus_app::config::distribution()` 在 `ActiveIdentitySource::Nexus` 下返回 `Distribution::Configured`（`UpstreamManifest` 仍为 `Unconfigured`）。
> - `resources/nexus-update.json` 已写入离线生成的 Nexus 独立双公钥（Ed25519 minisign 指纹 `CAA09BBFEF003E66` + ML-DSA-65 密钥 ID `c6c1b05fee72b9dd`，`pqRequired: true`）；私钥保存在仓库外 `../archives.local/nexus-release-keys/`，不进入 Git 历史。
> - `src-gpui/src/updater.rs` 中 Nexus 的 `ReleaseProduct` 指向 `https://github.com/worlt/argus-nexus`、`mirror: None`（跳过上游官方镜像，自动走 GitHub 直连与免费代理）、安装包前缀 `"Argus Nexus"`；隔离测试模式（`test_mode`）继续禁止更新联网。
> - 以下正文保留早期 Task 1.3 / 1.15 阶段的设计与验证历史记录。

Task 1.3 在 `8de79591` 之后实施，实现提交为 `80ef2e9f`，范围为应用内更新。产品身份仍是原版，公开下载、仓库与反馈链接另由 Task 1.4 处理；本任务不建立正式发布源。

## 实现边界

`argus_app::config::distribution()` 当前固定返回 `Distribution::Unconfigured`。没有可由用户设置、环境变量、应用标识或 CI 开关开启的配置分支；未来须完成本产品源、路由、产物和自有信任链后另行实现。`resources/app.json` 的上游元数据和公钥保留用于基线与校验，不构成 Nexus 更新授权。

Task 1.15 的实现提交 `1f024784` 将运行时签名信任集绑定到活动身份。`upstreamManifest` 继续读取 Argus updater 公钥；Nexus 身份使用空信任集，并且不读取 Argus updater 配置。没有 Nexus 自有公钥时验签失败关闭。活动身份仍为 `upstreamManifest`，distribution 仍固定为 `Unconfigured`。

2026-12-12 实现提交 `ce4d2603` 补充 `updater.rs` 产物与路由身份绑定：上游仓库、镜像和安装包前缀只在 `UpstreamManifest` 下提供。Nexus 身份未配置发布产品时，候选源为空，清单/安装包地址构造失败，缓存文件名为空；直接构造来源也不会回退到上游。上游路由规则、文件名、清单字段 `argus` 和签名协议保留。更新相关定向测试 58 项通过，包含 Nexus 无回退、上游原行为与既有门禁/签名/缓存回归。该元数据选择不能开启 distribution，未来 Nexus 渠道仍须另行实现完整源、产物归属与签名策略。

所有宿主入口共用 `updater::require_enabled`：初始化和工作线程、自动/手动检查、设置命令、每个清单来源、下载尝试、进度/完成回调、缓存保存与恢复、安装和安装器启动、隐藏重启标记。底层传输在创建客户端前也检查同一 distribution 能力。保存的 `updateCheck=true` 不改变能力判断。

禁用时清空内存中的版本、说明、进度和 Ready 对象，并使任务代次失效；已等待恢复的检查可直接结束，旧回调不能重新发布安装入口。缓存和重启标记保持原样，不读取为 Ready，也不写入或清理当前原版身份下的缓存。

设置卡片显示九语禁用原因，自动检查显示关闭，通道、线路和代理控件不可用。命令层独立拒绝，不能依赖控件状态绕过；原有用户选择保留在文件中，禁用期间不因设置命令改写。通知和本地更新说明偏好继续可用。

版本、签名、二次验签、固定文件句柄、最终路径和反链接检查保留；安装器启动前还再次拒绝不高于当前程序的版本。新包写入缓存时固定当前任务代次，防止旧下载在渠道 reset 后重建缓存。

## 实际验证

在已核实的 Rust `1.100.1-x86_64-pc-windows-msvc`、现有 MSVC/SDK 和项目 Node 环境中执行。Rust 测试使用 `ARGUS_LOCALE=en-US`，只用临时目录及独立测试根。

| 检查 | 实际结果 |
| --- | --- |
| `cargo test --locked -p argus --lib update` | 53 项通过，0 失败；包含新增闸门测试及既有签名、版本、状态机、大小限制和反链接测试 |
| `cargo test --locked -p argus-app --lib config::` | 4 项通过，0 失败 |
| `cargo test --locked -p argus --lib settings_unread_at_start_hold_back_what_they_decide` | 1 项通过，0 失败 |
| `cargo fmt -p argus -p argus-app --check` | 通过 |
| `cargo build --locked -p argus --bin argus` | 通过，退出码 0，耗时约 177 秒 |
| `corepack pnpm i18n` | 九语各 3,035 个键，通过 |
| 九份语言文件的 Biome 检查 | 通过，无自动修改 |
| 行为文档检查 | 两份文档结构、链接和排版通过；1,365 个文件的 docs 引用通过 |
| 交接资料检查 | 8 份内部资料的结构和链接通过；1,366 个文件的 docs 引用通过，内部资料不适用 AutoCorrect |
| 更新卡片窗口检查 | 两轮通过，5 张有效截图；布局与禁用控件断言通过，详见下文 |

新增注入测试覆盖 stable/beta、自动/直连/自定义代理、全部镜像和代理候选、保存的 true、手动命令、伪造 Ready、等待恢复、过期回调、已有缓存及安装器入口。断言清单请求、下载、安装器启动和重启标记消费次数均为 `0`；缓存哨兵、设置文件和旧重启标记字节不变。直接调用底层下载也在创建客户端前被拒绝。

开发构建显示版本 `0.8.0+1664.g8de7959`，由本轮起始 HEAD 加工作区实现源码生成；该构建元数据不是实现提交号。使用现有窗口探针、独立测试标识和临时根，只捕获自建窗口，不激活窗口或截取桌面。

| 最终窗口轮次 | 实际结果 |
| --- | --- |
| `nexus-update-gate-live-final-20261210` | 保存自动检查为 true，核对中文深/浅色、英文深色及英文窄窗口；4 张截图、2 项布局断言通过 |
| `nexus-update-gate-fixture-20261210` | Disabled fixture 点击自动检查、通道、线路与代理控件，未发送设置更新命令；1 张截图、4 项断言通过 |

两轮退出码均为 `0`，focusViolations、refused 和残留测试配置均为 `0`，stderr 为空。已查看中文深浅色、英文窄窗口和控件截图，禁用原因文字完整。初轮窄窗口定位偏离更新分组，补充定位步骤后重跑；以上最终轮次才作为窄窗口证据。

初次测试编译遇到新增函数与现有布尔变量同名的问题，修正后以上测试通过。原工具链为 minimal 安装，核实缺少 rustfmt 后仅补装同一固定工具链的该组件；全局环境说明已更新，没有修改默认工具链或持久 PATH。

原始命令、日志和本地窗口检查资料保存在内层忽略目录 `archives.local/2026-12-10/task-1.3/`。

## 限制与后续

本任务没有运行安装器、操作真实服务、管理员任务、IFEO 或驱动，也没有生成正式密钥、改版本、配置远端、推送或开启发布。相关测试不能替代 Task 1.21 的可丢弃环境安装和特权验收。

2026-12-11 Task 1.7 补充测试身份隔离：初始化更新状态时不查询已安装映像，测试宿主命令拒绝更新操作；固定 Unconfigured、签名、版本及缓存校验继续保留。安装状态查询的注入测试与临时根最小隔离启动通过，完整记录见 [STATUS.md](STATUS.md)。

Task 1.3 未运行完整 Rust 工作区测试、全部界面步骤或跨系统验证。当前无可用的 Configured 渠道；未来启用前仍须完成产品/架构/渠道/版本签名绑定、Nexus 自有信任根、路由与缓存归属拒绝测试。Task 1.4 可选公开入口、Task 1.8 服务/目录隔离、Task 1.9 管理员授权隔离、Task 1.10 自动化/诊断隔离、Task 1.11 IFEO 归属检查、Task 1.12 安装注册与目标目录约束、Task 1.13 安装后已有 Nexus 副本维护及 Task 1.14 限定卸载与数据删除范围已完成，当前下一项为 [Task 1.15](../tasks/todo.md) 激活完整 Nexus 身份。活动身份仍来自上游清单，更新闸门仍关闭。

2026-12-11 Task 1.15 的身份信任隔离定向验证通过：原生宿主签名测试 6 项、Unconfigured 门禁测试 1 项。当前活动身份仍为 `upstreamManifest`，更新闸门仍关闭；独立测试根构建与启动、产品硬编码交叉路径复核和身份最终切换仍待完成。
