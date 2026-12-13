# Argus Nexus 会话交接

当前优先项是极轻量后台的常驻内存。主窗口销毁与重建、后台组件独立运行、按原尺寸开窗均已接入。不要重复实施这些步骤。

## 接续顺序

1. 在 `C:/D/A_code/Argus Nexus/Argus Nexus` 先读 `AGENTS.md`、本文件、[状态记录](STATUS.md) 和[唯一任务清单](../tasks/todo.md)。
2. 核对 `git status -sb`、`git diff --cached`、`git diff` 和 `git log -8 --oneline`。同一工作区可能有其他流程写入并提交，按实际状态保留成果。用 `node scripts/dev-hold.mjs` 检查开发重建暂停状态。
3. 读[第三阶段拆分记录](ULTRA-LIGHTWEIGHT-PHASE-3.md)和[测量方法](../docs/development/performance.md#托盘与内存)。测试只通过隔离实例与窗口探针，不激活窗口，不改动用户设置。

## 当前状态

- `afddae40`、`772b5940` 完成主窗口生命周期与后台保活，`afe1de3b`、`8f5bdd10` 记录控制和架构。`6fa3044c` 记住常规客户区尺寸，`2f620b40` 支持分组件验收。`e7bb6ca0` 已补齐产品全名。
- 尺寸对照两组布局应答均缩短，私有提交没有明显下降。已核对 100 轮交互、7 种实时配置和 12 轮全组件重建，另跑了 48 轮全组件。`9bf3eed4` 增加分时采样后，另做交替对照和 20 轮全组件复测，隐藏约 7.4 秒时私有提交中位数 91.67 MiB。开发构建和样本编号见状态记录。
- `b96b5103` 缩小亚像素字形首张页，全组件新旧各 12 轮交替对照，隐藏约 7.4 秒私有提交中位数 91.57 → 87.89 MiB，GPU 本地用量 21.39 → 17.89 MiB。17 张截图逐像素一致。`e2f5ae84` 为图集、交换链、绘制缓冲区关联 HWND。用 `node scripts/tray-rebuild.mjs 3 --components --memory` 复测，另开 `ARGUS_GPUI_DIAGNOSTICS=1` 定位资源，比较速度时关闭。
- 两轮连续隐藏均超过 5 分钟，各 308 个连续样本。第二轮作业私有提交 81.54–82.09 MiB，私有工作集 8.23 → 10.47 MiB，恢复应答 287.20 ms。首轮与编译重叠，恢复应答 1420.58 ms。详见状态记录和内层 `archives.local/2026-12-13/p3-pages/`。长测作业合计与重建主进程读数分开统计。
- `ce5eee21`、`ff456d98` 已完成首帧合并。启动与 3 轮重建的调整次数 11 → 5，布局应答中位数 172.5 → 172 ms。另测重建峰值 109.10 → 111.70 MiB，未见下降。旧版 738 秒长测、编译负载与回归数据见[状态记录](STATUS.md)和内层 `archives.local/2026-12-13/p3-chain/`。
- `b7449aa1` 无 GPUI 窗口约 3 秒后释放共享设备，`b57c67dc` 增加 `--check-device` 和 `--software-rendering`。托盘、任务栏、历史开启且无桌面监控时，新旧各 6 轮，7.4 秒私有提交 78.14 → 54.05 MiB，布局应答 157 → 219.5 ms。另各 1 轮 60 秒为 77.59 → 38.39 MiB。全组件保留设备。硬件和软件、独立设备实验与原始证据见[状态记录](STATUS.md)和内层 `archives.local/2026-12-13/p3-device/`。
- 下一步核对重建后私有工作集 45.18 → 65.16 MiB 的回落时间和反复冷恢复稳定性，分开统计有无桌面监控。保留共享设备保护、原适配器、启用组件和刷新行为。不要把设备相关差值全部归给驱动。

## 项目基线与工作边界

- 内层仓库保留 Ray-lea/Argus `v0.8.0` 的 1,657 条上游提交及原作者信息，许可为 AGPL-3.0-or-later。对照 [UPSTREAM.json](UPSTREAM.json) 和 [BASELINE.md](BASELINE.md)。本地新提交使用 `worlt <2516930419@qq.com>`。保持 upstream 推送保护，不推送、不发布、不改真实系统设置。
- 活动身份已切换为 `nexus`，更新渠道保持 `Unconfigured`。[Task 1.20](ACCEPTANCE-1.20.md) 已完成普通权限验收。Task 1.21 需要可丢弃 Windows 环境，Task 1.22 等独立发布授权。旧 G6 实验结果见[验证记录](G6-VALIDATION-RESULTS.md)，不沿用当时的临时身份或历史接续提示。
- 按需查阅[阶段计划](../tasks/plan.md)、[兼容策略](COMPATIBILITY.md)、[更新门禁](UPDATE-GATE.md)、[协作流程](WORKFLOW.md)和[提示词](PROMPTS.md)。工具缺失时按本机环境说明加载已有 Rust/MSVC 工具链。
