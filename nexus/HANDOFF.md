# Argus Nexus 会话交接

当前优先项是极轻量后台的常驻内存。主窗口销毁与重建、后台组件独立运行、按原尺寸开窗均已接入。不要重复实施这些步骤。

## 接续顺序

1. 在 `C:/D/A_code/Argus Nexus/Argus Nexus` 先读 `AGENTS.md`、本文件、[状态记录](STATUS.md) 和[唯一任务清单](../tasks/todo.md)。
2. 核对 `git status -sb`、`git diff --cached`、`git diff` 和 `git log -8 --oneline`。同一工作区可能有其他流程写入并提交，按实际状态保留成果。用 `node scripts/dev-hold.mjs` 检查开发重建暂停状态。
3. 读[第三阶段拆分记录](ULTRA-LIGHTWEIGHT-PHASE-3.md)和[测量方法](../docs/development/performance.md#托盘与内存)。测试只通过隔离实例与窗口探针，不激活窗口，不改动用户设置。

## 当前状态

- `afddae40`、`772b5940` 完成主窗口生命周期与后台保活，`afe1de3b`、`8f5bdd10` 记录控制和架构。`6fa3044c` 记住常规客户区尺寸，`2f620b40` 支持分组件验收。`e7bb6ca0` 已补齐产品全名。
- 尺寸对照两组布局应答均缩短，私有提交没有明显下降。已核对 100 轮交互、7 种实时配置和 12 轮全组件重建，另跑了 48 轮全组件。`9bf3eed4` 增加分时采样后，另做交替对照和 20 轮全组件复测，隐藏约 7.4 秒时私有提交中位数 91.67 MiB。开发构建和样本编号见状态记录。
- 100 轮交互、7 种实时组件组合、48 轮全组件重建和 16 轮分时内存复测均已记录，详见 `STATUS.md`。全组件稳定后台私有提交中位数 89.62 MiB，私有工作集 9.34–11.62 MiB；默认堆提交中位数 41.29 MiB，GPU 本地用量中位数 20.89 MiB。三类指标分别采集且存在归属重叠。剩余约 90 MiB 尚未精确归因；继续定位 GPUI/DirectX 共享设备与全局分配器。保持所有启用组件和刷新行为。

## 项目基线与工作边界

- 内层仓库保留 Ray-lea/Argus `v0.8.0` 的 1,657 条上游提交及原作者信息，许可为 AGPL-3.0-or-later。对照 [UPSTREAM.json](UPSTREAM.json) 和 [BASELINE.md](BASELINE.md)。本地新提交使用 `worlt <2516930419@qq.com>`。保持 upstream 推送保护，不推送、不发布、不改真实系统设置。
- 活动身份已切换为 `nexus`，更新渠道保持 `Unconfigured`。[Task 1.20](ACCEPTANCE-1.20.md) 已完成普通权限验收。Task 1.21 需要可丢弃 Windows 环境，Task 1.22 等独立发布授权。旧 G6 实验结果见[验证记录](G6-VALIDATION-RESULTS.md)，不沿用当时的临时身份或历史接续提示。
- 按需查阅[阶段计划](../tasks/plan.md)、[兼容策略](COMPATIBILITY.md)、[更新门禁](UPDATE-GATE.md)、[协作流程](WORKFLOW.md)和[提示词](PROMPTS.md)。工具缺失时按本机环境说明加载已有 Rust/MSVC 工具链。
