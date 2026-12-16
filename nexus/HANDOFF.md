# Argus Nexus 会话交接

## 2026-12-16 Task 1.21 接续更新

确认 `origin/main` 与本地都在 `df301a7e`；GitHub 上更新的 `dec6d37c` 属于上游 `Ray-lea/Argus`，不要误当作 Nexus 远端提交。Nexus 最近一次完整验收仍为 Actions `49713144262`，全部 7 个作业通过，coverage 明确记录 `fullTaskAccepted=false`。

本轮确认安装目录拦截逻辑和 3 项定向单测已存在，新增工作流矩阵项 `install-conflict`，将在临时 Windows 运行器中对 `Program Files\Argus` 进行真实安装拒绝验证并保留标记文件对照。YAML、PowerShell 语法、3 项 `argus-app` 定向测试和 `git diff --check` 通过。尚未在 Actions 实测，相关改动与记录尚未提交。下一步检查最终差异，提交并推送，然后手动启动 Task 1.21 Actions，核对新场景报告及其他作业结果。若新场景成功，再更新验收表；Task 1.21 仍受拆分令牌、降级包、显式数据清理、恢复失败、多账户/多副本、IFEO 冲突与 PawnIO 硬件条件等限制。

## 2026-12-16 Task 1.21 当前接续

最新验收为 GitHub Actions 运行 `49713144262`，提交 `df20de5c`，全部 7 个作业通过。新增的首次安装场景确认安装程序和卸载项正常，安装没有改动服务、管理员任务、任务管理器 IFEO 或 Nexus 用户数据目录，且测试后卸载清理成功。构建、升级与普通卸载、双产品并存、特权服务、任务管理器 UI 就绪握手、IFEO 恢复和 live-tests 均通过。live-tests 10 组的 34 项通过；额外临时普通账户撤销测试也通过，账户创建、测试退出码 0 和账户删除均有报告记录。

普通账户测试在原有管理员 live-tests 组之外单独启动，所以原汇总仍诚实地将标准权限组列为跳过。拆分令牌测试也跳过，因为托管运行器没有可交互的 UAC 分拆令牌桌面。首次安装运行器没有预置 Argus 用户数据，未启动应用，因此没有验证已有 Argus 数据导入兼容性。coverage 报告仍将 `fullTaskAccepted` 记为 `false`。剩余缺项包括版本降级、显式清理界面、完整冲突与恢复矩阵、多账户/多副本、他方 IFEO 冲突和恢复失败，以及双服务 PawnIO 硬件条件。

普通账户测试工作流先后修正了 Cargo 实际测试程序路径和 Windows 账户名长度问题；前两次失败都有真实报告，没有记为通过。首次安装场景的工作流提交 `df20de5c` 已推送，运行 `49713144262` 的实测通过。完整证据以及尚有限制见 [状态记录](STATUS.md) 与 [验收矩阵](ACCEPTANCE-1.21.md)。本轮进度文档改动待提交推送。未发布 Release、未签名、未部署网站，Direct3D 专项保持收口。

## 2026-12-15 Task 1.21 当前接续

最新代码提交 `42e88da0` 已推送到 `origin/main`。GitHub Actions 运行 `49557642113` 全部作业通过。特权报告确认任务管理器 UI 已完成就绪握手、IFEO 已恢复、Nexus 服务已删除。旧运行 `49547923656` 虽显示工作流成功，实际 UI 在握手前退出，旧脚本只检查进程而误判；该结果不作为通过证据。

本次修复将 Nexus 身份显式传给任务管理器 UI，并把特权冒烟验收改成等待真实握手完成。电脑端 Release 构建、`argus-service` 二进制检查、任务管理器握手单测及 27 项 Node 定向测试通过。完整 `argus-service` 测试有 295 项通过、25 项忽略、1 项目录固定测试失败，单项复跑仍失败。全仓库格式检查也报告多处未改文件的既有格式差异。

Task 1.21 仍未全部验收。最新 live-tests 有 10 个组通过、34 项测试通过，标准账户和拆分令牌两组各跳过 1 项。降级包、显式数据清理、完整冲突/失败恢复、多账户与多副本撤销、他方 IFEO 冲突和双服务 PawnIO 等缺口仍保留。Release、签名和网站部署均未进行。详细结果及 Actions 制品编号见 [状态记录](STATUS.md) 和 [验收矩阵](ACCEPTANCE-1.21.md)。

