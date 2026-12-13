# Task 1.20：普通权限并存与导入验收矩阵

验收日期：2026-12-13。本文件汇总 [兼容策略](COMPATIBILITY.md) 在普通权限与隔离测试环境下的本地验收矩阵，复用 Task 1.3—Task 1.19 及 G6 独立树验证中仍有效的证据，并记录在当前已激活 `Argus Nexus` 主树上补齐的回归、开发构建与隔离窗口验收结果。

## 1. 验收范围与构建元数据

- **活动身份**：`resources/nexus-identity.json` 的 `activeIdentitySource` 为 `nexus`（`Argus Nexus` / `dev.worlt.argusnexus`）。
- **更新渠道**：固定为 `Distribution::Unconfigured`，Nexus 运行时更新信任根为空，不读取 `resources/app.json` 的上游公钥。
- **本轮开发构建**：`cargo build --locked --offline -p argus --bin argus`（退出码 0，0 警告），实际 PE 元数据为 `ProductName=Argus Nexus`、`FileDescription=Argus Nexus`、`CompanyName=Argus Nexus contributors`、`LegalCopyright=© 2026 Argus contributors`、`ProductVersion=0.8.0+1738.g6487dbe`。
- **代码架构回归**：本轮验收发现并修复了 `src-gpui` 中 `app_command` 与 `commands` 之间由设置导入回复类型引入的模块依赖环，已将回复数据结构移回 `app_command.rs` 并由 `commands/settings_import.rs` 重新导出，`scripts/tests/module-cycles.test.mjs` 恢复全绿。

## 2. 普通权限并存与导入验收矩阵

| 验收维度 | 覆盖情形 | 证据来源与结果 | 状态 |
| --- | --- | --- | --- |
| 身份与目录隔离 | 正式/开发/测试身份派生、双工作区隔离、测试清理仅接受活动产品精确测试 id、跨产品拒绝 | 本轮 `node --test` 36 项通过（含 `nexus-identity`、`dev-data`、`owned-test`、`g6-evidence`、`module-cycles`）；本轮 `argus-app --lib` 197 项通过（10 忽略） | 通过 |
| 单实例锁与多进程并存 | 开发/发行同路径与跨路径顺序竞争、同时抢首锁、首实例自然退出后接管、异 id 独立接收窗口 | 复用 G6 独立桌面竞争实测（[G6 验证记录](G6-VALIDATION-RESULTS.md)）：全部进程退出码 0、前台违规 0、四哨兵哈希不变、测试目录精确清理 | 通过 |
| 托盘与任务栏附属窗口 | 测试身份托盘 GUID/HWND 稳定注册；任务栏附属窗口类名与标题按产品分流、高 DPI 仿宿主附着/跟随/恢复 | 复用 G6 托盘观测与本轮 `argus --lib` `shell::taskbar::identity::tests`（3 项）+ `classic_bar_`（3 项）通过 | 通过 |
| 快捷键、自动化与诊断隔离 | Nexus 默认关闭全局快捷键且保留显式选择；自动化管道按产品/实例/会话/SID 隔离、MCP 显示 `argus-nexus`；日志与反馈入口指向当前实例 | 本轮 `argus-app --lib` 覆盖（含 `automation` 39 项与快捷键/设置往返）；复用 Task 1.10 `argus-service` 用户管道 4 项 | 通过 |
| 自定义历史与写入归属 | `.argus-nexus-owner.json` 归属核验、`active-history` 与 `imported-snapshot` 隔离、跨产品/跨实例目录拒绝、开发/发行虚构历史写盘读回 | 本轮 `argus-app --lib` 覆盖归属与目录边界；复用 G6 开发/发行窗口虚构历史写盘实测（范围、CPU 与完整 Nexus owner 读回通过） | 通过 |
| 设置与偏好导入事务 | 只读限长解析（4 MiB）、允许清单与排除项（不含 `window`/`historyDir`/`update*`/副作用/机器项）、0.5+ 内存偏好迁移、每文件独立事务/备份/并发哈希核对/中断恢复/条件撤销 | 本轮 `argus-app --lib` `settings_import::tests`（8 项）与 `argus --lib` `commands::settings_import::tests`（1 项）通过 | 通过 |
| 历史快照复制与只读查看 | v3/v4 白名单复制、反链接/父子目录/活动迁移/观察文件/v2 拒绝、来源 SHA-256 不变、`imported-snapshot` 隔离、staging 恢复、历史页 5 个只读端口、跨源过期回复丢弃与不合并日期 | 本轮 `argus-app --lib` `history_import::tests`（4 项）、`argus --lib` `commands::history_snapshots::tests`（1 项）与 `history::state::tests`（12 项）通过 | 通过 |
| 更新闸门与公开入口 | `Unconfigured` 下保存 `true`/手动检查/改渠道/缓存恢复/安装/浏览器入口全禁用、无上游回退、空 Nexus 信任根、`settingsUnread` 优先级高于渠道未配置 | 本轮 `argus --lib` `updater`（41 项）+ `update_signature`（6 项）通过；复用 G6 开发/发行更新门禁与 `settings unread` 宿主观测 | 通过 |
| 九语本地化与隔离窗口运行 | 9 种语言键集与占位符完整；当前主树开发构建在绝对临时根下启动、渲染与精确清理 | 本轮 `node scripts/i18n.mjs`（9 语各 3,112 键）通过；`ui-shots.mjs task-1-20-acceptance`（`dev.worlt.argusnexus.test.task-1-20-acceptance`）6 张捕获 + 1 项点击断言通过、前台违规 0、临时根已清理 | 通过 |

## 3. 原版保护与清理核对

- 本轮所有测试与窗口检查均使用虚构数据或绝对临时目录，未访问真实用户配置、真实历史目录、活动安装目录、系统服务、管理员任务计划、系统 IFEO 或 PawnIO。
- 隔离窗口检查结束后，临时根 `target/tmp/task-1-20-acceptance` 与测试实例目录已清理，前台违规为 0。

## 4. 覆盖限制与保留事项

以下高风险或需要外部环境的项目**未在普通权限开发机验收**，如实保留至后续阶段：

- **Task 1.21（可丢弃 Windows 环境安装与系统集成）**：
  - NSIS 真实安装/升级/原位降级拒绝/卸载（默认保留与显式清理、多账户共享引用、安装目标目录冲突与子事务失败恢复）。
  - 真实 SCM 特权服务注册、管理员任务计划注册与撤销、真实系统 IFEO 替换/恢复及冲突保护。
  - 原版 Argus 服务运行时与 Nexus 传感器的真实 PawnIO 并发访问实测。
  - 真实 Explorer 任务栏附着、托盘点击/Explorer 重启恢复、进程强制终止后的 abandoned mutex 恢复，以及未模拟化的真实后台采集/保留期维护链路。
- **Task 1.22（独立发布渠道与签名）**：
  - 独立 Nexus 远端/发布源、Ed25519/minisign 与 ML-DSA-65 自有密钥生成（Git 外保存）、Windows 代码签名、以及启用 `NEXUS_*_ENABLED` 门禁。
