# Argus Nexus 会话交接

新会话先读本文件，再读 `STATUS.md`、`../tasks/plan.md` 和 `../tasks/todo.md`。然后执行 `git status --short --branch`、`git log --oneline -8` 和 `git remote -v`，确认实际工作区没有与记录冲突。

## 固定事实

- 开发目录：`Argus Nexus/` 内层仓库
- 上游：`https://github.com/Ray-lea/Argus.git`
- 上游标签：`v0.8.0`
- 基线提交：`ce337336127e43fd410759c22668ac285636fa7d`
- 基线提交数量：1,657
- 后续提交人：`worlt <2516930419@qq.com>`
- 许可证：`AGPL-3.0-or-later`
- 当前原则：不重写上游历史，不擅自推送，不擅自发布，不连接真实设备

## 恢复顺序

1. 读根目录 `AGENTS.md` 及本次改动所在目录的 `AGENTS.md`。
2. 读本文件、`STATUS.md`、`tasks/plan.md` 和 `tasks/todo.md`。
3. 查看 Git 状态和最近提交，保留已有未提交改动。
4. 读取用户最新消息，把它作为当前任务的最新方向。
5. 先完成已经授权且不依赖用户选择的工作，再提出必要问题。
6. 完成后更新状态、任务清单和接续提示词。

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
- Task 1.2 已完成：[COMPATIBILITY.md](COMPATIBILITY.md) 以 `0854ef1d` 源码复核，已采纳设计并追加 N-005—N-009 决策，未修改应用、安装或发布配置。标识选定为 `dev.worlt.argusnexus`，开发与测试分别按工作区哈希和专属前缀隔离；服务、受保护目录、任务和自动化独立命名。
- 数据策略：不自动扫描或迁走 Argus 数据；设置/偏好显式允许清单复制，分文件备份和有条件撤销。historyDir 和副作用/授权不导入；历史复制到 Nexus 独立只读快照，不调用会删除来源的 move_records，也不把来源交给会重建旧格式的写入器。
- 更新策略：未配置渠道时全部自动/手动检查、镜像代理回退、下载、pending 恢复、安装与下载外壳入口关闭。将来使用真实 Nexus 源及自有签名，产品/架构/渠道/版本说明需纳入签名覆盖；上游公钥不能成为 Nexus 信任根。现在不生成密钥。
- 系统策略：不复用原版服务、grant 和管理员任务；IFEO 他方占用拒绝覆盖，切换先由原程序恢复。卸载默认保留数据，显式清理不删除外部历史、其他账户、原版资源或 PawnIO；恢复失败保留必要工具。驱动并发未验证前拒绝原版服务运行时的 Nexus 内核采样。
- 下一步是唯一任务清单 `tasks/todo.md` 的 Task 1.3，先实施未配置渠道闸门。Task 1.3—Task 1.14 完成保护和前置支持后，Task 1.15 才激活完整 Nexus 身份，随后实施设置与历史导入；每个任务有依赖、验收与检查范围。不要提前批量改名或把预留开发服务当作已获安装授权。
- 本轮只进行源码、Git 与文档检查；实际收尾验证见 [STATUS.md](STATUS.md)。Task 1.21 的安装/管理员/驱动验证须使用真正可丢弃环境；Task 1.22 的远端、签名与发布条件尚未建立，不阻塞前面的本地实施。
- 当前构建与运行测试仍为原版身份。未安装或发布 Nexus 程序，未创建 `origin`；完整工作区测试、安装/升级/卸载及管理员路径仍未覆盖。

## 新会话接续

```text
继续 Argus Nexus。项目目录：C:/D/A_code/Argus Nexus/Argus Nexus。先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、nexus/BASELINE.md、nexus/IDENTITY-INVENTORY.md、nexus/COMPATIBILITY.md、tasks/plan.md 和 tasks/todo.md，再核对 Git 状态。Task 1.2 兼容设计已完成，运行时实现尚未开始。请从 Task 1.3 实现未配置渠道的统一能力闸门，覆盖自动/手动检查、渠道切换、镜像代理、下载、pending 恢复、安装与过期回调，做到网络和安装外壳调用为零；浏览器/公开入口另按 Task 1.4 接续。技术细节由代理处理，按源码和最小充分检查完成本地提交。不要提前切换 Nexus 身份、生成正式密钥、配置或推送远端、开启发布或在开发机运行安装器。保留签名/版本校验、原版数据及上游历史；结束时说明实际结果、验证、剩余事项、建议下一步和接续提示词。
```