2026-12-15 已完成 GitHub Actions 实际验收运行 `49526231564`。构建、同产品升级与普通卸载、两种 Argus/Nexus 并存顺序和可运行 live-tests 组通过。特权服务安装、更新和授权修复通过，但任务管理器替换在两次尝试中都因托管运行器的 `uiNotReady` 失败。当前是部分验收通过，Task 1.21 不得标记完成。报告制品已保留，Direct3D 专项继续保持收口。

2026-12-15 继续 Task 1.21，新增 [验收矩阵与执行边界](ACCEPTANCE-1.21.md)，修复 live-tests 把明确 `ignored` 的测试误判为通过的问题，相关 Node 测试 27 项通过。本机没有 argus-lab 配置或可丢弃 Windows 环境，GitHub Actions 已承担本轮可执行的真实验收。保留全部现有改动，不发布。Direct3D context 快照专项已收口，下文诊断记录仅供查阅，不作为继续追逐的待办。

2026-12-15 已完成 Task 1.21 的电脑端只读准备。机器冒烟公共入口现在按活动 Nexus 身份派生正式标识、卸载项、服务名和受保护目录，20 项定向 Node 测试及 3 个脚本语法检查通过。NSIS 和可丢弃 VM 均不可用，本轮没有运行安装器、特权服务、任务计划、IFEO 或驱动测试。Task 1.21 仍未完成。

最新进展见 [状态记录](STATUS.md) 首节。2026-12-15 已在隔离测试窗口完成硬件/软件渲染切换验证，6 组恢复请求、应答和恢复后首次成功提交通过 PID、HWND、buildId、requestId 闭合关联；renderer drop begin/end 也有同一进程与构建的直接事件。完整记录和未解决边界见 `nexus/STATUS.md` 首节，原始步骤结果位于 `target/native-validation/steps-hardware-acceleration/`。后续合成路径改动继续使用 `--check-gpu-growth`，窗口诊断使用按关闭/唤醒划分的生命周期判断。原始合成证据位于 `archives.local/2026-12-14/p3-composed/`。

2026-12-15 已补全只读 Direct3D context 快照的资源候选、绑定状态对象与 DirectComposition 外层对象分类，涵盖图表滤镜 buffer、DSV 底层纹理及 D3D11.1 VS/PS constant-buffer 范围 getter。静态检查结果和运行时证据边界见 `nexus/STATUS.md` 首节。继续禁止 ClearState、Flush 和解绑 API，不操作设备。

滤镜 owner 与 DSV/`om-dsv` 的运行时 COM identity 命中是专项诊断证据，不阻塞 Argus 正常使用或后续开发。当前电脑未提供可复用的 `supported=true` 图表准入样本，不再要求开启 HAGS、修改注册表、更新驱动或寻找第二台电脑；后续代理不得把这项缺口当作产品可用性阻塞。已有 context identity `0x1c14ca68040`、DSV 底层纹理候选 `0x1c17164bc00` 和只读安全边界仍按事实保留。

共享 immediate context 的安全单窗口解绑边界仍未证明。2026-12-15 的 4 轮只读复测中，辅助 renderer 销毁时读到另一个存活 HWND 的 `global-params-buffer` 与 `batch-buffer-0` 绑定，描述大小分别为 64 字节和 65536 字节。不要对单窗口 drop 使用全局 `ClearState`，也不要加入未经证明的解绑逻辑。原始输出见 `target/native-validation/context-handoff-main-live-2026-12-15.log`。

本轮通过测试步骤开关应用内硬件加速来触发安全的运行中设备切换，没有模拟设备移除或更改系统显卡设置。6 组恢复事件身份一致，详情、首次呈现时间和辅助窗口绑定对象归属见 `nexus/STATUS.md` 首节。不得操作真机。

已完成同一 release SHA 的组件归属补测：仅桌面监控与仅托盘组各 4 轮，10 秒 `windowGone` 后扩展采样的私有提交中位数约 86.68/34.05 MiB，默认堆 36.96/24.26 MiB，GPU 本地 17.39/0 MiB；开启历史的同组件差仅约 0.3–0.4 MiB。随后完成源码所有权追踪：桌面监控窗口拥有自己的渲染器、GPUI `Window` 图集引用及窗口图形资源，平台持有共享 `DirectXDevices` 并向各窗口渲染器克隆设备接口。此前源码审计尚未确认 renderer drop 时的对象归属。2026-12-15 的隔离运行快照已证实有另一个存活窗口的 constant buffer 仍绑定在共享 context 上，但具体 GPU 分配量和完整安全的定向解绑范围仍未知。不要清空共享 context 或加入未经证明的解绑逻辑。详细结论见 `nexus/STATUS.md`。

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
- `0ddefe9e` 是上轮最终 3 秒释放版；`554ad417` 是本轮设备驻留诊断中间版；`fe7908b1` 是本轮监控刷新优化最终开发构建。不要混用 `f0c6505e`（释放前旧版）和 `bfec7b11`（早期 500ms 实验版）。本轮数据和逐构建 SHA-256/结果见[状态记录](STATUS.md)及 `archives.local/2026-12-13/p3-recovery/`。
- `0ddefe9e` 连续 12 轮冷恢复通过，显示/布局应答中位数 155.5/219.5 ms，7.4 秒私有提交 54.04 MiB、GPU 本地为 0；另有 180 秒隐藏连续 179 个样本。无桌面监控 120 秒后旧版与上轮最终版工作集为 56.19/67.89 MiB，仍差 11.70 MiB。设备创建前后工作集增量约 17.23–17.37 MiB（诊断构建）和 22.38–22.41 MiB（最终开发构建），不得全部归因于驱动。
- 独立设备测得适配器枚举约 0.6 ms、`D3D11CreateDevice` 约 44–48 ms，缓存收益不足，保留原适配器选择及回退。全组件同目录对照隐藏私有提交 88.90 → 89.46 MiB、句柄均 1683、布局 169 → 170.5 ms；本轮减少临时分配，尚未测得常驻内存下降。
- `fe7908b1` 冷恢复追踪补测（8 轮，诊断开启）快速/冷恢复应答中位数 165.5/212.5 ms；冷轮设备创建约 46–53 ms，与窗口开启阶段重叠，视图构造约 8.5–9.5 ms。结果只用于定位，见 `nexus/STATUS.md` 与 `archives.local/2026-12-13/p3-recovery-trace/`。不可把设备创建时间直接从布局应答中扣除。

- 已在交换链 `Present1 == S_OK` 与 DirectComposition `Commit` 成功路径接入按 HWND 记录的首次成功呈现计时，并完成桌面监控开/关交替及反向顺序隔离对照。结果、证据限制与输出目录见 `nexus/STATUS.md` 顶部。未发现可复现的优化收益，保持共享设备保护、适配器选择、故障回退和刷新行为不变；下一轮从用户指定的极轻量后台目标继续。

## 项目基线与工作边界

- 内层仓库保留 Ray-lea/Argus `v0.8.0` 的 1,657 条上游提交及原作者信息，许可为 AGPL-3.0-or-later。对照 [UPSTREAM.json](UPSTREAM.json) 和 [BASELINE.md](BASELINE.md)。本地新提交使用 `worlt <2516930419@qq.com>`。保持 upstream 推送保护，不推送、不发布、不改真实系统设置。
- 活动身份已切换为 `nexus`，更新渠道保持 `Unconfigured`。[Task 1.20](ACCEPTANCE-1.20.md) 已完成普通权限验收。Task 1.21 需要可丢弃 Windows 环境，Task 1.22 等独立发布授权。旧 G6 实验结果见[验证记录](G6-VALIDATION-RESULTS.md)，不沿用当时的临时身份或历史接续提示。
- 按需查阅[阶段计划](../tasks/plan.md)、[兼容策略](COMPATIBILITY.md)、[更新门禁](UPDATE-GATE.md)、[协作流程](WORKFLOW.md)和[提示词](PROMPTS.md)。工具缺失时按本机环境说明加载已有 Rust/MSVC 工具链。
