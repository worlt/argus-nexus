## 2026-12-30 QEMU 下载后的实际边界

本机安装的 QEMU 能提供来宾隔离，但当前启动的 Windows VM 是无显示窗口实例，桌面控制按标题查询没有发现 QEMU 窗口。没有通过桌面控制进入来宾，也没有验证宿主可控 NBD、单盘请求暂停、真实块设备错误注入或 VM 外独立恢复。不能把 QEMU 已安装或来宾能启动写成故障监管验收完成。

先前在没有核实这些必要能力前建议用户下载并安装 QEMU，造成无助于本次目标的下载与安装。这是方案判断失误。不要再让用户操作当前来宾来弥补缺失的宿主后端。继续真实故障验收前，必须先有独立专用宿主、宿主侧单盘故障控制和外部恢复路径。正式 F6 保持 `d87652b7` 布局扫描，原始 MFT 不接入应用、F5/F6 或特权服务。

## 2026-12-29 修复 dirty 重挂诊断的错误失败分类

已发现并修复 `dirty_remount_only` 的本地逻辑问题。`Wait-LabMountNotice` 原先只写出查询结果，没有把“是否有新候选”传回调用方。`Invoke-LabRemount` 因而在已确认没有新 NTFS 98 后仍无条件执行 `Set-LabPin`，把“安全拒绝且不读新卷”的诊断结果标成失败。

当前代码让查询返回布尔结果，并通过 `Get-LabRemountDecision` 区分有候选、诊断无候选和严格模式无候选。无候选时，`dirty_remount_only` 记录诊断完成后返回，普通 `remount_only` 抛出原本应有的失败。出现候选时仍执行原有精确设备目标和全部卷身份核对，未放宽任何检查。`test-trial.ps1` 已增加三种分支的本地断言。

已按授权从 `27268bee` 创建并推送临时分支 `lab/mft-dirty-remount-fix-27268bee`，运行 [52506733890](https://github.com/worlt/argus-nexus/actions/runs/52506733890) 成功。dirty 标志成功，旧子进程按 `1167` 停止并确认 `exited=true child=1`。离线双镜像标识一致，只读重挂后的原绑定被拒绝，独立查询 `8245 ms` 且 NTFS 98 候选为 0。新代码输出诊断完成并直接结束，没有启动重挂后的读取，清理也成功。

该作业只验证错误分类修复，不构成真实驱动故障、持续订阅漏投、存储 I/O 挂起或带外恢复验收。临时分支在记录这次结果后删除，后续仍需具备带外控制环境才可继续故障监管验收。

## 2026-12-29 已完成故障环境设计，尚未具备宿主

用户要求继续把剩余验收做完。当前不能再用现有 GitHub 托管 VM，因为它没有从 VM 外暂停单块测试盘请求并独立恢复的能力。已创建 `tools/mft-probe/fault-lab/README.md` 和 `workflow-draft.yml`。草案采用独立 Linux 宿主、QEMU/KVM Windows VM、宿主控制的 NBD 测试盘和外部恢复控制器。Hyper-V 热拔插只列为备用，不把它当作 I/O 挂起证明。

接手后的第一步是获得一台一次性专用宿主，完成宿主角色、QEMU 或 Hyper-V 控制、NBD 或等效后端、恢复路径和整机销毁的预检。第二步才把现有 Windows 事件订阅和退出监管接入宿主控制器。任何未确认退出都要销毁 VM，不能继续下一场景。真实故障监管和三方对账分别受各自环境条件约束，缺少条件时保持跳过。正式 F6 仍不得接入原始 MFT。

本机已核查 `qemu-system-x86_64`、`qemu-img`、`nbdkit`、`virsh` 和 Hyper-V PowerShell 模块，均未找到。WSL 命令存在，但没有可用 Linux 发行版。因此不能把开发机临时改造成故障宿主，也没有在本机安装、提权或启动虚拟化组件。

本轮已决定把带外真实故障环境作为补充性验收跳过。它没有通过，也不再阻断三方对账。但当前工作区没有 SpaceKnife 软件、可执行文件或现成的同一 VM 对账条件，因此三方对账也暂时跳过，未产生新的统计或耗时。取得软件和可重复环境后，才在同一静止文件树、同一 VM 和相同缓存条件下分别运行 `d87652b7` 布局扫描、原始 MFT 和 SpaceKnife。真实故障、持续订阅缺失和 I/O 挂起仍保留为后续环境补验。

本轮本地收尾验证已完成。PowerShell 和 YAML 解析通过，`argus-core` MFT 测试 14 项通过，`mft-probe` Release 测试 97 项通过、4 项按设计忽略，相关范围格式检查通过。全仓格式检查只发现既有 `crates/argus-app/src/config.rs` 单行格式差异，未修改正式应用代码。工作区保持干净，未推送远端。

## 2026-12-29 从 ec171d3f 接续原始 MFT 隔离验证

正式布局和特权服务仍与 `d87652b7` 相同。`a156da83` 增加六种首错顺序及四处短读停读断言。进程试验串行确认退出，未确认立即停止。详见[状态记录](STATUS.md)。禁止个人卷、真实授权、旧程序、旧监控脚本和正式接入。

- `61ce5178` 的 [run.ps1](../tools/mft-probe/lab/run.ps1) 仅供指定的一次性托管 Windows VM。检查 `system_events/lab.rs::Binding::{pin,for_read,verify}`、`SystemLog::disconnect`、`events/lab.rs::window`、`lab.rs::Lease::after_short` 和 `supervise.rs::Session`。三份 PowerShell 脚本中仅 `test-trial.ps1` 为本地可运行的纯报告测试。不得在本机设置运行器变量或执行设备脚本。
- [运行 52493593923](https://github.com/worlt/argus-nexus/actions/runs/52493593923) 的 3 个子进程均已退出。卸载后旧会话拒绝，重挂后新绑定也报 1167，整项失败，专用镜像、事件源及临时分支已清理。具体时间线见[状态记录](STATUS.md)。
- `3d5411e3` 保留所有身份检查并区分两种虚拟磁盘标识。第二次授权仅覆盖远端单提交 `ccad3670`、[运行 52494671893](https://github.com/worlt/argus-nexus/actions/runs/52494671893)和临时分支清理。新推送或再次运行须重新授权。
- 第二次运行的四个子进程均确认退出。另一测试卷改用原盘符后旧绑定被拒绝。真实订阅关闭按 995 停读。重挂后的镜像 Identifier 改变，VirtualDiskId 未变，保留 1167 拒绝，禁止仅凭创建 ID 恢复读取。独立观察发现 776 在 System 中存在但实时等待 8 秒超时，作业失败，清理成功。
- `af1f0e5a` 改用首次主动枚举和手动复位，`EvtNext` 超时不能当作最后排空。第三次单独授权的 `61abd190` [投递复查](https://github.com/worlt/argus-nexus/actions/runs/52495776054)通过。关闭订阅后按 995 停读，1/1 确认退出，补查 775 和实时 776 均成功。镜像、来源和临时分支已清理。三次授权均已用完。
- `7df6e423` 的 `lab/assert-trial.ps1` 已补足首错顺序和收尾判定，只有完整报告通过才允许清除运行标记。既有 8 份实际报告复验通过。新试验见 `Binding::detached`、`image_id` 和 `Invoke-LabRemount`，需要 `mft_lab=true`、`remount_only=true`。保留原绑定拒绝条件。托管 VM 缺少单盘故障注入及带外恢复能力。真实驱动异常、持续订阅时的实际缺失和存储 I/O 挂起仍待验证。未到三方对账阶段。
- `ef525594` 的[第四次试验](https://github.com/worlt/argus-nexus/actions/runs/52497761826)仅使用新建专用主盘。1/1 确认退出。离线及只读重挂身份连续，旧绑定拒绝，但新挂载的 NTFS 98 未确认，作业失败且未重读。已清理，远端 main 未变。不可用原挂载事件或自定义标记代替。四次授权均已用完。
- `5b2c3d7d` 补查离线进程与命令行拒绝路径。`1591a871` 的新诊断见 `Wait-LabMountNotice`、`Measure-LabNotices`、`Binding::require_notice` 和 `Binding::notice_matches`。不输出实际身份，独立候选计数不能代替设备匹配。
- [第五次试验](https://github.com/worlt/argus-nexus/actions/runs/52498909681) 对应 `ebbbfc82`，旧进程按 1167 停读，1/1 确认退出。只读重挂后独立观察 8100 毫秒，起点后 1 条新记录，NTFS 98 为 0。原生订阅也没有候选，新会话拒绝，整项失败。五个临时分支、各次专用镜像和来源均已清理，远端 main 未改。后续推送仍按原任务第 6 条列出精确提交和范围再获授权。
- 先核对目标系统对只读重挂的实际事件支持，不能以旧事件、仅创建 ID 或放宽目标匹配绕过。再确认是否具备[单盘故障控制与带外恢复能力](NTFS-MFT.md#真实故障试验所需证据)。现有托管环境不能证明真实存储驱动卡死时可回收。不要重复相同作业，不扩大样本，不开启正式入口。

## 2026-12-29 NTFS 98 条件调查后的本地准备

- 本机 Windows 11 Pro 25H2（build 26200）的 `Microsoft-Windows-Ntfs` 清单显示事件 98 属于 `VolumeCorruptionActionStateChange`，包含 `DriveName`、`DeviceName` 和 `CorruptionActionState`。现有历史记录均为状态 0 的健康消息。干净卷的 `Mount-DiskImage -Access ReadOnly` 没有“必然产生 98”的系统承诺，因此不再重复延长相同观察窗口。
- 当前工作树新增 `dirty_remount_only` 诊断路径。它在专用托管 VM 中用 `fsutil dirty set` 标记测试卷，然后执行已有的卸载、只读重挂、离线双镜像标识、旧绑定拒绝和精确新设备 `DeviceName` 检查。没有新挂载后的唯一匹配 98，仍拒绝读取。
- 这只是 NTFS 事件条件诊断，不能代表真实存储驱动故障。工作流尚未推送或运行，真实驱动故障、持续订阅漏投和 I/O 挂起仍需要带外暂停与恢复环境。

## 2026-12-29 dirty 重挂结果

- 一次性分支 `lab/mft-dirty-remount-49d073ef` 已运行 [52502129062](https://github.com/worlt/argus-nexus/actions/runs/52502129062)，提交为 `49d073ef0544b625f1ca84bc7577196b191fd322`。`fsutil dirty set R:` 明确成功，读中卸载的子进程以 `1167` 停止并确认退出，清理成功。
- 只读重挂后的独立查询为 `8137 ms`，NTFS 98 候选为 0。镜像双标识相同，实例和卷设备变化，原绑定按原规则拒绝，未启动新读取。该结果排除了“仅设置 dirty 标志即可触发新 NTFS 98”这一条件假设。
- 临时远端分支应在记录提交后删除。真实驱动故障、持续订阅漏投和存储 I/O 挂起仍没有证据。下一步不能重复干净重挂或 dirty 重挂，需要带外控制存储请求的专用虚拟化环境。

## 2026-12-29 dirty 重挂修复复验

- 提交 `27268bee` 的一次性分支 `lab/mft-dirty-remount-fix-27268bee` 已推送。手动作业 [52506733890](https://github.com/worlt/argus-nexus/actions/runs/52506733890) 对应同一提交，输入为 `mft_lab=true`、`dirty_remount_only=true`，普通重挂与投递选项均为 false，完整布局扫描作业被跳过。
- `fsutil dirty set` 成功。卸载阶段旧子进程以 `1167` 停止，`forced=false exited=true child=1`。只读重挂后离线镜像标识一致，原绑定按原规则拒绝。独立查询耗时 `8245 ms`，新记录为 0，NTFS 98 候选为 0；诊断正常结束，未启动重挂后的读取。
- 一次性事件源和专用 VHDX 均清理成功。该成功表示“无事件时安全拒绝”的诊断路径通过，不代表取得真实存储故障或 NTFS 98。真实驱动故障、持续订阅漏投和存储请求挂起仍缺少具备宿主侧暂停与独立恢复能力的环境。

## 2026-12-29 原始 MFT 读中解绑、日志缺口与回收已在隔离 VM 验证（历史）

以本节为准。先读[状态记录](STATUS.md)、[当前任务](../tasks/todo.md)、[验收条件](NTFS-MFT.md)和[试验说明](../tools/mft-probe/README.md)，再核对 Git 状态。保留 `d87652b7`，正式 F6 无改动。不扫描个人卷，不操作真实授权或本机服务，不运行旧助手和旧脚本。

- 本轮从 `36a433a1` 继续。此前核心 `ee1d3f1f`、工具 `0a0164ef`、工作流 `cb367cb2` 已完成。核心 MFT 测试 14 项；此前工具默认和隔离配置分别 92、97 项通过。工作区开发重建暂停已解除。
- [一次性 VM 运行 52487221539](https://github.com/worlt/argus-nexus/actions/runs/52487221539) 临时提交 `62893d59`，11/11 确认退出。第二份句柄读取第 0 条记录、首段 333 字节返回后，实际移除专用盘符触发 1167。通过省略本次 775 标记验证日志缺口 15011，收尾时也能否决成功。匿名管道请求挂起时强制终止并确认退出。专用镜像、临时来源和分支已清理，远端 main 仍为 `77da1dfe`。旧请求 `52483697995` 也已成功结束，无需再取消。
- 关键代码为核心 `space/mft/volume.rs::guarded`，独立工具 `src/system_events/lab.rs` 的 `Binding`、`SystemLog`，`events/journal.rs::Journal::next_xml`、`events/lab.rs::Delivery` 与 `Feed::bound`、`sample.rs::Short`、`lab.rs::Lease::after_short`、`system_events.rs::pending_read`、`supervise.rs::Session`。必须保留严格订阅、补查至已知编号、终态、管道关闭、退出确认与最后排空。
- 新增纯状态机测试按卷身份改变、日志缺口、订阅失联顺序组合，首错保持身份错误且只发一次停止指令。报告测试分别核对强制终止请求和退出确认。Debug 94 项、Release 隔离配置 99 项通过，核心 MFT 14 项通过；严格 Clippy、格式和差异检查通过。组合测试不构成真实系统日志中断与卷解绑同时发生的证据。
- 核实正式 MFT 入口仍仅在 `space.rs` 的 `cfg(test)` 下启用，正式服务使用 `space::fast_parallel`/`space::fast` 布局路径。没有启动 VM、订阅真实日志、打开卷或运行工作流。
- 下一步先在隔离条件下区分盘符移除、卸载重挂和同盘符换卷。后两项未经实测。系统日志实际丢失、服务中断、真实驱动故障和挂起的存储请求也未测。禁止在开发机制造故障。本轮临时推送授权已履行，未获新授权不再推送。退出未确认就停止。整表、完整 F6 对账与 10 秒目标未验证。

## 2026-12-29 首记录已在隔离 Windows VM 验证，正式 F6 继续使用布局扫描（历史）

起点 `00c98a1d`，本地实现 `826c5f42`，保留 `d87652b7`。先读[状态记录](STATUS.md)、[当前任务](../tasks/todo.md)和[验收条件](NTFS-MFT.md)，再检查实际 Git 状态。严禁扫描开发机个人卷、操作真实授权、复用旧助手或旧监控脚本。未启用产品原始 MFT 路径。

- 仅为本次测试授权的临时分支已删除，远端 main 保持 `77da1dfe`。成功运行 [52484656624](https://github.com/worlt/argus-nexus/actions/runs/52484656624)，已确认 7/7 退出和 VHDX 清理。相同提交先前的 [52483697995](https://github.com/worlt/argus-nexus/actions/runs/52483697995) 当时未接受取消，后续已确认完成。不要把重复请求当作另一轮通过，不要删除运行记录。
- [工具说明](../tools/mft-probe/README.md)和 `.github/workflows/space-fast-volume.yml` 的 `mft_lab` 作业说明环境与试验入口。重点是 `tools/mft-probe/src/system_events/lab.rs` 的 `Binding`、`Journal`，`events/lab.rs::Feed::bound`，`lab.rs::Lease`，`sample.rs::sample`，`supervise.rs::Session` 和核心 `space/mft/volume.rs::guarded`。仅等待订阅通知未能在 2 秒内证明就绪，保留按记录号补查及收尾标记。
- 下一步先补读中解绑与日志缺口的受控试验，再验证真实驱动故障和内核阻塞。当前只读了首记录，试验许可取消与用户态卡住不能代表真实授权撤销或挂起的内核请求。未确认退出立即停止。整表与完整 F6 对账、10 秒目标均未验证。

## 2026-12-29 原始 MFT 的离线验证与真实接入阻塞（历史）

本节优先于下面的历史安排。用户明确授权一次性 Windows VM 和专用 NTFS VHDX，禁止开发机个人卷与真实授权操作。真实监控和可确认退出是开始试验的前提。不得复用旧助手或旧脚本。

- 从内层仓库核对 Git。保留 `d87652b7`，初始 HEAD 为 `1412b19a`。原始记录扫描 `032ac34e`，独立监督和工作流 `6f89288a`。正式 F6 仍走布局查询。测试包和验证命令见[状态记录](STATUS.md)。
- 先读[实现对照及验收表](NTFS-MFT.md)和[监控约束](../tools/mft-probe/README.md)。重点为 `space/mft/volume.rs::supervised`、`device.rs::Reader`、`table.rs::resolve`、`scan.rs::Plan`、`index.rs::Audit`、`tools/mft-probe/src/records.rs` 及 `supervise.rs`。只有合成数据使用了新读取流程。真实监督会话没有签发实现，生产程序不编译此路径。
- 接续先核实一次性机器及 VHDX 来源并实现外部监管、安全绑定和最后排空判定。通过有限样本、故障与退出确认后才接入 F6 的授权、暂停、管道和预览，最后与基线及 SpaceKnife 同卷对账。缺环境期间不操作远端或个人盘。10 秒目标尚未达成，不能以演练时长推算。

## 2026-12-29 完整快速扫描改用并行文件布局查询，待隔离整卷验收

- 本地 x64 测试安装包为 `archives.local/2026-12-29/Argus Nexus_0.8.7+1996.gd87652b_x64-setup.exe`。打包完成，未安装、签名或推送。开发脚本暂停已解除。
- 最新代码 `d87652b7`。用户反馈完整版 F6 约 44 秒，SpaceKnife 低于 10 秒。已做代码对照、本机自动测试和分项计时。尚无新版整盘秒数，不能宣称达到 10 秒。详见[状态记录](STATUS.md)和[当前任务](../tasks/todo.md)。下面的旧条目中，独立 MFT 演练完成不代表 F6 性能验收完成。
- `crates/argus-core/src/space/layout/reader.rs` 的 `Source::plan` 校验范围支持，`Scan::read` 读取非重叠区间，`fast_parallel` 返回统计及读取线程数。相邻的 `pipeline.rs` 负责顺序合并和首错回收。服务的 `space.rs::run_observed` 先核对同一进程的 `space_parallel`，`space/worker.rs::execute` 选择扫描路径。未绕开卷身份或授权，未接入原始 MFT。未修改本机服务、授权或系统设置。
- 下一步先核对内层仓库状态，再在具备条件的一次性 Windows 环境验证 `space::tests::lab_fast_volume`。本地修改了 `.github/workflows/space-fast-volume.yml` 的专用 VHDX 样本，未推送或触发。新样本要求实际多路读取，逐项摘要与串行结果一致。若仅有一个读取线程，先排查筛选样本和处理器可用数。保留原始卷试验暂停状态，不运行旧助手或监控脚本。
- 之后用相同分区、缓存条件和完整模式对照 F6 与 SpaceKnife，核对时间、范围、文件数、空间、跳过及重复。已保存授权时需匹配新版服务。旧约定的 C 盘授权撤销状态尚未复核，未经用户确认不代为操作管理员界面。

## 2026-12-29 MFT 存储异常监控本机工作已完成，真实环境验证暂缓

- 本机可完成的代码、离线测试、只读系统事件检查、文档和接入准备均已完成，代码提交为 `ab2a2057`，验证记录提交为 `ced18a13`。真实卷验证需要一次性隔离 NTFS 环境和可控故障条件，本机当前没有这些条件，因此列为环境受限的后续验证，不阻塞本次交付。2026-12-29 又生成应用测试安装包和独立 MFT 演练程序，见 [状态记录](STATUS.md) 与本地归档 `archives.local/2026-12-29/README.txt`。用户已实际运行六个 MFT 演练场景，结果均符合预期。应用安装包不包含 MFT 工具。以下旧条目为历史记录，不要把它们的未勾选项当成本机交付仍未完成。
- 当前只需确认 `git status -sb`、最近提交和本文档记录一致。范围仅为 [独立工具](../tools/mft-probe/README.md)。
- `tools/mft-probe/src/identity.rs` 的 `Access::verify` 检查模拟授权、卷和目标类型与值。`events/rehearsal.rs` 的 `Rehearsal::prepare` 在启动子进程前核对内置绑定。`probe.rs` 的 `read_blocks` 还会在每次读取前后复查。`windows-events` 的命令行参数仅作事件过滤，不能证明授权或真实对应关系。
- `events/log.rs` 的 `query` 和 `decode` 统一提供程序和 ID，拒绝冲突身份和截断的字段。`system_events.rs` 的 `Subscription` 在忙闲两种状态下检查订阅。`events/feed.rs` 的 `Feed::ready` 先读空，`finish` 持续观察至少 200 毫秒后再做最终空检查，收尾限 500 毫秒，失联不能续期。`supervise.rs` 的 `monitor`、`Session::watch`、`force` 和 `reap_until` 区分首错、取消、终止请求和退出确认。不得把 `child=0` 单独当成任务成功。
- 在 `tools/mft-probe` 运行 `cargo test --locked --offline` 和 `cargo test --release --locked --offline`，各 80 项默认测试通过。两种配置再各加 `live_ -- --ignored`，只读检查各 3/3 通过。严格 Clippy、格式、差异和提交格式检查通过。16 个 Release 场景及限制见[状态记录](STATUS.md)。开发脚本暂停已解除。
- **真实卷读取没有执行，也不是本次本机交付的阻塞项。** 本机没有隔离 NTFS 测试卷和可控的真实故障环境，因此无法诚实验证真实驱动事件模板、投递丢失、日志服务中断和内核 I/O 卡死。没有因此伪造测试结果。旧 `probe-mft.exe`、`monitor-mft.ps1`、正式 F5/F6、授权、特权服务和系统设置均保持原状。
- 若将来要做真实接入，再准备一次性专用环境并按[真实接入前验收条件](../tools/mft-probe/README.md#真实接入前仍须验收)单独记录结果。遇到无法确认退出时停止试验。在环境具备前，本机范围已经收尾，无需等待该验证。

## 2026-12-29 MFT 合成事件模板与延迟投递已补测，真实读取继续暂停

- 当前文档基线为 `35c9e93c`，本轮源码和工具说明提交为 `1ffddc15`。新会话先读本节、[状态记录](STATUS.md)和[任务清单](../tasks/todo.md)，再核对 `git status -sb` 与最近提交。工作范围仍只有 [tools/mft-probe](../tools/mft-probe/README.md)。
- `src/events/log.rs` 现在兼容经典 `EventData/Data` 和结构化 `UserData`。结构化模板只接受 `DiskNumber`、`DeviceName`、`DriveName`、`VolumeName` 与 `VolumeId` 这些显式身份字段。缺失身份或只有消息文本时返回无关事件。不要扩展为本地化消息、文件名、控制器位置或卷 GUID 推断，也不要建立磁盘、卷设备号和盘符之间的映射。
- `src/events/fixtures.rs` 新增 `log-template`、`log-missing-identity` 和 `log-delayed-fault`。`src/events/feed.rs` 新增收尾请求后延迟故障和超过健康租约的失联回归。`tests/monitor.rs` 验证结构化模板急停、身份缺失不误停和延迟目标故障急停。
- 已运行 `cargo test --locked --offline` 与 `cargo test --release --locked --offline`，各 59 项通过，2 项既有 `live_` 只读检查按设计忽略。已运行 `cargo clippy --locked --offline --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`git diff --check`，均通过。优化版直接运行合成程序得到 `log-template` 451 ms 返回 1，`log-missing-identity` 2,013 ms 返回 0，`log-delayed-fault` 569 ms 返回 1。两个 `live_` 测试本轮没有重跑。
- 真实 MFT 读取仍暂停。不要访问真实卷、恢复授权、启动 `probe-mft.exe` 或 `monitor-mft.ps1`，不要修改正式 F5/F6、特权服务或系统设置。未验证真实驱动模板、日志服务中断、事件丢失和内核 I/O 卡死。
- 后续第一步是核对提交后的工作区和本节记录。若继续离线，只在合成 XML 和内存样例中补充有直接证据的模板。任何真实卷测试都要先获得明确授权并重新核对保护边界。

## 2026-12-29 MFT 独立监控已接入 Windows 事件，真实读取继续暂停

- 基线 `67370763`，本地代码 `1cfefbea`。先看本节、[状态记录](STATUS.md)和[任务清单](../tasks/todo.md)，再核对 Git。仅在 [tools/mft-probe](../tools/mft-probe/README.md) 工作。禁止打开或读取真实卷、恢复授权、启动 `probe-mft.exe` 或 `monitor-mft.ps1`。不要改正式 F5/F6 和特权服务。
- `src/system_events.rs` 的 `Subscription` 封装 Windows 严格拉取订阅。`src/events/log.rs` 的 `query`、`Target::parse` 和 `decode` 负责固定查询与目标过滤。`src/events/feed.rs` 的 `Feed::subscribe/poll/finish` 检查就绪、断开、超时和收尾。`src/supervise.rs` 的 `windows` 只启动内存样例，`Session::watch` 与 `fail` 复用一次取消、400 毫秒宽限和限时回收。不要让监控器保留事件发送端，也不要在读空后未收到通知时重复调用 `EvtNext`，已实测会报 4317。
- 在工具目录运行 `cargo test --locked --offline` 及 `--release` 版，各 53 项通过。默认跳过的两项 `live_` 只读检查也已分别显式运行并通过。真实订阅配合虚构目标完成内存任务。合成磁盘故障、卷故障、断开和无响应均触发急停并确认退出，噪声未误停，首错保留。未验证真实故障、日志服务中断或内核阻塞。
- 建议下一步继续用合成 XML 补充不同事件模板、缺失身份和迟到事件的回归测试，逐项记录无法识别的情形。现有选择器只比较一种标识，不推断磁盘、卷设备和盘符的对应关系。不可据此恢复真实读取。

## 2026-12-29 MFT 合成存储事件监控已验证，真实事件源仍未接入

- 本地代码提交 `27104b48`，基于独立监控 `cdf4a80c`。先看本节、[状态记录](STATUS.md)、[任务清单](../tasks/todo.md)，然后核对 Git。所有新增事件均在新版离线工具内合成。旧助手、旧监控脚本及真实卷读取仍禁止。
- `tools/mft-probe/src/events.rs` 只分类固定目标合成卷上的非零存储 I/O 故障、事件源失联和应忽略的噪声。`supervise.rs` 以容量 8 的有界队列消费信号，触发后保留首个原因并进入已验证的卡死急停。32 条无关或其他卷事件不触发停止。
- 在 `tools/mft-probe` 运行 `cargo test --locked --offline` 和 `cargo test --release --locked --offline`，最终各通过 40 项，无忽略。严格 Clippy、Rust 格式和差异空白检查通过。详见[状态记录](STATUS.md)顶部和[工具说明](../tools/mft-probe/README.md)。
- 这一步只完成合成事件源和过滤模型。没有订阅 Windows 事件日志、ETW 或存储通知，也没有测试真实磁盘事件。后续若继续，只能依当前任务约束做离线完善。任何真实卷测试须遵循用户的暂停要求和明确后续授权。

## 2026-12-28 MFT 独立监控与卡死急停已离线验证，真实读取继续暂停

- 本地代码 `cdf4a80c`，基于新版离线助手 `e4c84c34`。先读[状态记录](STATUS.md)和[任务清单](../tasks/todo.md)，再核对 Git。继续只用 [tools/mft-probe](../tools/mft-probe/README.md) 的内存合成数据。禁止运行或重新编译旧助手，禁止调用旧监控脚本，禁止恢复真实卷读取。
- `src/supervise.rs` 的 `Session::watch` 在父进程计时，`Session::stop` 只启动一次退出等待，`reap` 限时确认退出。`src/supervise/pipe.rs` 隔离管道读写并校验消息。`src/worker.rs` 的 `connect` 负责首次心跳、控制管道与后备退出，`simulate` 仅模拟内存读取故障。停止通知、强制终止请求和已确认退出须分别核对。
- 在工具目录运行 `cargo test --locked --offline` 和 `cargo test --release --locked --offline`，各 34 项通过。跨进程用例见 `tests/monitor.rs`。四种卡死场景均已确认子进程退出。4 秒总时限与 400 毫秒退出等待只适用于合成样例。
- 建议下一步仍用合成数据，模拟存储异常事件、事件源失联与无关事件，验证急停触发条件、首错保留和误停防护。尚未接入真实系统事件、卷句柄或授权。旧助手和旧脚本保持停用，未改正式 F5/F6、特权服务或已保存的授权。

## 2026-12-28 新版 MFT 助手离线验证完成，真实读取仍暂停

- 代码提交 `e4c84c34`，诊断依据 `7f26ac7b`。先读本节、[状态记录](STATUS.md)、[任务清单](../tasks/todo.md)，核对 Git 状态。只使用 [tools/mft-probe](../tools/mft-probe/README.md) 的合成数据。禁止启动、重新编译旧助手或运行旧监控脚本。不得恢复真实卷读取。
- 独立工作区的 `src/plan.rs` 中 `Plan::new` 负责分段，`src/probe.rs` 中 `Probe::run` 和 `read_blocks` 负责独立读取器、短读、首错和线程回收。`src/watch.rs` 中 `Monitor` 和 `Control::wait` 仅在进程内工作。命令行输出见 `src/main.rs`。在工具目录运行 `cargo test --locked --offline`，调试和优化配置已各通过 20 项。
- 下一步继续离线。仅用新版合成助手验证独立监控进程的心跳、断开、主动取消、停止通知和卡死时的限时回收。同步读取若永久阻塞，当前代码会先通知，再等待线程返回。不要把通知当作已退出。
- 真实授权与卷身份复核、每线程分别打开同步句柄、系统事件监控和真实急停尚未实测。以后只有用户明确恢复实测且保护就绪，才可先做有界小样本。正式 F5/F6、特权服务和已保存的授权未改动。

## 2026-12-28 MFT 探测助手退出原因已定位，真实读取继续暂停

- 本轮只做离线诊断。不要启动旧 `probe-mft.exe` 或 `monitor-mft.ps1`，不要恢复真实卷读取。正式 F5/F6、特权服务和已保存的授权均未改动。
- 旧助手把一个以 `FILE_FLAG_OVERLAPPED` 打开的卷句柄交给 16 个线程做同步 `seek_read`。原始转储中 5 个工作线程对同一句柄发起不同位置的读取，均停在 Rust `synchronous_read` 检测到请求仍未完成后的快速终止指令。退出码 `0xC0000409`，子码 7。证据链与另外两处缺陷见 [状态记录](STATUS.md) 顶部。
- 下一步先在隔离的离线测试中验证分段连续覆盖、首错通知、取消和所有线程回收。后续新助手应分别打开同步句柄并复核授权和卷身份，避免复制同一底层文件对象。只有后续明确恢复实测时，才在持续监控和急停保护下先做有界小样本。旧程序继续停用。
- 本地证据和只读复核脚本保存在 `archives.local/2026-12-28/mft-diagnosis/`，未提交原始转储、程序或符号。不可将此次诊断视为修复或整卷测试通过。

### 首次暂停时的测量与现场

- 用户要求忽略正常扫描的内存预算并尽可能启用并行，同时保留“持续监控，出问题就停”。测试只读，优化完成后撤销已保存的 C: 快速扫描授权。
- 已完成 F5/F6 整盘测量：F5 188.32 秒，约 385.8 万文件/490.3 万节点；F6 47.63 秒，约 390.0 万文件/496.6 万节点。权限可见范围不同，数量不能直接当作相同结果比较。F6 直接热缓存测量 16.18 秒，查询约 12.92 秒、解析 0.45 秒、索引建构 2.07 秒。512 KiB 与 4 MiB 基本持平，16 MiB 更慢。相关原始记录仍在被忽略的 `target/nexus-monitored-local/`。
- `layout.rs` 已恢复为无临时计时代码，保持 512 KiB 查询缓冲。上次 `cargo test --locked --offline --profile quick -p argus-core --lib space::layout::tests::layout_and_truncation -- --exact` 通过 1/1，`git diff --check` 通过。
- 被忽略的临时探测确认已授权卷句柄可执行 `FSCTL_GET_NTFS_VOLUME_DATA` 并读取 MFT 起始处 512 字节，得到 `FILE` 签名；MFT 有效数据约 5.999 GB，记录大小 1,024 字节，第一条记录中的数据运行表覆盖 32 段。直接打开 `\\?\C:\$MFT` 返回访问拒绝。
- 首次退出时 Windows Application/WER 指向临时助手，同一时段未发现磁盘、NTFS、存储驱动或特权服务事件。正式实现仍需单独验证 NTFS 记录修复、属性和运行表边界、空闲或损坏记录、硬链接与名称别名、跨目录父子顺序、取消和授权隔离。

## 2026-12-28 b4705c44 测试包与普通/快速扫描对照（当前入口）

- 已从当前 `HEAD` `2d103cce` 构建包含 `b4705c44` 的 x64 发行配置测试安装包，并归档为 `archives.local/2026-12-28/Argus Nexus_0.8.7+1978.g2d103cc_x64-setup.exe`。文件大小 11,617,528 字节，SHA-256 `2C6E3DB9141C1196A869E833D6A770C5E5487B4372A3C86BF66A13490B4D5D40`。主程序版本 `0.8.7+1978.g2d103cc`，主程序 SHA-256 `8E8F64BE22C913CE120EA6CFE0B8E46D84001926BD01180C95D2FBD4CF85F03A`，未签名，未运行安装器。
- 构建使用项目持久化的 MSVC/Windows SDK 环境并成功完成。NSIS 仍报告既有的 `SkipIfPassive` 未引用警告。核心空间测试 16 项通过、3 项按设计忽略，服务空间测试 7 项通过。
- 当前代码的普通扫描临时树测量为 4,096 个文件、64 个目录，三轮耗时 3.6703、2.8231、2.4694 ms，逻辑大小和分配空间分别为 4,194,304 与 16,777,216 字节。该数据来自当前代码的普通权限目录枚举。
- 本机只有系统 C: 盘和恢复分区，当前进程未提升，未扫描个人磁盘或恢复分区，因此没有伪造本次包的快速扫描计时。已有一次性 runner 的 `space::tests::lab_fast_volume` 在专用 NTFS VHDX 上通过，证明普通与快速扫描在同一隔离卷上的结果一致，但该记录没有提供本次包的同机耗时。
- 下一步由用户在目标环境安装该包后，选择同一分区分别运行普通扫描和快速扫描，记录耗时、文件数、跳过数和重复数。快速扫描整卷验证仍应使用专用一次性 NTFS 卷。

## 2026-12-28 普通扫描深层预读与扩展名汇总优化（当前入口）

- 代码已提交为 `b4705c44`。`crates/argus-core/src/space/walk/prefetch.rs` 按目录栈待处理分支启动深层同级预读，`walk.rs` 传入扫描前的栈长度，避免把仍在等待交付的任务排到后面。`space.rs` 在最终汇总时复用连续扩展名的小写结果，`space/tests.rs` 覆盖大小写折叠和不可用后缀。
- 临时真实文件树的 10 轮对照显示，32,768 文件、5,461 目录的深层树由 245.4 ms 降至 143.9 ms。65,536 文件的宽树由 158.7 ms 降至 152.5 ms，32,768 文件的单目录由 28.8 ms 降至 27.9 ms。百万条合成索引汇总的均匀扩展名由 528.6 ms 降至 484.7 ms，混合扩展名由 531.4 ms 降至 530.6 ms。以上结果不代表整盘扫描速度。
- 同一批改动此前已通过核心空间测试 15 项、服务空间测试 7 项和严格 Clippy。本次继续通过四个 Rust 文件的 rustfmt、`node scripts/docs-lint.mjs docs/architecture/host.md` 和 `git diff --check`。
- `docs/architecture/host.md`、`nexus/STATUS.md` 和 `tasks/todo.md` 已随文档提交 `fdf8a63b` 保存。应用级 cargo check 已尝试，但当前环境没有 Visual C++ `link.exe`，依赖构建在链接阶段停止。没有生成包含 `b4705c44` 的新安装包，现有 `0.8.7+1974.g78f2f33` 包不含本次改动。
- 接手后的第一步是核对 `git status -sb` 和最近提交。若要提供可试用包，先恢复或切换到具备 MSVC linker 的现有构建环境，再运行发行配置构建并核对包内版本与哈希。用户安装后按同一分区分别记录普通扫描和快速扫描的耗时、文件数、跳过数和重复数。快速扫描整卷仍只在一次性专用 NTFS 卷上验证，不要使用个人磁盘。

## 2026-12-28 NTFS 快速扫描与动态并发（当前入口）

- 本地 `main` 代码 `78f2f333`，x64 测试安装包在 `archives.local/2026-12-28/Argus Nexus_0.8.7+1974.g78f2f33_x64-setup.exe`。包未签名且未安装。先看 `nexus/STATUS.md` 顶部、`tasks/todo.md` 和 Git 状态。未推送或发布。
- F6 在 `crates/argus-core/src/space/layout.rs` 的 `parse` 复用文件名缓冲，`fast` 保留同一卷句柄的顺序查询。测试版代码中的分段计时只在 Rust 测试构建启用。`crates/argus-service/src/space.rs` 的 `serialize_items` 用现有解码器兼容的六字段顺序，`receive_batches` 保留逐批确认。保留暂停检查，预算模式下不要在加入索引前确认。发送和授权复查仍在 `space/worker.rs`。
- F5 在 `crates/argus-core/src/space/walk/prefetch.rs` 的 `Concurrency::observe` 按每个目录的首批等待调节。不要将后续批次的回复阻塞计入磁盘等待，也不要将新任务排到正在等待读取结果的线程后。相关回归测试与实现在同一文件。
- 对照 `358d9894`，多目录热缓存耗时中位数减少 32%。F6 模拟布局解析耗时减少 20%，真实本地管道传输模拟记录及索引汇总耗时减少 43%。这些数据不能推断 F6 整盘耗时。用户试装后先区分 F5 和 F6，再核对相同分区的文件数、跳过数和时间。需要验证卷查询时在一次性管理员环境的专用 NTFS 卷运行 `space::tests::lab_fast_volume`，不可在开发机提权或使用个人盘。远程执行若需推送，先取得用户明确授权。

## 2026-12-28 参考 SpaceKnife 优化扫描

- 免安装 x64 Quick 试用包 `archives.local/2026-12-28/ArgusNexus-scan-08fa0f5c-x64.zip`。解压版已通过隔离 `disk-space` 模拟检查。用户试用时先从托盘退出安装版。未签名，共用账户设置。
- 内层 `main` 性能提交 `08fa0f5c`，旧版对照为 `e8d010fd`。先核对 Git 状态、`nexus/STATUS.md` 顶部实测和 `tasks/todo.md`。普通扫描在两组多目录热缓存测试中耗时下降 41% 和 55%。单个大目录收益不确定，未对 SpaceKnife 做同机计时。
- `crates/argus-core/src/space/walk/prefetch.rs` 的 `Readers::schedule` 在连续处理同级目录时预读，`visit` 按原顺序交给 `space/walk.rs` 的 `walk`。保留权限令牌、后台优先级、受限队列和取消回收。不要让后续任务排在正等待交付的线程后面。跨层预读会占满队列，深目录退回串行。
- `crates/argus-core/src/space.rs` 的 `Builder::add` 复用相邻父节点，接近预算才预查槽数。普通、快速扫描都用此索引。新增测试在 `space/tests.rs` 和 `space/walk/prefetch.rs`。未更改 NTFS 查询、授权、服务协议或界面。
- 接下来根据试用反馈区分 F5 普通扫描和 F6 快速扫描。若 F6 仍慢，在一次性环境的专用 NTFS 卷分段测量查询、批次传输及建索引。不要把百万条内存测试当成整卷速度。未安装、提权、推送或发布。

## 2026-12-28 扫描预览路径与确认弹窗

- 本地 `main` 代码提交 `ca3e03d5`。用户自行安装的 x64 测试包在 `archives.local/2026-12-28/Argus Nexus_0.8.7+1970.gca3e03d_x64-setup.exe`。版本、SHA-256、验证和限制见 `nexus/STATUS.md` 顶部。未签名，不在开发机运行安装器。
- `crates/argus-core/src/space/preview.rs` 的 `Progress::snapshot` 保留完整名称，未解析到根的文件先汇总。宿主在 `src-gpui/src/frontend/pages/performance/space/preview_tip.rs` 的 `preview_surface` 按当前树图反向查找最深方块。轻点只保留当时的路径与大小。不要在回调中持有旧预览或跨预览按节点编号找文件。
- `space/scan.rs` 的 `show_space_prompt` 覆盖普通扫描与异步刷新授权后的快速扫描。`space/render.rs` 的 `space_scan_dialog` 使用 `dialogs/frame.rs` 的弹窗和焦点。保留正文焦点，避免回车默认授权。测试入口为 `tools/window-probe/steps/disk-space.json`。
- 后续先核对工作树和提交，再根据用户安装反馈核对普通或快速扫描、输入方式与窗口大小。未推送或发布，开发脚本暂停已解除。

## 2026-12-28 空间树图测试安装包

- 代码提交 `4f2d9d57`，功能与模拟检查记录见 `nexus/STATUS.md` 中“空间树图分阶段预览与多层浏览”。x64 测试安装包已构建，名称 `target/release/bundle/nsis/Argus Nexus_0.8.7+1968.g635d991_x64-setup.exe`，字节数 11,598,864，SHA-256 `220A39DDB02578A278B93BFDF814C98B9A52D27D3DB748470E6EE1DE2CA1C20C`。主程序版本 `0.8.7+1968.g635d991`，未签名。
- 包含空间树图测试版的免安装包在 `target/ArgusNexus-treemap-4f2d9d57.zip`。当前没有用户反馈。用户要自行安装测试，勿在开发机运行安装器。
- NSIS 有一条未引用 `SkipIfPassive` 警告，bundle 成功。代码和文档改动均已提交，工作树在结束时干净。

## 2026-12-28 空间树图从大块逐步细分

- 本次从 `5c1eefc0` 继续，代码已在内层 `main` 提交为 `4f2d9d57`。按 SpaceKnife 的嵌套树图和点选方式实现。请先核对 Git 状态与最近提交。试用包、窗口图、检查结果和限制见 `nexus/STATUS.md` 顶部。
- `crates/argus-core/src/space/preview.rs` 的 `Progress` 跟踪大文件和折叠字节，`crates/argus-core/src/space.rs` 的 `Index::detail` 提供有界绘图数据。`crates/argus-view-logic/src/space_map.rs` 的 `directory`、`child_budgets` 和 `split` 负责分组、按面积分配细节和矩形布局。勿重新按目录优先打乱占用排序，也不要让递归遍历中的第一个目录用完全部绘图名额。
- `src-gpui/src/frontend/pages/performance/space.rs` 的 `update_preview`、`pick_tile` 和 `selection` 分别控制预览层数、缩放及准确路径。`space/render.rs` 与 `space/render/treemap.rs` 共用原生树图。测试入口为 `space/sample.rs`、`tools/window-probe/steps/disk-space.json` 和 `crates/argus-core/src/space/tests.rs`。使用说明见 `docs/guide/performance.md`，另更新宿主和测试控制文档。
- Quick 深浅主题已通过。下一步仅按试用反馈核查扫描模式、窗口尺寸与具体层级。真实大卷及管理员快速扫描尚未经本轮实测。没有修改用户安装、特权服务或远程仓库。开发脚本暂停已解除。

## 2026-12-28 空间分析默认完整扫描

- 需求为默认扫描整个所选范围，启动前提示，允许关闭提醒。代码已在内层 `main` 从 `d3eca5e0` 推进到本地提交 `f77335fa`。更早的开关记录仅供回顾，无需再查找旧工具栏开关。
- `src-gpui/src/frontend/pages/performance/space/scan.rs` 的 `request_scan`、`answer_prompt` 和 `scan_request` 处理普通扫描、已授权和需授权的快速扫描。两种途径默认完整，临时内存限制只对本次有效。只保存 `spaceSkipMemoryReminder` 布尔偏好，按取消或 Esc 不保存。恢复入口在空间分析页。快速扫描的授权仍独立核对。
- `space.rs` 与 `space/render.rs` 处理操作、快捷键和确认卡。相邻的 `rail_view.rs` 让离开磁盘页时清除待确认操作。测试在新模块、`src-gpui/src/space_scan.rs`、`tools/window-probe/steps/disk-space.json`。同步九份 `locales/*/performance.json` 和 `docs/guide/performance.md`、`docs/architecture/host.md`、`docs/architecture/privileged-service.md`。
- `cargo test --locked --offline -p argus --lib space -- --nocapture` 命中 7 项全部通过，其中 5 项直接覆盖空间扫描。验证了临时目录的两种预算、偏好写入和重新加载，以及授权独立性。开发构建、定向 Clippy、目标 Rust 格式、i18n、三篇文档 lint、隔离 `disk-space` UI、差异空白检查通过。开发脚本暂停已解除。
- 先检查 `git status -sb` 和最近提交，再看 `nexus/STATUS.md` 顶部的试用版记录。后续按试用反馈核对真实文件夹选择、NTFS 授权或内存占用。本轮未扫描个人磁盘、未触发真实管理员授权，也未推送、安装或发布。

## 2026-12-27 完整磁盘扫描开关（历史中间记录，已由后续提交解决）

- 用户需要扫描尽量完整，不希望内存保护预算直接截断；默认仍保持保护，页面提供可选的高内存完整扫描。
- 当前工作树在 `main`，基线 `affa9083`，本任务尚未提交。扫描请求 `src-gpui/src/space_scan.rs` 已携带完整扫描选项，选中时传 `usize::MAX` 给普通与快速扫描预算；默认关闭并保留现有 `memory_budget()`。页面状态、开关动作、风险说明、九种语言和 `docs/guide/performance.md` 已改。
- 重要未解决问题：隔离 UI 步骤使用刚重新构建的 `target/debug/argus.exe`，步骤文件通过，但目视检查 `target/native-validation/steps-disk-space/ready.png` 仍看不到新增“完整扫描”按钮。Release 与 Quick 截图也未出现。不要添加探针状态字段或临时 UI 断言来掩盖。需查明界面实际渲染为何没体现 `space/render.rs` 新增的 `completeScan` 控件，再重新验证。
- 已运行：`cargo test --locked --offline -p argus --lib space_scan -- --nocapture`（3/3）、严格 Clippy、针对三处 Rust 文件的 rustfmt、i18n（9 语各 3,178 键）、相关文档 lint、`git diff --check`。Release 构建约 9 分 18 秒，成功；完整 UI 流程用开发构建通过，但截图中的开关缺失，因此不能视为开关验收通过。
- 测试只使用隔离模拟快照，未扫描任何实际磁盘。未生成本任务安装包、未提交、未推送。开发 watcher 暂停曾启用，收尾时需确认已解除。
- 接手后先检查 `git status` 和本节改动。第一步核查 `target/native-validation/steps-disk-space/logs/argus.log` 对应的程序、`space/render.rs` 的实际组件树与截图产物是否一致；用现有隔离截图观察真实结果，不增加探针字段、重复重试或为测试定制渲染。

## 2026-12-27 选择文件夹后空间分析空白修复

- 用户反馈在空间分析页点击“选择文件夹”后主体空白。原生选择器等待期间，主窗口短暂不可见会让 `space_tick` 清空分析状态。修复为仅在文件夹选择请求等待期间保留状态，其它隐藏到托盘的清理行为不变。
- 代码提交 `92f49b9c83705fa6bb1799fb7bbbf2c1f398224f`。回归单测通过 1/1，`node scripts/ui-steps.mjs disk-space` 通过，定向 Clippy 与格式检查通过。
- 最新 x64 测试安装包 `target/release/bundle/nsis/Argus Nexus_0.8.7+1955.g92f49b9_x64-setup.exe`，11,581,848 字节，SHA-256 `4B5F3F90D324200C9C6495545CDAA53C50AF597EC92A85DBD3BA4818763F7ED1`，未签名。打包成功，NSIS 有未引用 `SkipIfPassive` 函数警告。
- 用户截图中的真实系统选择器流程尚未由开发机操作复测；安装包没有在开发机运行或安装。未推送或发布。
- 下一步由用户安装新包并再次点击“选择文件夹”确认；若仍空白，收集对应复现后的应用诊断日志继续定位。

## 2026-12-27 文件类型筛选与树图高亮（代码已提交，测试包已生成）

- 基线为 `3c2c6b67`，分支 `main`；本次只在内层 `Argus Nexus/` 工作，未推送、未扫描真实磁盘。
- `crates/argus-view-logic/src/space_filter.rs` 新增与空间索引一致的扩展名匹配规则和边界单测。`src-gpui/src/frontend/pages/performance/space.rs` 保存最多 1,000 个大文件范围内的筛选索引；`space/render.rs` 从类型页点击扩展名后切到大文件视图，匹配块保持主题色，未匹配文件作为灰色参照，提供清除筛选入口。
- `locales/*/performance.json` 新增无扩展名、类型筛选、范围说明和清除文案。`docs/guide/performance.md` 说明筛选仅覆盖排行中的前 1,000 个文件。无法还原具体扩展名的聚合“其他”项不可筛选。
- `tools/window-probe/steps/disk-space.json` 覆盖键盘进入类型筛选、9 个模拟 `.zip` 文件命中和返回类型页清理筛选。
- 代码提交 `21b48673`。Quick 免安装测试包 `target/ArgusNexus-space-filter-test-21b48673.zip`，SHA-256 `A9DCA2B4D93F689A44ED1C16C279D0301A4049543CE03197DAD6C294CAC5EEA5`；EXE SHA-256 `78DF7F25C73249CDFF2D850DD124FB30F9A5EBFA6884106DBD1B9D89A1C0DE6F`。包内 EXE 隔离 `disk-space` 步骤通过。测试包未签名、未安装，沿用当前账户数据与设置目录。
- 已通过 `cargo test --locked --offline -p argus-view-logic space_filter`（1/1）、Quick 与开发构建、定向 Clippy（`-D warnings`）、Rust 格式检查、`node scripts/i18n.mjs`（9 语各 3,175 键）、`corepack pnpm docs:lint docs/guide/performance.md`。隔离 `disk-space` UI 步骤在简体中文、英文、德文、深色和浅色主题均通过。截图 `target/native-validation/steps-disk-space/type-filter.png` 已核对匹配色块和灰色参照区。测试全用模拟快照。
- 开发 watcher 当前暂停。收尾需执行 `node scripts/dev-hold.mjs off` 并确认状态。工作区临时 locale 源文件在被忽略的 `target/space-type-filter-locales.json`。
- 后续第一步检查 `git status` 与最新文档记录提交。用户没有要求推送。

## 2026-12-27 磁盘空间实时预览与后台扫描（已完成并本地提交）

- 本地基线 `77da1dfe`，工作分支 `main`。初始工作区干净。本次只在内层 `Argus Nexus/` 修改，未推送、未扫描真实卷。
- 新增 `crates/argus-core/src/space/preview.rs`，从同一 Builder 索引维护有界目录统计，不复制完整扫描结果；普通扫描与 NTFS 快速扫描都以最新一份预览交给 UI，最多每 500 ms 一次。
- `src-gpui/src/frontend/pages/performance/space/render.rs` 展示目录色块及其内部文件色块。模拟步骤覆盖 8 文件与 600 文件两种规模，深浅主题均已完成目视检查。
- 移除页面切走、切换磁盘和最小化触发的自动暂停，显式手动暂停保留；窗口隐藏到托盘仍会取消并释放任务。
- `90362cf7` 已按项目身份本地提交，没有推送。提交后通过 `node scripts/build.mjs --quick` 生成免安装 Quick 测试包。归档 `target/ArgusNexus-space-preview-test-90362cf7.zip` 含 `ArgusNexus.exe` 和中文使用说明，SHA-256 为 `CABAF13DE9C0F9571E57D88C9367B964EE59DC65153471661AD37AEF0AD10E69`。快速构建 exe SHA-256 为 `2D80A9495A53CD8311191671C8FC7F986D2F9F24DCAD161E38B148EE5EA06ED7`。
- 更新 `docs/guide/performance.md`、`docs/architecture/host.md`、测试控制文档及九种语言的预览说明。
- 已通过核心空间测试 12 项（3 项按环境要求忽略）、应用空间测试 4 项、`cargo clippy --locked --offline -p argus --bin argus -- -D warnings`、i18n、三篇文档 lint、隔离 UI 步骤深浅主题各一轮，以及 `git diff --check`。
- 模拟扫描地图 A/B 两组显示约 2 FPS，帧 P95 变化约 +0.3%，私有内存约 +1.3%，每帧 CPU 周期约 +29%；对照时本机负载 10–48%，CPU ms/s 波动较大。场景只注入固定虚构索引，不访问文件系统。
- 一次 `rustfmt --check` 跟随读取了原有未格式化的 `crates/argus-core/src/space/layout.rs`，该文件没有本次改动；全工作区 rustfmt 会同时改写原有无关格式，已撤销这两处纯格式化副作用。用 `--config skip_children=true` 对本次触及的 Rust 文件分别检查。
- 已核对 SpaceKnife 作者公开功能说明。类别筛选/高亮可基于 Nexus 现有树图与文件类型统计独立实现，深层目录的火焰图可后续评估。快照比较会改变当前扫描结果只在内存的隐私边界，另需明确产品取舍，因此没有在本轮加入。未复制其实现或资源。参考：[SpaceKnife 作者功能介绍](https://meta.appinn.net/t/topic/93965?tl=en)。
- 提交后的打包 exe 已通过 `node scripts/ui-steps.mjs disk-space --executable target/quick/ArgusNexus.exe` 与浅色主题版本。测试只使用隔离虚构快照，未访问真实磁盘。包未签名，也没有安装运行。

## 2026-12-26 隔离特权服务验收与磁盘分析交接

- Git 基线为 `23cec9b6`，分支 `main` 与 `origin/main` 一致。Actions 验收运行 `51955552310` 基于该提交并成功。远程命令明确指定 `worlt/argus-nexus`，没有向 `Ray-lea/Argus` 推送。
- 一次性 Windows runner 构建并核验了当前安装包。管理员验收通过，覆盖服务安装、更新失败后的原文件回滚与恢复、授权记录丢失后的修复、IFEO 外部值保护和恢复异常留档、共享服务引用与最终清理、服务卸载。受限令牌数据清理通过，外部联接目标保持不变。
- 注册实机测试及临时标准账户计划任务撤销测试通过，临时账户已清理。本次实机组中的 NTFS 快速卷测试因没有专门准备 VHDX 而跳过，独立 VHDX 测试已在 run `51953882624` 通过。
- `argus-service` 本机离线单测 311 项通过、25 项按设计忽略。Actions coverage 仍为 `fullTaskAccepted=false`。跨账户任务授权/撤销、多副本撤销、交互式 UAC 拆分令牌及 PawnIO 硬件冲突等仍有缺口。
- 外接功耗计未提供，无法测得整机或扫描阶段的准确平均/峰值功率。已有 RAPL 数据仅为 CPU 封装软件估算。
- 报告已下载到被忽略的 `target/task-1-21-51955552310-artifacts/`。除非相关代码再改动，不需重跑这次管理员验收。

## 2026-12-26 NTFS 快速扫描错误 13 修复完成

- 已在管理员隔离 GitHub Actions runner 的一次性 NTFS VHDX 上复现并定位错误 13。根因为 NTFS 返回流布局版本 1，而解析器仅接受版本 2；修复后接受版本 1 和 2，并继续拒绝未知版本。
- 实测还发现 resident stream 的分配大小被快速扫描忽略。现在按 Windows 返回的 AllocationSize 计入，与普通目录枚举保持一致。
- 本机布局单测、`argus-core` 离线编译、目标文件 rustfmt 检查通过。Actions run `51953882624` 的 `space::tests::lab_fast_volume` 1/1 通过，临时 VHDX 已卸载并删除。
- `45720415` 与 `2ad82549` 已推送到 `worlt/argus-nexus` 的 `origin/main`。上游 `Ray-lea/Argus` 未推送，未扫描 C: 或个人磁盘。
- 独立特权验收已补跑，详见本文件顶部。外部功耗实测仍需外接功耗计。

## 2026-12-26 本机普通权限补充核验（部分完成）

- 本机测试进程处于 Windows Medium 完整性级别，Administrators 组为 deny-only，没有提权。
- 普通目录扫描用例通过：`cargo test --locked --offline -p argus --lib space -- --nocapture` 为 4/4；`cargo test --locked --offline -p argus-core --lib space -- --nocapture` 为 10 项通过、3 项按设计忽略。另显式运行 `space::tests::generated_tree` 4 次，每次扫描临时目录内 4,096 个文件和 64 个子目录三轮，12 个扫描耗时为 3.68–6.82 ms，逻辑空间 4,194,304 字节、分配空间 16,777,216 字节。测试自动清理临时目录。
- 百万条合成索引内存基准 `cargo test --locked --offline -p argus-core --lib space::tests::million -- --ignored --exact --nocapture` 通过。构建耗时 382.587 ms，节点、名称与子项数组 62,720,260 字节，进程私有内存增量 62,898,176 字节，进程峰值工作集 110,968,832 字节。该基准只在内存生成索引，没有创建或枚举百万个真实文件。
- 百万实体空文件普通扫描通过。临时树在 `target/` 下分成 1,024 个末级目录，共 1,000,000 个空文件和 1,041 个目录；创建耗时 58.064 秒，扫描耗时 590.920 ms。扫描前后进程私有内存增加 54,431,744 字节，测试进程峰值工作集 101,359,616 字节（覆盖测试进程整个运行期间，含建树阶段）。测试总耗时 146.11 秒，结束时自动清理整棵树；临时测试 harness 已移除。该数据来自普通权限 NTFS 目录枚举，不覆盖 NTFS 元数据快速扫描。
- 功耗映射测试通过：`argus-core` 传感器测试 28 项通过、1 项忽略；`argus-service` CPU 传感器测试 35 项通过、2 项忽略。
- `corepack pnpm exec node scripts/ui-steps.mjs disk-space` 通过，10 秒。该 UI 检查使用隔离模拟数据和虚构目录，只覆盖界面流程。
- `disk-space` 步骤已增加隔离的运行中扫描状态，固定注入 3,840 个已确认文件后通过 `scanning-progress.png` 核对 48 个色块槽位中的已着色进度、扫描中文件数和提示文案。该步骤仍不启动扫描线程、不访问文件系统。
- Windows `\Energy Meter(*)\Power` 软件计数器可在普通权限下读取。10 个 1 秒样本的 CPU 封装估算为 6.61–23.04 W，均值 14.50 W。样本只供软件参考，没有精确分离扫描阶段，不代表整机插座功耗。
- 这些结果没有覆盖真实管理员授权回收、NTFS 快速扫描或真实个人磁盘。实体树峰值数据只适用于本次普通权限合成测试。外部功耗计未使用，相关性能限制仍保留。

## 2026-12-26 原生磁盘空间分析收尾（实现完成，待本地提交）

- `60081ad4` 已加入原生磁盘空间分析。功能包含普通目录扫描、NTFS 元数据快速扫描、按账户和分区授权、一次性管理员授权、矩形树图、目录排行、大文件排行、文件类型统计、暂停继续取消、路径导航、打开文件位置与占用进程查询。扫描结果只保留在当前运行的内存状态中。
- 本轮保留两处生命周期修正，已由 `b33e7375` 提交。普通磁盘概览和详情页不会初始化空间分析任务，切换离开空间分析页时会暂停当前任务。空间分析没有启动时初始化的扫描线程，也没有后台自动扫描。
- 已验证 `cargo check --locked --offline -p argus --bin argus`、`cargo clippy --locked --offline -p argus --bin argus -- -D warnings`、`cargo test --locked --offline -p argus-view-logic`（237 项）和 `cargo test --locked --offline -p argus --lib space`（空间扫描相关 2 项，应用库共 4 项）通过。`node scripts/ui-steps.mjs disk-space` 通过，`corepack pnpm docs:lint` 通过，检查 111 个 Markdown 文件和 1,800 个 `docs/` 引用。
- 最终 Release 主程序 `target/release/ArgusNexus.exe` 为 40,558,080 字节，SHA-256 为 `566faf461e4d72dc3eec80a4c5ba9908616a1ec0c87465ae8de69427488ef493`。安装包 `target/release/bundle/nsis/Argus Nexus_0.8.6+1930.g60081ad_x64-setup.exe` 为 11,563,590 字节，SHA-256 为 `b3c05efa1b59e75bfc982e88fad3ae6953bd8776b4feb687525402f1059e245a`。相对空间分析前基线，主程序增加约 0.633%，安装包增加约 0.691%。
- Release A/B 记录显示 `space-final-fluid2` 的 CPU 差异约为 +8.9%，界面线程差异约为 +16.6%，私有内存差异约为 +0.7%。`space-final-lifecycle` 隐藏阶段 CPU 为 0，未观察到扫描后台 CPU，隐藏私有内存约高出基线 4.8 MiB。恢复阶段 CPU 与界面线程差异方向不完全一致，因此没有宣称性能回归已经解决。
- 仍未在真实管理员隔离环境运行 NTFS 快速扫描，未安装或启动特权服务，未运行安装包，未扫描真实个人磁盘，也没有瓦数测量。实际功耗、管理员权限边界和百万级文件的真实峰值内存需要后续专门环境验证。
- 5 份空间分析文档和交接记录已由 `aeb77894` 本地提交。当前不推送、不发布、不签名。

## 2026-12-23 官网文档品牌名称核查与修复（已本地提交，未推送）

- 检查范围为内层仓库的中文、英文官网文档与官网源码。当前产品介绍、操作说明和演示文案使用 Argus Nexus。保留 Argus 上游、Argus v0.8.0、Argus 0.3.4、旧数据来源、原版发布记录和实现中的技术标识。
- 隐私政策里指代当前应用的旧称已修正。七种网站语言词典各有 664 个键且键集合相同，历史发布标签 “Argus Releases” 继续指向上游版本。
- `website/src/lib/translate.ts` 与 HTML 翻译处理支持新旧品牌词典键兼容；回归测试确认兼容逻辑不会把 Argus v0.8.0 改成 Argus Nexus v0.8.0。
- 验证：`corepack pnpm docs:lint` 通过，检查 1,787 个文档引用；`corepack pnpm --filter @argus/website run build` 生成 577 条路由；官网 `check` 通过 19 项测试，并检查 313 个 HTML 页面和 32,549 个内部链接与锚点。
- `website/upstream/v0.8.0/` 未修改；本次没有推送或部署。工作区原有 `docs/development/performance.md` 仅显示 CRLF 行尾状态、没有内容差异，未纳入本次提交。

## 2026-12-23 Nexus README、指南与官网截图统一（已推送并部署）

- 用当前 Nexus 界面与隔离的模拟桌面重新生成 README 中英文浅色、深色截图共 4 张，以及使用指南简体中文和英文截图共 36 张。进程截图显示 Nexus 图标和 `Argus Nexus` 名称；英文指南按英文排序选中 Microsoft Edge，并在截图步骤里检查选中状态。
- 根 README 托盘图改用新版指南截图，移除旧版 `docs/images/nexus/tray-panel.png`。中英文开发说明、使用指南与截图生成测试同步更新。
- 为保留上游原版 README 的画面，把原有 4 张中英文截图按 Git blob 哈希原样存入 `docs/images/upstream/v0.8.0/`，九份 v0.8.0 原版 README 均改用这些独立文件。`website/upstream/v0.8.0/` 未改动。
- 验证：`corepack pnpm test` 298/298；`corepack pnpm docs:lint` 通过，检查 1,787 个文档引用；官网构建生成 577 条路由，`check:vercel` 17/17 项通过并检查 313 个 HTML 页面、32,541 个链接与锚点；`git diff --check` 通过。
- 提交 `8862c302` 已推送到 `main`；GitHub 的 Vercel 状态于 2026-12-23 05:11:06 UTC 显示 success。线上中英文指南页返回 HTTP 200，逐张下载并比较了全部 40 张页面图片，均与本地截图 SHA-256 一致。
- 线上验证覆盖页面 HTML 与图片字节，未另做浏览器窗口级截图验收；没有启动真实安装实例或截取用户桌面。

## 2026-12-22 文件占用功能说明与 Nexus 官网更新（已部署）

- README 九种语言和中英文使用指南已区分 Argus 原版已有的拖放查询，与 Nexus 新增的页面栏入口、Ctrl+L、路径输入和批量结束。路径输入格式已用表格归纳。官网首页以可交互功能模块展示路径输入，不使用功能截图；README 截图注明使用隔离测试与模拟数据。
- 版本说明模板及 v0.8.1、v0.8.2、v0.8.6 已发布说明现使用 GitHub 实际附件名。v0.8.6 说明功能继承关系；没有移动标签或替换安装包。
- `pnpm docs:lint` 通过，网站静态检查覆盖 313 个 HTML 页面与 32,541 个内部链接和锚点，17 项网站测试通过，`pnpm test` 294/294 通过。
- 提交 `ea3d73eb` 的 GitHub Vercel 状态为 success。README 指向的 `https://argus-nexus-silk.vercel.app/` 返回 HTTP 200，线上首页含 Ctrl+L 与路径输入内容。
- Cloudflare 工作流 run `51098746338` 因 `NEXUS_WEBSITE_ENABLED` 未开启而跳过。检查发现其固定配置目标为 `argustask.com`、`dl.argustask.com` 等上游域名，且仓库没有 Cloudflare API Token 和账户 ID。该门禁不应为 Nexus 官网开启。已通过 Vercel 项目完成 Nexus 网站更新，未改动 Cloudflare 配置。
- 线上 HTTP/HTML 与 Vercel 状态已核实；本机无头浏览器未能启动，未取得截图级目视证据。

## 2026-12-22 GitHub Release 更新清单修复（已完成）

- 已修复 GitHub 上全部正式 Release：v0.8.1、v0.8.2、v0.8.6 的 `latest.json` 和 `beta.json` 共 6 个资产。问题是清单里的 `Argus%20Nexus_...` 与 GitHub 实际的 `Argus.Nexus_...` 资产名不一致。
- 没有撤回或重建 v0.8.6，也没有移动标签。只替换清单中的 4 个平台下载 URL，安装包、更新说明和签名保持原样。v0.8.6 仍是 Latest。
- 当前使用 v0.8.5 的客户端读取 GitHub latest 清单，因此其更新入口现在已修复。无需重新构建 v0.8.5；用户可在应用内重新检查更新。未在本机运行安装器。
- 验证：全部 12 个清单平台 URL 对应真实 Release 资产；6 个 x64/ARM64 安装器地址 HEAD 返回 HTTP 200；六个远端清单重新下载后的 SHA-256 与上传文件相同；stable/beta latest 下载入口均得到修正后的 v0.8.6 清单。
- 本地原始清单备份：`../archives.local/2026-12-22/release-manifests-original/`。修复代码提交 `8155a129`，Node 测试 294/294、Rust updater 测试 31/31 通过。临时克隆中完成发布脚本、翻译与 `verify v0.8.7` 演练，推送尝试命中 `invalid.example` 并失败。真实仓库没有 v0.8.7 标签，也没有创建新 Release。

## 2026-12-22 0.8.5 测试版 扩展解除文件占用路径写法

- `typed_lock_path` 新增单引号、中文弯引号和角引号、单边引号、`file:` URL、`%变量%` 展开和重复反斜杠整理。
- 验证：路径定向测试 4/4；`argus` 库测试 512 通过、10 忽略；`cargo clippy -p argus --lib -- -D warnings`、格式检查、文档检查、verify 脚本测试 15/15、`release.mjs verify v0.8.5` 均通过。
- 安装包：`target/release/bundle/nsis/Argus Nexus_0.8.5_x64-setup.exe`，11,481,125 字节，SHA-256 `aedcc96fbd7cbb8585a4c68b4b8a2f8f6237e56355bb6e2c6587513152ff911b`。主程序文件版本为 0.8.5。NSIS 有既有 `SkipIfPassive` 未引用警告，打包成功。
- 提交 `10c11e9d` 与版本提交标签 `v0.8.5` 均在本地，未推送。其他语言更新日志保留脚本生成的英文原文，尚未翻译。

## 2026-12-22 0.8.4 测试版：解除文件占用（已提交，待用户安装实测）

- 功能在 `src-gpui/src/frontend/dialogs/file_lock.rs`：`typed_lock_path` 解析输入框路径，`bulk_end_targets` 决定“全部结束”的范围（不含资源管理器、服务、系统关键进程、启动时间未知的进程和 Argus 自身），结束前弹确认框。
- 入口：页面栏锁形按钮（`layout.rs` 的 `UNLOCK` 锚点）、Ctrl+L、“更多操作”菜单。页面栏从紧凑级别 `FOLD`（1）起把锁形按钮收进“更多操作”，所以 `draws_level` 对 `FOLD` 恒为 true；原 `has_choices` 恒为 false，已删除。
- 步骤 `file-lock-unlock` 已登记到 `scripts/lib/verify.mjs` 的 `file_lock.rs` 规则。`nav-icons` 与 `file-lock-unlock` 通过；截图确认 1000 px 显示锁形按钮、720 px 收起。
- 验证：fmt、clippy（argus、argus-service、argus-view-logic，`-D warnings`）无警告；argus 510 通过、10 忽略；i18n 9 种语言各 3122 键；verify 15 项；docs lint 通过。
- 版本由 `node scripts/release.mjs bump 0.8.4` 生成本地提交和 `v0.8.4` 标签，未推送。其他语言更新日志条目按脚本惯例为待译原文。
- 安装包 `target/release/bundle/nsis/Argus Nexus_0.8.4_x64-setup.exe`，SHA-256 `529089c8dc4515e355061c902385ebaec0086c725a1160c5c514c7f9eeb872c7`；`target/release/ArgusNexus.exe` SHA-256 `1b21464c120206009fb14301f452bcc5f7fdc05105c68b7b943b2d87edafb2b0`（文件版本 0.8.4）。x64 Release 构建与 NSIS 打包退出码 0，仅有已知的 SkipIfPassive 警告。

## 2026-12-22 0.8.3 测试版安装包：托盘卡片与特权服务随程序退出（用户实测通过，已提交）

- 仓库 `C:/D/A_code/Argus Nexus/Argus Nexus`，分支 `main`，基线标签 `v0.8.3`。改动已在本地提交，未推送。
- 托盘卡片根因：极简托盘模式会移除主窗口，触摸任务栏或桌面监控时重建的隐藏窗口还没有采样，卡片打开即关闭，而触摸停留事件只发一次。现在卡片先等待第一份采样再打开（`frontend/tray.rs` 的 `WaitingCard`，`backend.rs` 采样完成后 `open_waiting_card`），等待期间 `app_pump.rs` 不会把窗口再次收回托盘。
- 特权服务根因：服务注册为开机自启，且只有管理员能启停，普通权限的 Argus 退出时无法停止它。新增 `crates/argus-service/src/install/session.rs`：安装或更新服务时给授权账户开放启动和停止权限，并改为手动启动；Argus 启动时无 UAC 启动服务，退出时停止服务（`diagnostics::stop_service`）。
- 已安装的旧服务要经过安装包的提升权限更新步骤（`--argus-service-refresh`）才会拿到新权限，所以本轮交付安装包而不是免安装版。
- 安装包：`target/release/bundle/nsis/Argus Nexus_0.8.3_x64-setup.exe`，SHA-256 `6ee468b9f78fa174fe7f088ed67a4e5d3693964b1c04cda042c49227830cac67`。主程序 `target/release/ArgusNexus.exe` SHA-256 `3c1c814ed0503f2c58dbde06e48c00d24927bcccfdba7679d2df589f24c836e7`。
- 验证：fmt、clippy（argus、argus-service、argus-view-logic）无警告；argus 507 通过、argus-service 306 通过、argus-view-logic 235 通过；i18n 9 种语言 3113 键通过；Release 版托盘重建 4 轮（含交互）通过。
- 用户安装后实测：托盘卡片正常，退出后特权服务消失。未推送，推送和发布等用户明确提出。

# Argus Nexus 会话交接

## 2026-12-21 官网中英双语文档接续（最新）

- 用户已明确文档只需简体中文和英文，网站其他页面继续保持原有语言。64 篇 `docs-en/` 英文稿与中文文件集合一一对应。
- 已接入 `/en/docs/`、`/en/docs/dev/`、独立英文搜索索引、语言导航、sitemap、Markdown 副本及英文 `llms-full.txt`。英文页面明确标注为翻译草稿，因为历史发布标签没有英文稿，英文“稳定版”仍基于当前草稿。
- 修复英文文档的 Nexus 下载地址、数据目录、极轻量后台模式、AI 配置的程序路径与 MCP 名称、失效锚点和网站部署说明，并添加中英文文档文件集合一致性检查及英文搜索覆盖校验。中文索引和网站开发说明也已同步列出英文翻译草稿。
- `corepack pnpm --dir website run build` 成功，生成 577 条静态路由。`corepack pnpm --dir website run check:vercel` 通过，17/17 测试通过，静态检查覆盖 313 个 HTML 页面、32,353 个内部链接与锚点，并核验下载元数据。中文文档检查覆盖 1,778 个引用，168 个 Markdown 文件的格式检查无问题。
- 提交 `8656a7c5` 已推送到 `main`，GitHub 上 Vercel 状态为 success。线上 `/docs/`、`/docs/dev/`、`/en/docs/`、`/en/docs/dev/`、英文 AI 配置页、两份 64 篇英文搜索索引、`/en/llms-full.txt` 和 sitemap 均已返回 HTTP 200；英文 AI 配置页含 Nexus 主程序名与 MCP 名称。
- 独立无头 Chrome 和 Edge 检查进程都在启动时立即退出，没有生成截图。未关闭或重启用户浏览器。构建时 GitHub Release 请求失败，使用已校验的 v0.8.1 本地发行元数据回退。英文内容仍是需要后续维护的翻译草稿。

## 2026-12-20 回退到分叉之前的更新日志布局（最新）

- 用户明确要求回退到分叉之前。已从历史提交 `6387b3e1` 恢复更新日志的普通版本时间线，移除所有分叉图、分支轨道和后续版本导航卡样式。
- 保留当前简体中文来源说明修复以及网站其余 Nexus 内容。Nexus 最新版本仍按原页面逻辑高亮。
- `check:vercel` 通过，14 项测试、185 个页面和 18,007 个链接/锚点通过。`build:vercel` 生成 318 页，`git diff --check` 通过。
- 当前工作区改动尚未提交、推送或部署。GitHub 发布资产请求失败时使用仓库归档回退。无头浏览器仍无法启动，未取得截图。

## 2026-12-20 更新日志整页样式优化（最新）

- 用户指出左侧版本区域右半边空白，需要恢复完整内容。已把版本导航改成占满左栏的卡片式列表，版本与来源在左侧，日期在右侧，当前项有背景高亮。
- 同步优化页首统计胶囊、来源说明、正文版本标题、内容间距和移动端导航。当前方案继续使用单列版本列表，不恢复之前观感失败的分叉图。
- `check:vercel` 通过，14 项测试、185 个 HTML 页面和 18,007 个内部链接/锚点通过。提交 `abd5b124` 已推送，线上 `/changelog/`、`/en/changelog/`、`/zh-TW/changelog/` 均返回 200，并确认新导航类名已出现、旧分叉类名不存在。
- 浏览器无头进程仍无法启动，未声称完成截图目视验收。线上结构通过请求核验。

## 2026-12-20 更新日志撤掉分叉图并改为版本清单（最新）

- 用户认为分支图太丑、节点未对齐，并授权查找更合适的发布记录呈现方案。已撤掉所有分叉轨道与连接线，改为 Argus/Nexus 合并的版本清单，按版本号从新到旧排列，每条记录显示来源；页首说明 Nexus 基于 Argus `v0.8.0`。
- Nexus 最新版保持醒目卡片和标签。历史 Nexus 版本也已显示来源徽标。侧栏改成简单版本跳转目录，保留阅读位置高亮与锚点功能，窄屏目录横向滚动。
- 修复简体中文更新日志组件中的乱码。网站语言目录的旧“双分支按日期显示”描述已同步替换。
- `corepack pnpm --dir website run check:vercel` 通过：TypeScript、14 项测试、185 个 HTML 页面和 18,007 个内部链接/锚点通过。`corepack pnpm --dir website run build:vercel` 成功构建 318 页，`git diff --check` 通过。
- 浏览器视觉核对未完成。项目的无头浏览器一启动即退出；CDP 检测到 113 个常规 Chrome 进程，未关闭或重启用户浏览器。GitHub Release 资产请求失败，本地构建使用仓库归档数据。
- 当前改动未提交、未推送，生产站点仍是上一版分叉图。继续时先复核工作区差异，视觉检查条件可用时核对 `/changelog/` 桌面及窄屏，再按用户之前授权完成提交、推送和 Vercel 核验。

## 2026-12-20 更新日志分叉导航已重新设计（最新）

- 用户认为上一版双轨布局观感失败，并允许放弃原做法重新设计。参考 GitHub Network Graph 将不同分支放在独立轨道上的表达方式，Argus 主线改到左侧，Nexus 轨道从 Argus `v0.8.0` 向右接出。连接器只经过轨道间的留白，版本标题不会被线穿过。
- Nexus 版本按既有顺序显示，当前版仍高亮。Argus/Nexus 节点颜色选择器限定到各自直接条目，消除祖先选择器串色；移动端继续使用横向滚动版本条。
- `build:vercel` 通过并生成 318 页；`check:vercel` 14 项通过，静态校验覆盖 185 个页面、18,007 个内部链接/锚点；差异空白检查通过。
- 提交 `c6eef88d` 已推送。Vercel 状态 success；线上 `/changelog/`、`/en/changelog/`、`/zh-TW/changelog/` 均返回 200，页面 HTML 与生产 CSS 均包含新布局规则。
- 项目 Chrome 无头检查器启动即退出，未生成桌面或窄屏截图。上线检查确认的是 HTML/CSS 和响应状态，仍不能替代实际截图目视核验。

## 2026-12-20 更新日志导航改为双轨分叉图（最新）

- 用户指出上一版把 Nexus 放在 v0.8.0 下方，看起来像夹在主线里。现已重做左侧版本目录：Argus 主线轨道贯穿 v0.8.0 并继续向下，Nexus 版本显示在右侧独立轨道，弯折连接线从 Argus v0.8.0 节点接出。
- 桌面版本目录加宽以容纳两条轨道，窄屏仍使用横向版本目录。当前 Nexus v0.8.1 继续高亮。
- 本地 `build:vercel` 生成 318 页，`check:vercel` 14 项通过，静态检查覆盖 185 个页面及 18,007 个内部链接/锚点。构建产物确认含左右轨道、曲线连接器，并且不含旧分组卡。
- 提交 `6daf97f8` 已推送到 `main`，Vercel 检查成功。线上简中、英文、繁中页面均返回 200，HTML 含双轨分叉节点，生产 CSS 含并列轨道布局、弯折连接线和加宽侧栏。
- Chrome 和 Edge 无头启动仍失败，没能生成截图，所以线上版式仍缺少实际截图目视核验。GitHub Release 资产请求失败，本机构建按既有逻辑使用归档回退数据。

## 2026-12-20 更新日志 Git 式分叉效果（最新）

- 用户明确要求以 Argus `v0.8.0` 为分叉节点，页面要表现为一条原版主线从此处分出 Nexus 支线。已撤掉并列分组与独立分支说明卡，改为原版版本流中嵌入 Nexus 支线，版本目录同步嵌套显示；各支线按版本号倒序，Nexus `v0.8.1` 保留醒目标记。
- `corepack pnpm --dir website run build:vercel` 通过，318 个页面生成；`corepack pnpm --dir website run check:vercel` 通过，14 项测试、185 个 HTML 文件与 17,953 个内部链接/锚点校验通过；`git diff --check` 通过。
- 浏览器检查未能生成截图。项目 Chrome/Edge 检查器启动后进程立即退出，与此前环境故障相同。临时预览端口 `4388` 已关闭。
- 提交 `ebdfb40e` 已推送到 `main`，其 Vercel 状态已成功。线上简中、英文和繁中更新日志均返回 200，页面包含分叉轨道和嵌套版本目录，旧并列说明卡已移除；CSS 资源也包含新分叉样式。
- 线上检查确认的是部署 HTML 与 CSS 资源，没能取得实际截图。项目 Chrome/Edge 无头检查器仍启动即退出，因此画面细节和窄屏截图未能人工核对。构建期间 GitHub Release 资产请求失败，本机构建按既有逻辑使用仓库回退数据。

## 2026-12-20 更新日志分支视觉修复（最新）

- 更新日志现以 Argus `v0.8.0` 为分叉点，呈现 Argus 原版主线与 Argus Nexus 支线。两条记录按版本号由新到旧排列，Nexus 当前版 `v0.8.1` 保持醒目。
- 修复中文来源说明乱码；各分支采用独立锚点，并同步修正首页和下载页跳转。桌面版左侧版本目录可独立滚动，窄屏保留横向版本目录。
- 提交 `41109c56` 已推送至 `main`。GitHub commit status 显示 Vercel success。生产构建通过，`check:vercel` 通过，覆盖 185 个 HTML 页面、17,953 个内部链接与锚点，14 项网站测试全通过。
- 本地无头浏览器进程启动即退出，未取得截图；当前环境对公开站点的直接请求失败，因此未人工目视核对部署画面。构建期间 GitHub API 返回 403，Release 数据按项目既有离线归档回退。
- 用户要求释放预览端口。已停止识别为 Argus preview 的 `4321` 进程和本轮临时 `4388` 服务，两端口目前均空闲。

## 2026-12-20 官网更新日志来源分支与隐私修正

- `website/src/views/Changelog.tsx` 将 Nexus 和 Argus 原版发布统一按日期排序，以来源标记区分两条历史，并单独突出 Nexus 当前最新版。更新日志保留项目内历史；构建时从 Argus GitHub Releases 同步中英文正文，失败回退本地存档。
- `PRIVACY.md` 已更新 Nexus 独立更新线路、Vercel 托管和 `worlt/argus-nexus` 反馈入口；七种网站语言翻译一并更新。
- 验证通过：`corepack pnpm --dir website run check:vercel`（14 项测试、185 个 HTML 页面和 17,953 个内部链接/锚点）、`corepack pnpm --dir website run build:vercel`（318 页）、`corepack pnpm docs:lint`、`git diff --check`。
- 本机匿名 GitHub API 返回 403 额度限制，静态预览因此使用 13 条归档历史，没能展示在线拉取的 Argus `v0.9.x`。正文解析逻辑用合成中英文案例覆盖。无头 Edge 启动即退出，无法做浏览器截图。
- 仍需推送当前网站改动并监控 Vercel。部署完成后查看线上 `/changelog/` 是否按日期排序、Nexus v0.8.1 是否高亮、Argus 新版本是否出现，并检查中英文及其他语言隐私页。

## 2026-12-20 官网内容与稳定文档复核

- 修正稳定文档来源：本地未指定覆盖项时，`/docs/` 读取当前正式发行标签（现为 `v0.8.1`），`/docs/dev/` 读取工作区；分别指定 `ARGUS_DOCS_STABLE_REF` 和 `ARGUS_DOCS_DEV_REF` 时按指定提交读取。
- 修正用户指南中旧 Argus 官网、QQ/Telegram 联系方式、旧应用数据目录和原版简称。对照文档明确标出 2026-11-03 的 Argus 0.3.4 历史测量不代表 Nexus 当前性能；首页图表和七种译文同步标注历史版本，首页曲线说明改为演示负载。
- 重写网站开发文档，反映当前 GitHub Releases 直链、静态校验和本地 Vercel 兼容检查；标明现存 Cloudflare 配置使用上游域名，不能直接作为 Nexus 生产部署流程。
- 最新 `website build`、`website check`、`website check:vercel`、`docs:lint` 与 `git diff --check` 通过。最终静态检查覆盖 185 个 HTML 文件、17,971 个内部链接与锚点；13 项网站语言/下载测试通过。九种语言的首页、下载、更新日志和隐私页、文档及机器可读接口均从 `localhost:4321` 返回 HTTP 200。
- Release 版本为 `v0.8.1`。最新构建因本机连接 GitHub 超时使用仓库内回退元数据，`fallback=true`。四个发布文件的本地元数据检查通过，但无法下载文件本体重算哈希。
- 无头浏览器检查器启动即退出，截图视觉检查未完成。预览运行于 `http://localhost:4321/`。未部署、推送或提交。

## 2026-12-20 官网直链校验修复与预览

- 根据 GitHub Releases 当前发布形态移除静态下载镜像校验前提，网站构建与校验现在使用发布资产直链、SHA-256 元数据和更新清单签名字段；离线回退数据也能通过静态校验。
- `corepack pnpm --dir website build`、`corepack pnpm --dir website check`、`corepack pnpm --dir website check:vercel` 均通过。完整静态检查通过 185 个 HTML 页面和 18,009 个内部链接/锚点。
- 本地预览服务已在 `http://localhost:4321/` 运行，首页、下载页和 `/docs/dev/guide/settings/startup/` 返回 200。首页已呈现极轻量模式说明。
- 无头 Chrome 与 Edge 均启动即退出，视觉截图未完成。未部署或推送。继续时优先核查这批尚未提交的官网改动，并用可用浏览器完成视觉复核；不要覆盖既有工作区改动。
- 本轮通过 GitHub API 确认 `worlt/argus-nexus` 的 `v0.8.1` Release 已公开，更新时间为 `2026-12-20 04:28:40 UTC`。

## 2026-12-20 v0.8.1 发布等待跨平台 Clippy 修正

- `main` 与 `v0.8.1` 目前指向 `350478e3`。上个 CI Rust 版本夹具和 Windows 字符串比较问题均已修复，之后完整 workspace 测试通过。
- Release run `50499229204` 的第一次 CI 因 `g6-evidence` 锁测试超时失败。重跑后 Node 测试、rustfmt、常规 Clippy、全量 Rust 测试及 ARM64 Clippy 均通过，最后的 `Clippy (portable crates, macOS target)` 报告 `crates/argus-core/src/history/directory.rs` 中 `OwnedDirectory.marker` 在该目标未读取。
- 已将字段改名 `_marker`，Windows `AsRawHandle` 仍返回该句柄。本机 Windows 全量 workspace 测试、Clippy、Biоme、文档、国际化和 Node 测试复验通过。本机未装 macOS Rust target，尝试下载长时间无响应后停止。修复已提交并准备原子推送 `main` 与更新后的 `v0.8.1` 标签，再监控 Release run 到资产验收完成。
- 不触碰仓库外签名私钥。远端 `v0.8.1` 尚未发布 Release，可以按 `.github/AGENTS.md` 允许的方式更新此标签。

## 2026-12-19 v0.8.1 已推送，Release 工作流运行中

- 已将所有功能与 README 改动提交为 `3ede9eae`，快进合入 `main`。版本提交 `593431f6` 创建并推送 `v0.8.1` 标签。
- `main` 与标签已原子推送至 `origin`。GitHub Actions Release run `50488836511` 当前为 `in_progress`，须继续跟进完成状态与 Release 资产。
- 发布校验通过，更新日志翻译结构测试通过，README 文档检查通过。代码格式、i18n、Node 292 项、Clippy 和串行 Rust workspace 测试通过；并行 workspace 首次运行两项服务时序测试失败，复测通过。
- 若 Release workflow 成功，核对 GitHub Release 页面和 x64/ARM64 资产及双签名文件；若失败，查看 run 日志修复后按需重新打 tag。

## 2026-12-19 截图对比、README 更新与 v0.8.1 首发准备

用户已提供任务管理器截图，并明确要求完成后推送代码、合入 `main` 并发布 Release。

- README 中英文页已改为 Argus Nexus 介绍，并加入两张截图、实测数字及单机差异说明。任务管理器中两项进程合计由普通模式 101.9 MB 降至极轻量模式 12.5 MB，差值 89.4 MB，约下降 87.7%。
- 原英文 Argus 页面已移至 `readme/README.argus-v0.8.0.en.md`，新增 Nexus 英文页 `readme/README-Nexus-en.md`，以保留现有网站构建器所需的上游 README 结构。
- 首发更新日志已整理为 `v0.8.1`，包含主要功能、服务修复、单机内存测量说明与升级提示，并补齐九语结构。
- 当前分支 `codex/argus-nexus-identity-migration` 相对 `origin/main` 超前 3 个已有提交。待最后全量检查后，提交工作区改动，快进合入 `main`，生成签名更新日志与版本标签，验证 `node scripts/release.mjs verify v0.8.1`，再原子推送 `main` 与标签触发 GitHub Release。
- 文档检查、Biomе、i18n、Node 292 项、Clippy 全工作区均通过。Rust workspace 并行测试初次遇两项服务测试时序失败，单项重跑均通过；串行 workspace 测试已通过。新增发布日志的一致性测试也已通过。
- 独立静态复审未发现可确认的高/中风险阻断项，未做 VM 安装升级验收，也未核实远端 Secret 内容。

## 2026-12-19 本地 x64 Release 预览包交付（待实机极轻量模式内存截图）

用户已确认完成 GitHub 网页 4 项发布配置（3 个私钥 Secrets + `NEXUS_DISTRIBUTION_ENABLED=true`），暂缓提交与发版，先要求本地构建最新 Release 预览包用于实机对比并截取普通模式与极轻量模式的内存占用图。

已完成 x64 Release 优化构建与 NSIS 打包，交付至 `target/ArgusNexus-x64-release-preview-20261219/`（附 `SHA256SUMS.txt`，未覆盖历史候选包）：免安装版 `ArgusNexus.exe` 为 40,192,000 字节（SHA-256 `B7A59C6C93FEB7C9566C9C3B4C70DAE5B0FAE4686FED43DF42C31DDF423A6DA7`，与 `target/release/{ArgusNexus.exe,argus.exe}` 完全一致），安装版 `Argus Nexus_0.8.0+1859.ge2c2ac9_x64-setup.exe` 为 11,452,478 字节（SHA-256 `F2B2A9E6C910C610484D76FBB5908DAA9F874FC3F08FC9DA24E75330C89C6DE4`），PE 产品名/描述为 Argus Nexus，版本 `0.8.0+1859.ge2c2ac9`（本地未签名预览包）。针对该 Release EXE 的隔离 UI 探针 `ultra-lightweight-tray` 与 `about-links` 均通过；`corepack pnpm docs:lint` 与 `node scripts/notices.mjs --check` 通过。未运行安装包、未提交、未推送、未发正式 Release。下一步待用户测完极轻量模式内存并提供截图后，再按授权整理提交、合并至 `main` 并发布 `v0.8.1`。

## 2026-12-19 启用纯 GitHub Releases 更新渠道、生成双签名密钥并重开 Nexus 更新日志

按用户确认的 **纯 GitHub Releases + 免费代理（零服务器成本）** 方案完成代码改造与离线密钥生成：

1. **双签名密钥与公钥绑定**：扩展 `tools/update-signer/src/main.rs` 新增 `minisign-keygen` 子命令并补单测；在仓库外 `C:\D\A_code\Argus Nexus\archives.local\nexus-release-keys\` 离线生成 Ed25519 minisign 加密私钥、口令、ML-DSA-65 私钥及操作指引 `GITHUB-SECRETS-README.txt`（私钥绝不入仓）。公钥已写入 `resources/nexus-update.json`（minisign 指纹 `CAA09BBFEF003E66`、ML-DSA-65 Key ID `c6c1b05fee72b9dd`、`pqRequired: true`），并用 `argus-update-signer` + `node scripts/release.mjs check-signature` 完成签名与双验签实测。
2. **启用 Nexus 分发能力与 GitHub + 代理路由**：`crates/argus-app/src/config.rs` 在 Nexus 身份下返回 `Distribution::Configured`；`resources/nexus-public-links.json` 补齐 GitHub Releases 链接（`release_page` 自动补齐 `v` 前缀）；`src-gpui/src/updater.rs` 将 `mirror` 改为 `Option<OfficialMirror>`，Nexus 无自建镜像服务器，自动走 GitHub 直连与免费代理预设（安装包文件名空格编码 `%20`），隔离测试模式保持关闭更新。
3. **重开 Nexus 自有版本更新日志弹窗**：`src-gpui/src/frontend/welcome.rs` 通过 `NEXUS_FIRST_CHANGELOG_VERSION = (0, 8, 1)` 过滤上游 `<= 0.8.0` 记录并展示未来 Nexus 版本（`>= 0.8.1`）；恢复 `--updated` 弹窗、关于页“更新内容”按钮、设置 → 更新页更新日志卡片及左下角版本徽标点击入口。
4. **验证结果**：`cargo fmt --all -- --check`、`corepack pnpm lint`、`corepack pnpm i18n`（9 语各 3,105 键）、`corepack pnpm test`（292/292 通过）、`cargo clippy`（`-D warnings`，零警告）、`argus-app`（200 通过/10 忽略）、`argus-update-signature`（7 通过）、`argus-update-signer`（3 通过）、`argus`（507 通过/10 忽略）与 `git diff --check` 全部通过。未提交、未推送、未发 Release、未运行安装器或改动系统服务。下一步待用户完成 GitHub 网页 4 项配置并授权提交/推送与首个 `v0.8.1` 版本发布。

## 2026-12-19 修复免安装新版被旧管理员副本截胡、界面状态缓存滞后与管道误退出（v2 候选包）

用户双击上一轮候选包（`target/ArgusNexus-x64-service-autostart-20261219/ArgusNexus.exe`）后反馈进入设置页仍看到“特权服务：已停止”（这次没有 `0x8007042B` 报错），点击“启动服务”后即正常运行。核查 `argus.log`（`17:47:08.640`）、本机运行进程与源码后确认了三处根因：

1. **直接根因**：开启“管理员运行”时，双击新目录的免安装 EXE 会调用 `argus_service::admin::prepare()`。原来的 `admin::outdated()` 只比对受保护副本 `argus-admin.exe` 与 `grant.json` 中旧路径 `record.source`，完全不比对当前启动的 `current_exe()`，于是直接静默转发给 14:35 的旧 `argus-admin.exe`（SHA-256 `26E22767...`）启动并退出新版 EXE，导致上一轮的自动拉起代码根本没有执行。
2. **界面状态缓存滞后**：`src-gpui/src/lib.rs` 在后台自动启动特权服务后此前只发 `Control::Refresh` 刷新采样，没有把最新 `ServiceStatus` 推回 GPUI 前端缓存，且 `src-gpui/src/frontend.rs` 在已提权且已有缓存时跳过 30 秒轮询，导致设置页可能停留在旧的 `Stopped` / `StartPending` 状态。
3. **服务管道防误退出**：`crates/argus-service/src/pipe_server.rs` 在 `ConnectNamedPipe` 返回 `ERROR_OPERATION_ABORTED (995)` 时未检查 `stop` 事件就直接以 `Ok(())` 正常退出（退出码 0，绕过 SCM 恢复）。

源码修复：`crates/argus-service/src/admin/{image.rs,mod.rs,ticket.rs}` 新增 `outdated_for_current`（排除 `argus-admin.exe` 自身与 `argus-launcher.exe`，并把哈希缓存扩至 4 条），当用户双击新版或重编的免安装 EXE 时标为 `ADMIN_OUTDATED`，保留新版 EXE 在标准权限运行并由“设置 → 权限 → 管理员运行 → 修复授权”引导一次性 UAC 刷新，不静默提权未批准二进制；`src-gpui/src/{native_runtime.rs,diagnostics.rs,lib.rs,frontend.rs,frontend/backend.rs}` 增加 `HostEvent::PrivilegedServiceStatus` 在后台自动拉起成功后实时刷新前端状态卡片，并在 `StartPending` / `StopPending` 过渡态继续轮询；`crates/argus-service/src/pipe_server.rs` 增加 `classify_connect_wait`，仅在 `stop` 事件确实置位时才因 `995` 正常退出。

验证结果：`cargo fmt --all -- --check`、`cargo clippy --locked --offline -p argus-service -p argus --tests -- -D warnings`、`cargo test --locked --offline -p argus-service --lib`（304 通过、0 失败、25 忽略）、`cargo test --locked --offline -p argus --lib`（507 通过、0 失败、10 忽略）与 `git diff --check` 全部通过。已完成 x64 Release 正式构建，并输出新免安装候选包 `target/ArgusNexus-x64-service-autostart-v2-20261219/ArgusNexus.exe`（附 `SHA256SUMS.txt`，未覆盖之前候选包）：大小 40,183,808 字节，SHA-256 `1D759853E8F110695AE5210CD92E436A342159987A5FE35067DFD51DA3DC3C55`，PE 产品名/描述为 Argus Nexus，版本 `0.8.0+1859.ge2c2ac9`（未签名）。隔离 Release UI 探针 `service-damaged` 通过（1 通过、0 失败）。本轮严格遵守未提权、未改动本机系统服务/受保护副本/任务计划、未运行安装包、未提交或推送。下一步请用户完全退出当前运行中的旧版，双击打开 v2 候选包，并在“设置 → 权限”依次点击“管理员运行 → 修复授权”与“特权服务 → 更新服务”完成本机副本切换后实机验证。

## 2026-12-19 管理员启动时自动拉起已停止特权服务

用户反馈首次双击打开 Argus Nexus 时“设置 → 权限 → 特权服务”显示已停止（`进程意外终止。 (0x8007042B)`）且内核传感器不可用，手动点击“启动服务”后恢复。排查日志与源码后定位到两层原因：一是本机 `ArgusNexusPrivileged` 在 24 小时内累计 4 次意外终止（System 日志 Event 7034/7031，退出码 1067），达到 SCM 恢复上限（5/30/60 秒后第 4 次不再重启）后保持 `Stopped`；二是主程序启动路径此前只做只读 `argus_service::status()` 检查，即便软件本身已通过“管理员运行”以管理员权限启动，也不会自动拉起已停止的本账户特权服务，只有手动点击“启动服务”才调用 `argus_service::manage(Start)` 并刷新采样。

已在源码中修复启动自动拉起：`src-gpui/src/diagnostics.rs` 和 `src-gpui/src/lib.rs` 在后台启动检查中，仅当进程已提权、服务完整且授权给当前账户且状态为 `Stopped` 时，静默调用 `argus_service::manage(Start)`（不弹 UAC），启动成功后发送 `Control::Refresh` 刷新采样；`crates/argus-service/src/install/scm.rs` 兼容 `StartServiceW` 并发返回 `ERROR_SERVICE_ALREADY_RUNNING (1056)`，避免与 SCM 自动重启竞态误报错。

验证结果：`cargo clippy --locked --offline -p argus-service -p argus --tests -- -D warnings`、`cargo test --locked --offline -p argus-service --lib`（301 通过、25 忽略）、`cargo test --locked --offline -p argus --lib diagnostics::tests`（3 通过）、`cargo fmt --all -- --check`、`cargo check --locked --offline -p argus --bin argus` 与 `git diff --check` 全部通过。随后已按 `corepack pnpm exec node scripts/build.mjs --arch x64` 完成 Release 正式优化构建，并整理免安装候选包至 `target/ArgusNexus-x64-service-autostart-20261219/ArgusNexus.exe`（附 `SHA256SUMS.txt`，未覆盖既有候选包）：大小 40,171,008 字节，SHA-256 `622DC44B244A1FBC5747B6C7D63819A2986B297BCA5B8F955EE8A59BDB990555`，PE 产品名与描述均为 Argus Nexus，版本 `0.8.0+1859.ge2c2ac9`（未签名）。针对该候选包运行的隔离 Release UI 探针 `service-damaged` 通过（1 通过、0 失败）。按硬性规则未自行提权，未改动本机受保护的 `argus-admin.exe` / `argus-service.exe` / 任务计划 / 安装包，未提交或推送。下一步由用户退出当前运行的旧实例后运行新候选包，并在“设置 → 权限”中更新“特权服务”以及刷新“管理员运行”授权副本，使修复在本机生效；如后续再次出现 7034/1067 意外终止，再结合现场日志继续追查原始崩溃原因。

## 2026-12-19 首次自动打开问题记录

用户澄清：Argus Nexus 手动打开后一直运行正常，遇到的是第一次打开时没有自动弹出窗口，手动打开后即可使用。当前没有持续运行故障的报告。此前关于特权服务异常退出的历史记录与这次首次自动打开现象不是同一问题，不据此要求用户排障，也不卸载旧 Argus 或 PawnIO。此次按用户要求只记录现象，未改启动配置、未运行安装包、未提交或推送。

本轮只读核验显示 `ArgusNexusPrivileged` 当前为 Running，SCM 恢复配置为 5/30/60 秒重试。注意，已安装服务映像 SHA-256 为 `FEBB3AAA17BFF0B38DD436DF8B624419822826571D7BB82D43639DE71A6C8A71`，与当前源码恢复后的构建状态尚未重新核对；本轮没有触碰服务文件。若之后继续处理服务，应先核对源码构建与已安装映像一致性。该项与用户报告的首次窗口未自动弹出无已证实关联。

## 2026-12-19 特权服务异常停止后的恢复修复

已确认 1859 主程序面对的正式服务安装在 `C:\Program Files\Argus Nexus Privileged\argus-service.exe`，PE 产品名是 Argus Nexus，服务名为 `ArgusNexusPrivileged`，启动类型为 Automatic。显示的 `0.8.0` 是沿用的上游版本基线，不能据此认定它是 Argus 旧服务。Windows 有 7034 意外终止事件，SCM 报 1067，且服务没有任何失败恢复动作；这解释了为何服务崩溃后需手动启动，但事件记录没有保留崩溃原因。安装文件仍是 1856，主程序为 1859。

源码现已在服务首次安装及后续更新时配置有限恢复动作。失败后分别延迟 5、30、60 秒重启，第四次失败停止自动重试，并启用非崩溃失败恢复。新增注册与更新事务回归，恢复配置失败会回滚新安装。`cargo test -p argus-service --lib` 300 通过、25 忽略；服务 Clippy、应用 cargo check 和 Rust 格式检查通过。

2026-12-19 再查本机：`ArgusNexusPrivileged` 仍为 Stopped，正式服务文件仍为 1856，SHA-256 为 `373EA91C01E863D3B2D205D66A6262E0A3C497ED7411FD0EE73682440F38913C`。SCM `qfailure` 明确显示无恢复动作；系统日志最新 7034 时间为 2026-12-19 13:29:57，事件称服务此前已意外终止两次。应用日志未找到能说明崩溃根因的事件。普通权限下 `Start-Service` 被系统拒绝。尝试以提升权限执行修复时，会话审批策略 `Never` 拒绝了该提升请求，因此没有更改真实服务配置，也没有声称本机已修复。下一次必须在已获系统管理员令牌的受信维护入口中，将当前构建的服务更新到已安装位置并核对 `sc qfailure`，再验证重启行为。没有运行安装包，未提交或推送。

已按本机工具链重新构建当前工作区 Release，`target/release/argus.exe` 与 `ArgusNexus.exe` 为 `0.8.0+1859.ge2c2ac9`，均为 40,169,472 字节，SHA-256 `F3B8C52D34D45E444FE699FF1838996E9A3439C1930031D3F0D78768DE96A9F6`。`cargo test -p argus-service --lib` 300 通过、25 忽略，`git diff --check` 通过。检查 Argus 已注册的管理员任务实现后确认，它只负责按固定票据重新启动受保护的应用界面，不接受服务维护命令；更新服务需由提升后的应用执行。当前会话没有 Windows Computer Use / `node_repl` 工具，且提升命令被 `approval policy: Never` 拒绝。因此 Release 已构建但未被授权链采用，服务也未更新。不要覆盖用户现有候选包或更改管理员任务定义。

## 2026-12-19 免安装包启动旧版本问题已定位并整理交付

用户打开 `target/ArgusNexus-x64-about-refresh-20261219/` 后看到 `0.8.0+1856.g4f0b542`。已在本机复现并找到原因：受保护的管理员启动授权记录 `grant.json` 和 `launch.json` 原先都指向旧目录 `target/Argus-Nexus-x64-portable/`。任务计划程序通过旧管理员副本启动该映像，程序共用正式 Nexus 单实例标识，因此双击新版会落到仍运行的旧版。

已通过新版内置管理员维护入口把受保护授权源更新到关于页候选中的 `Argus Nexus_0.8.0+1859.ge2c2ac9_x64.exe`，并刷新受保护的 `argus-admin.exe`，其版本和 SHA-256 与 1859 候选一致。随后实际启动新版时，已在内存的 1856 管理员进程仍持有单实例并接收激活；安全退出和新版接管尚未完成。不要记录为已修好或让用户重复打开候选包。候选文件的 Release UI 隔离探针 `ultra-lightweight-tray` 通过。剩余工作是用可用的本机窗口控制能力正常退出旧应用，再启动原目录新版并核对运行日志 SHA-256 为 `26E22767...F21E5E`、版本为 1859。未强杀进程、未运行安装包、未提交或推送。

## 2026-12-19 关于页 Release 候选包已更新

此前提供的 `target/ArgusNexus-x64-local-working-tree/` 候选包实际仍是旧二进制，未包含关于页改动。已从当前工作区重新完成 x64 Release 和 NSIS 构建，并以隔离测试身份运行 `about-links --release`，探针通过。截图确认 Argus 上游与 Nexus 源码并排显示，更新内容入口、上游社区联系方式和维护者邮箱均已隐藏；上游版权、AGPL 许可和第三方声明仍显示。当前候选包在 `target/ArgusNexus-x64-about-refresh-20261219/`，SHA-256 见同目录 `SHA256SUMS.txt`。免安装版 40,168,448 字节，SHA-256 `26E22767CEC3736053AA9C0C7FC81F7A013B765EF8D257446200569B54F21E5E`；安装版 11,440,437 字节，SHA-256 `DB719454765D64574A22031D6F53D86BD175CB031BA9A4BC6803A0E6CD2C5F89`。两者未签名，安装器未运行，未提交或推送。构建有既有 NSIS `SkipIfPassive` 未引用警告，未阻止打包。

## 2026-12-19 关于页上游内容清理

已将 Nexus 仓库 `https://github.com/worlt/argus-nexus` 配置到关于页，并排在 Argus 上游源码卡片右侧。关于页不再展示上游更新内容入口，设置页隐藏上游更新日志选项；Nexus 版本号提示不再打开上游更新日志，更新后也不会弹出上游变更记录。Nexus 构建内置的上游静态更新日志对用户界面不可见。现有更新代码与设置存储保留，Nexus 分发能力仍为 `Unconfigured`，更新检查和安装继续失败关闭。

上游 QQ/Telegram 联系入口在既有工作区改动中已从 Nexus 关于页移除，本次复核确认不再渲染。保留 Argus 上游源码链接、上游版权/来源、AGPL 许可、第三方声明及 Argus 设置/历史导入说明。九种语言更新说明空状态已去除指向上游 GitHub Release 的提示。关于页 UI 探针现验证源码链接分别发出 `open_upstream_repository` 和 `open_repository`，并验证 Nexus 版本徽标不打开上游更新日志；定向 Rust 测试、格式检查和 i18n 检查通过。完整 UI 证据在 `target/native-validation/steps-about-links/`。

先前生成的 x64 Release 候选包未包含本次界面改动，已于 2026-12-19 重新构建并完成 Release UI 探针验证，当前候选包路径和哈希见本交接文件顶部记录。未运行安装程序，未提交或推送。

## 2026-12-19 本地 x64 Release 包待用户测量

根据当前工作区生成了 x64 Release 优化构建，包含免安装 EXE 与 NSIS 安装包，文件位于 `target/ArgusNexus-x64-local-working-tree/`。版本显示为 `0.8.0+1859.ge2c2ac9`，PE 产品名和描述均为 Argus Nexus；主程序与兼容入口同为 40,167,424 字节，SHA-256 为 `A2AB51EEBA8A92415EB7F8920378F6A89AC98C131A400E303A4D9ED57457BFA1`。免安装包和安装包均未签名，安装包为 11,438,632 字节，SHA-256 为 `6C7594B4A36B04F4D1179828BB72305BB214C7B2373CBBD1548EEEB6982F1D82`。构建有 NSIS 未引用 `SkipIfPassive` 函数警告，打包仍成功。

此包包含未提交工作区内容，构建元数据对应 HEAD，不能视为已签名或可发布的正式发行版。发行门禁保持关闭。没有手动启动应用或运行安装包，也没有测量极轻量模式内存占用。用户将用免安装版检查普通/极轻量模式并提供截图；收到截图后再整理 README。暂不推送或发布。

## 2026-12-18 卸载与维护失败路径定向复验

主程序部分复制失败与目标文件占用两项 Windows 临时文件测试通过；管理员副本提交事务故障注入 7 项通过；Nexus 数据树范围测试 2 项通过；NSIS 安装/卸载测试 10 项通过。卸载结构回归现检查复选框默认关闭、读取实际勾选状态、仅在勾选且非更新时执行 Nexus 专属清理助手。全量 Node 291 项、lint、docs lint 和 `git diff --check` 通过。

真实卸载 UI 点击和完整安装维护链故障注入仍未运行。本机未配置实验 VM，也没有 Windows Sandbox；仓库规则禁止在开发机运行安装包。改动尚未提交或推送，远端 runner 不能运行当前工作区内容。主程序与管理员副本的底层恢复证据不等于安装级验收。当前其余环境专属缺项及证据边界见 `nexus/ACCEPTANCE-1.21.md`。

## 2026-12-18 真实 Argus 导入 UI 提交与撤销通过

通过正式导入弹窗对真实 `%APPDATA%\dev.argus.taskmanager` 来源执行预览、UI 提交和 UI 撤销。隔离测试身份 `dev.worlt.argusnexus.test.real-argus-import-ui-26920` 的界面断言确认 11 项偏好成功提交并随后撤销；来源 `settings.json` 和 `preferences.json` 的 SHA-256 前后相同，测试进程退出码为 0、前台违规为 0，隔离目录已清理。截图和逐步结果在 `target/native-validation/real-argus-import-ui-26920/`。测试保护只在完整 Nexus 测试身份、绝对临时数据根和显式 `ARGUS_TEST_IMPORT_MUTATIONS=1` 同时满足时开放导入按钮点击，并清理遮挡按钮的测试通知。完整差异和验证范围见 `nexus/ACCEPTANCE-1.21.md`。

未运行安装包，未改正式 Argus/Nexus 数据、服务、驱动或注册表；保留现有工作区改动，未提交、未推送。

## 2026-12-18 UI 按钮验收前完整复验

真实 Argus 导入界面的只读预览已确认成功，详细报告及不写入边界见下节。随后完整重跑 `settings-import-dialog`，Rust workspace 串行全量测试与 Clippy，Node 全量测试 291/291、Rust 格式、应用 `cargo check`、Release 构建、lint、i18n、docs lint 和 `git diff --check`，全部通过。Release `ArgusNexus.exe` 与兼容 `argus.exe` 均为 40,162,304 字节，SHA-256 同为 `5095901C2BC586A67BBF0BB56E906A56F3F91CBBD9425D1E30AB95AC9233B9D1`，PE 产品名/描述为 Argus Nexus，版本 `0.8.0+1857.g1a3673a`。没有启动 Release 程序或安装器。保留全部工作区修改，未提交、未推送。

补充完成一次真实 Argus 配置的本机隔离提交/撤销，1 项定向 Rust 测试通过。来源文件保持只读，前后 SHA-256 一致；目标是临时 Nexus 测试目录且已清理。覆盖应用命令处理层，不代表正式 UI 鼠标操作。临时测试代码已移除。安装级剩余的主程序替换失败与管理员副本维护失败未执行，等待用户决定授权范围。

## 2026-12-18 真实 Argus 导入界面复核

复核发现并修复了三处导入弹窗缺陷：`settingsImport` 标题映射遗漏、onboarding 导入按钮没有注册探针锚点、弹窗缺少公共正文/页脚测量容器且表单初始化被放在非叠加分支。新增的 `settings-import-dialog` 回归现已通过真实界面点击，从 onboarding 打开并截图核对了标题、配置目录输入框、浏览/预览按钮与页脚。既有 `history-picker` 界面回归也通过。

隔离 fixture 回归只验证弹窗呈现。另一次 live 只读检查确实通过正式导入 UI 对 `%APPDATA%\dev.argus.taskmanager` 执行了预览：`results.json` 的 `real-preview` 记录 `settingsImportPreviewReady=true`、`hasError=false`，进程退出码为 0、失败列表为空，截图为 `target/native-validation/real-argus-import-ui-live/real-preview.png`。该运行身份仅获准设置来源路径和触发预览，没有提交或撤销能力；没有修改 Argus 正式数据。早先“未执行 UI 预览”的记录已由此证据更正。此前真实文件隔离导入引擎的提交/撤销验证仍有效，见 `nexus/STATUS.md`。普通账户仍是 Medium Integrity，需管理员/UAC、拆分令牌桌面或 PawnIO 硬件的验收限制保持不变。工作区既有改动保留，未提交、未推送。

## 2026-12-18 最终本机验证完成

当前工作区 Release 构建成功。`ArgusNexus.exe` 与兼容入口 `argus.exe` 均为 40,164,352 字节，SHA-256 同为 `F5AA8BCDF7F6DD6471FCA00AFDFF68C0257E9214BCF515E5C8C6D715EC3BC435`，PE 产品名与描述均为 Argus Nexus，版本 `0.8.0+1857.g1a3673a`。未启动应用或安装器。

最终本机检查通过 Rust 格式、workspace 全量测试、workspace Clippy、291 项 Node 全量测试、lint、i18n、文档检查和 `git diff --check`。Rust workspace 有 10 项需桌面环境的测试按要求忽略，其余通过。安装身份的 x64/ARM64 一次性 runner 升级冒烟及 Task 1.21 矩阵结果见 `nexus/STATUS.md` 和 `nexus/ACCEPTANCE-1.21.md`。

已新增并运行一次性本地验证程序，直接只读真实 Argus 用户数据，并将导入目标写入临时隔离目录后撤销/删除。偏好 11 项成功导入与撤销；设置文件中的 5 项均按副作用隔离或迁移策略排除；历史快照复制 9 天、33 文件、60,029,576 字节，源文件 SHA-256 对照一致。程序和临时数据已清理，未更改 Argus/Nexus 正式用户数据。该结果覆盖真实文件格式和导入逻辑，不涵盖安装后首次启动界面操作。

Task 1.21 coverage 明确保持 `fullTaskAccepted=false`。真实 Argus 文件导入引擎隔离提交/撤销、正式 UI 只读预览、UI 提交/撤销和导入弹窗回归均已通过。未覆盖项还包括不同版本降级、卸载界面清理选择、主程序/管理员副本维护失败恢复、拆分令牌桌面、多账户任务撤销/多副本撤销及 PawnIO 双服务硬件冲突。逐项上游差异和必要性判断见 `nexus/ACCEPTANCE-1.21.md`。这些路径包含 Nexus 新增或改造代码，不能因上游相同而跳过；其中部分可在明确限制适用范围的前提下延后。未在开发机运行安装包，也未提交、推送或发布。所有原有工作区改动保留。

## 2026-12-18 Rust 全仓格式整理完成

固定 Rust 1.100.1 工具链下已运行 `cargo fmt --all`，随后 `cargo fmt --all -- --check` 通过。格式化后完整 workspace 串行测试通过，GPUI 514 项中 504 通过、10 项因桌面环境要求忽略；workspace Clippy 使用 `-D warnings` 通过。全仓格式变更仅涉及 Rust 排版，保留了格式化前的工作区改动。未运行安装包，未提交、未推送。

## 2026-12-18 全项目检查失败修复

针对全量检查中的代码与规则失败完成修复，保留工作区原有改动。Node 全量测试现为 291/291 通过。模块依赖环通过让托盘菜单经宿主事件提交设置命令解除，托盘步骤已登记进验证映射；README 赞助者卡片检查调整为只校验仍包含卡片的 README，允许 Nexus README 移除上游赞助宣传后不再嵌入该区块。服务共享驱动测试移至文件末尾，工作区 Clippy 全通过，并修复其余被 Clippy 报出的等价简化。

当时存在的格式检查缺项已在本交接文件顶部单独整理完成。`cargo test -p argus --lib` 当时的 514 项结果为 503 项通过、10 项忽略、1 项因本机拒绝删除行为不稳定而失败。后续完整 workspace 串行测试已通过，详见 `nexus/STATUS.md` 顶部最新记录。未提交、未推送、未运行安装包。

## 2026-12-18 安装身份迁移验收完成

本轮在 GitHub 临时 Windows runner 完成 x64 跨构建升级验收，Actions `50234629040`，受测源码为 `1a3673aabb27effa403c99551f7a6ceed76d8c4b`。旧构建 `0.8.0+1855.g4eb2d57` 升级至 `0.8.0+1857.g1a3673a` 后，安装版主程序身份为 `ArgusNexus.exe`；旧布局中的 `argus.exe` 被刷新为新构建，两个入口均成功启动。设置完整保留，7 个历史文件保留且新构建继续写入其中 5 个，普通卸载成功并保留设置和历史。该运行也完成双产品两种安装顺序、10 项安装目录/数据目录/联接冲突、特权服务更新失败恢复、IFEO 恢复和跨账户共享服务引用检查。8 个作业全部成功，coverage 如实为 `fullTaskAccepted=false`。报告保存在 `target/acceptance-20261218/task-1-21-live-50234629040/`。

Package run `50234624466` 的 ARM64 构建、旧 `argus.exe` 布局升级冒烟、静默安装/卸载和制品上传全部通过。此前 Package run `50231044238` 已通过 x64 旧名布局升级冒烟。隔离样本设置/历史导入（8 项/4 项）、`pnpm i18n`（9 种语言各 3105 键）也已通过。

仍未实测真实用户 Argus 数据导入、不同产品版本降级、交互式卸载清理勾选、拆分令牌桌面、多账户任务撤销/多副本撤销及 PawnIO 硬件冲突。它们不阻碍本次可执行身份迁移矩阵收尾，不能写成已通过。未在开发机运行安装器，未提交、未推送、未发布。其他未提交工作区改动保留。

修复前的全量检查记录如下，最新结果见本节上方。Release 构建通过，主名与兼容 EXE 同字节且 PE 身份为 Argus Nexus。迁移相关 Rust 定向测试（身份、安装器、更新、版本比较、设置导入、历史导入、服务身份与回滚）通过，`pnpm lint`、`pnpm i18n`、`pnpm docs:lint`、`git diff --check` 通过。当时完整 Node 测试 291 项中 288 通过、3 失败，涉及工作区模块依赖环、README 支持者标记和未接入验证器的托盘步骤；现已全部修复。Rust workspace 测试当时有 4 项环境/权限失败，包括 `argus` 删除权限断言、`argus-core` 管理员拒绝和现存任务枚举、`argus-service` Program Files 组件探测。格式与 Clippy 的最新状态见上方记录。结果日志保存在 `target/acceptance-20261218/`。网站语言测试发现并修正了 Nexus 预览将已移除的上游联系方式当成必需翻译的问题，9 项定向网站语言测试现通过。

## 2026-12-18 安装版应用文件名迁移

已将 Nexus 安装版主程序名设为 `ArgusNexus.exe`，同时在每次安装/更新时先把新版映像安全复制到 `argus.exe`，作为旧快捷方式兼容入口。Argus 上游身份仍使用 `argus.exe`。安装目录注册、显示图标、快捷方式、新开机自启使用新主名；旧入口参与安装更新识别，卸载同时清理两者。服务维护、更新识别、安装目录归属检查、SignPath、package/release/nightly 与 Task 1.21 验收已同步。

验证通过：Rust 1.100.1/MSVC x64 Release 构建；NSIS 3.13 新版与旧名布局安装包编译；Node 工作流/安装器/身份测试 25 项、卸载冒烟测试 5 项、Rust 应用身份测试 16 项；此前 Rust 更新身份/安装复制器/活动身份测试和服务目录相关测试。新旧 Nexus EXE 均为 40,165,376 字节，SHA-256 均为 `22C6FC963B7EDE370CEA75BA72F0B6E6A0B8E2D3E0B1326E128C2A20F9CC5DBA`，PE ProductName/FileDescription 为 Argus Nexus。服务 crate 的 Program Files 目录权限用例此前在本机失败，归因于既存运行器权限条件。NSIS 对未引用函数 `SkipIfPassive` 输出警告，但两包均成功生成。

旧名布局安装包只用于一次性模拟既有安装，位于 `target/release/bundle/nsis/`，后缀 `-legacy-name-setup.exe`。不发布该测试包。正常安装包同目录生成。Package workflow run `50231044238` 已在一次性 Windows Server 2025 x64 runner 成功完成，提交为 `1a3673aabb27effa403c99551f7a6ceed76d8c4b`。旧名布局安装后覆盖升级通过，`argus.exe` 已刷新到新构建，旧兼容入口和 `ArgusNexus.exe` 均启动成功，设置保持、历史从 7 个文件增至仍有 5 个由新版写入，日志无错误；静默卸载成功并保留设置与历史。Package 的常规静默安装/卸载和更新安装类型检查也通过。该冒烟使用同一应用构建生成旧布局安装器，证明文件名布局迁移，不证明不同软件版本间升级。本轮没有在开发机运行安装器。此前分支提交已推送至专用测试分支；未合并 `main`、未发布。工作区内驱动、托盘等其他改动均保留。

2026-12-18 验收结论：Package workflow run `50231044238` 在一次性 Windows Server 2025 x64 runner 全部通过。实际覆盖旧名布局安装、就地升级、旧入口刷新、新旧入口启动、设置保留、升级后继续写历史、日志检查、静默卸载与设置/历史保留。详见 `nexus/STATUS.md`。不同应用版本间升级、真实 Argus 数据导入和 ARM64 安装迁移仍未由本轮覆盖。本轮不在开发机运行安装器。工作区内未提交的驱动、托盘、品牌与文档改动均保留。

## 2026-12-17 极轻量后台模式开关入口

用户指出设置里找不到极轻量开关。现已将开关放进“设置 → 启动与后台”，删除“组件 → 托盘”中的重复入口；托盘快捷面板底栏增加叶子图标开关，系统原生托盘右键菜单增加带勾选状态的同名设置。入口通过原有 `SetUltraLightweight` 命令持久化并更新后台采样策略。另依用户前条消息，托盘悬浮卡片底部重复的“打开 Argus Nexus”按钮已移除。

`cargo check --locked --offline -p argus --bin argus`、开发版 `cargo build --locked --offline -p argus --bin argus`、相关 Rust 格式检查通过。隔离截图位于 `target/native-validation/ultra-lightweight-toggle/`，前台违规 0。当前桌面没有弹出真实原生托盘菜单。步骤点击没有用设置值断言证明开关状态变化，原生菜单与设置保存仍需后续定向验收，不要描述成已实机验证。

## 2026-12-17 Argus 与 Nexus 共用 PawnIO 试用构建

按用户要求先尝试两款程序同时使用传感器。开发机上的旧 Argus 特权服务 `ArgusPrivileged` 正在运行，文件版本为 0.8.0；PawnIO 2.2.0 正在运行，文件位于 Windows DriverStore，签名状态为 Valid。上游 Argus v0.8.0 与 Nexus 传感器代码使用相同的 `Global\Access_PCI` 和 `Global\Access_ISABUS.HTP.Method` 互斥锁。Nexus 当前改为允许两边服务并行，但只有 PawnIO 已通过现有检查并处于 Ready 时才复用；检测到需要启动、安装、更新、修复或迁移驱动时仍拒绝操作。SCM 状态无法确认时也保持关闭。修改未推送。

本地 x64 Release 免安装试用文件在 `target/Argus-Nexus-x64-shared-pawnio-trial/Argus-Nexus_0.8.0_x64_shared-pawnio-trial.exe`，SHA-256 `15dcaea0cbe715678e8dd881f14fc100bcb0edabdee921611b87715731bb1cf3`。同目录有 `SHA256SUMS.txt` 和 `README.txt`。这是未签名本地试用构建，不是 Release。

互斥服务状态测试 5 项、共享时只接受 Ready 计划测试 1 项、未知运行版本拒绝共享测试 1 项通过；Release 构建通过。隔离 UI 实测约 30 秒，程序退出码 0、前台违规 0，实时普通采样正常；测试身份会刻意禁用内核传感器，因此不算 PawnIO 双服务验收。另以 Nexus 正式身份执行只读 `ensure_ready` 实机检查，确认 Argus 服务活跃、Nexus 特权服务运行且已授权，但该已安装服务的 Ping 没有返回运行中 PawnIO 版本，Nexus 按设计拒绝共享并返回 NotReady。尚不能证明硬件双服务兼容。当前不能自动退回到停止旧 Argus 服务，因为项目规则禁止代理改动本机真实服务；用户可选择在自己的维护窗口停止旧 Argus，再单独测试 Nexus。服务 crate 既有 Program Files 路径测试本机仍失败，和本次改动无关。

## 2026-12-17 x64 测试安装包与免安装包

按用户要求生成可供本人试用的 x64 测试包，并推送构建入口。提交 `4eb2d57d` 允许 `workflow_dispatch` 手动生成未签名测试包，Nexus 正式发行开关仍关闭，`release.yml` 正式发布门禁未改。GitHub Actions `50049473889` 全绿，包含 x64 构建、临时运行器静默安装/卸载、SHA-256 清单和 Artifact 上传。制品名为 `Argus-x64-4eb2d57d43268baf732e16de1eba558420edd18c`，内含安装程序、免安装 EXE 和校验清单，保留至 2026-12-31 12:22 UTC。制品 SHA-256 为 `0484778e4e51577eba00313e24abe63b1e2b78eb1be05aa945df41a8a5b36c85`。这是未签名试用包，不是 Release；没有在开发机运行安装程序，也未做签名、正式 Release 或 ARM64 构建。下载入口为 Actions 运行 `50049473889` 的 Artifacts 区域。新会话无需重跑构建，可直接用 GitHub CLI 下载该 run 的 Artifact。

## 2026-12-17 官网恢复 Nexus 品牌与文档内容

按用户要求恢复官网中被 Task 1.22 清空的文档正文、搜索索引、Markdown 页面接口和完整 `llms-full.txt`。网站显示 `resources/logo.svg` 与 `resources/icons/icon.ico` 中的 Nexus 标志；文档入口清楚区分 Argus v0.8.0 原版存档与当前仓库的 Nexus 开发文档，并在正文及 Markdown 输出中说明来源和发行状态。精简根 README 后，系统要求摘要改从本地保存的上游完整 README 提取。修复预览构建隔离缓存时静态导出目录未随 `ARGUS_NEXT_DIR` 调整的问题。

Vercel 预览构建、文档/品牌/索引验证、TypeScript 检查、网站语言测试 9 项，以及浏览器检查均通过。浏览器在 1440、768、390 px 检查首页、文档导航、版本切换和搜索，每种宽度搜索到 48 条结果；截图在 `target/official-web/review/nexus-docs-20261217-final/`。构建产物里的 SVG 与 ICO 分别和 Nexus 源资源逐字节一致。用户已授权本轮提交并推送，未手动部署网站。浏览器额外输出目录 `website/target/` 已加入网站 gitignore。

## 2026-12-17 README 视觉整理

按用户给出的 GitHub 展示截图，恢复原版的居中品牌头部、简短标语和横向导航，并以适配明暗主题的上游应用截图作为首页主视觉。将原有基线功能预览前置，合并重复文档入口，将快捷键、上游多语言入口、官网徽章和签名细节收进折叠区，保留原版 README 与 logo 文件及签名锚点。项目说明仍明确标注预览来自 Argus 0.8.0，Nexus 尚无独立安装包。

README 定向 markdownlint、AutoCorrect、docs 引用检查，以及 README 功能演示、官网徽章和 fixture 定向测试通过（8 项）。全量 `node scripts/docs-lint.mjs` 发现 `nexus/HANDOFF.md`、`nexus/STATUS.md` 各有一处既存重复标题，与本次 README 修改无关；未整理全仓文档。未做浏览器截图实测、提交或推送。

## 2026-12-17 简体中文 README 精简与上游完整版归档

按用户要求，将仓库首页 README 从嵌入大段 Argus 原版介绍调整为简洁的 Nexus 项目说明，列出项目状态、入口、基线功能、系统要求、构建方式、常用快捷键、文档、贡献与许可。保留网站演示所需的 7 个功能卡片、各语言导航、官网徽章和 `code-signing-policy` 锚点及上游签名/责任人/隐私信息。

将用户本地 `Argus-0.8.0/README.md` 的完整原文副本加入 `README.argus-v0.8.0.md`，配套的 `readme/upstream-argus-v0.8.0/logo.svg` 与上游 v0.8.0 原始 blob 完全一致。完整 README 正文与本地原文件逐字比对一致，仅把 logo 图片路径指向配套原版 logo。八份完整上游译文也改为引用该原版 logo；简体中文 Nexus 首页继续使用 Nexus 标志。

`pnpm docs:lint` 检查 10 份 README 通过，1701 个 docs 引用通过；README 演示、徽章及数据 fixture 定向测试 8 项通过。本轮仅做本地提交，未推送。

## 2026-12-17 Logo 修改已推送

用户确认深黑版本并要求推送。Logo 修改提交 `495965c0`（点阵镜像）与 `3fc0d97b`（底色加深）已推送至 `origin/main`。推送前核实远端没有新增提交，推送后本地 `HEAD` 与 `origin/main` 均为 `3fc0d97b75b81436ac4d5462d025ffd2a8bfa574`，工作区干净。此次只推送代码，未手动触发网站部署，也未验证线上页面或 Windows 外壳缓存。

## 2026-12-17 Logo 深黑底色复调

用户反馈前版底色不够黑，已将 10 份 SVG 的底板改为深石墨黑渐层（`#25292e` 至 `#050608`），显著降低表面反光与冷色感，同时保留克制的灰色边缘层次。点阵、镜像方向、外形及小尺寸几何均不变。重新生成 32 px PNG 和 11 尺寸 ICO，网站派生图标/favicon 已同步。

新验证脚本基于现有 SVG 检查材质色值与形状坐标不变。10 份 SVG XML/几何核对、ICO 全尺寸和 PNG 帧核对、网站主图及各图标逐字节核对均通过。已复看新版对照预览。未运行完整应用、安装器或完整网站构建，未推送或部署。预览及脚本快照在 `archives.local/2026-12-17-logo-update/`。开发自动重建暂停状态已解除。

## 2026-12-17 Logo 点阵镜像与底板材质调整

用户要求将截图红框内的点阵左右镜像，并改善黑色底。首轮灰黑渐层变化过弱，收到反馈后改为带冷色表面反光的深石墨底板，配合方向性边缘明暗。已修改 `resources/logo.svg` 和 9 份 `resources/icons/logo-*.svg`，继续保留 SVG 矢量格式、顶部三个圆点、外框轮廓和各尺寸像素对齐。点阵按自身水平范围镜像，蓝色列位于左侧。不加发光、光晕或持续动画。

通过原有 `scripts/icons.mjs` 重建 `32x32.png` 与包含 11 个尺寸的 `icon.ico`。本轮检查了 10 份 SVG 的 XML、点阵镜像和顶部元素保留、统一材质定义、ICO 尺寸以及 PNG 与对应 ICO 帧一致性，并查看原版与新版及深浅背景多尺寸对照图。网站生成资源已同步并逐字节核对主图、6 份小尺寸 SVG 和 favicon。

本轮仅做本地资源修改与提交，未推送、未部署，未运行完整原生应用、安装器或完整网站构建。上线和实际 Windows 外壳缓存效果尚未验证。预览与本地验证工具归档于 `archives.local/2026-12-17-logo-update/`。开发自动重建暂停已解除。下一步请用户确认视觉效果，明确要求更新线上站点后再推送和部署。

## 2026-12-17 Vercel 无 Git 历史构建修复补充记录

## 2026-12-17 Nexus 网站身份与内容清理（已推送并部署）

本轮将 Nexus 网站的首页、联系入口、应用演示“关于”页、更新弹窗和隐私/安全说明调整为 Nexus 自身状态；移除原作者官网、邮箱、QQ群、Telegram、赞助者、上游发行入口和不适用的性能/AI 宣传。保留 Argus 上游来源说明、AGPL 许可证、第三方声明与 Nexus 未发布提示。

网站公开文档路径目前只展示上游来源/许可说明，不再展示未经 Nexus 审查的 Argus 稳定版或开发版正文。文档搜索索引为空，Markdown 与语言模型文档接口返回来源提示。原始文档仍在仓库，供来源核对。

Vercel 专用构建生成 318 个静态路由，TypeScript、9 项网站语言测试及 `check:vercel` 通过。新增发布产物扫描覆盖 HTML、JS、JSON、TXT 和 Markdown，未发现原域名、邮箱、QQ群号、Telegram 或上游 GitHub 仓库路径。G6 独立工作树未修改。

提交 `a72789438c1e996969eea48515e0b98df32a363c` 已推送至 `worlt/argus-nexus` 的 `main`。GitHub 的 Vercel 检查状态为 success（Deployment has completed）。本次只部署网站预览，没有创建 Nexus Release、签名应用或启用 Cloudflare。

## 2026-12-17 Vercel 无 Git 历史构建修复

## 2026-12-19 15:51 特权服务修复已应用并核验

已通过 Windows 标准 `RunAs` 提升调用当前 Release 内置的 `--argus-service-manage update <当前用户 SID>`，由 Argus 自身事务更新服务，没有运行安装包，也没有更改计划任务。

- `C:\Program Files\Argus Nexus Privileged\argus-service.exe` 已更新至 `0.8.0+1859.ge2c2ac9`，PE ProductName 为 Argus Nexus，大小 40,169,472 字节，SHA-256 与 `target/release/ArgusNexus.exe` 完全一致，为 `F3B8C52D34D45E444FE699FF1838996E9A3439C1930031D3F0D78768DE96A9F6`。
- `ArgusNexusPrivileged` 状态为 Running，退出码 0；更新后持续运行至少 8 秒，PID 未变化。
- `sc qfailure` 确认 5、30、60 秒重启，第四次失败停止重试，重置周期 86400 秒；`sc qfailureflag` 确认非崩溃失败也执行恢复。
- 服务 crate 测试复跑 300 通过、25 忽略；`git diff --check` 通过。

本机配置和运行状态已修复。尚未人为终止服务来制造崩溃，因此恢复动作的真实故障注入未执行；此前 7034 事件的原始崩溃原因仍无法从现存日志确定。保留所有工作区改动，未提交、未推送。

## 2026-12-19 管理员维护入口核查补充

用户已明确授权继续操作。当前 Codex shell 的 Windows 访问令牌仍为 Medium Integrity，Administrators 组处于 `Deny only`，因此它不具备修改 Program Files 服务文件或启动 LocalSystem 服务的系统权限。这里的“full access”开放了工作区文件访问，没有把 Windows 进程提升为管理员令牌。

已检查现存任务 `ArgusNexus.dev.worlt.argusnexus.<SID>`：其 `RunLevel` 是 Highest，但执行固定的 `argus-admin.exe --argus-admin-run $(Arg0)`，只接受 Argus 生成并校验的启动票据。服务维护需要该程序走 Argus 管理界面及其受信事务。不得通过篡改票据、伪造任务参数或创建提权代理来绕过安全边界，也未修改任务定义。当前工具环境没有 Computer Use 的 `node_repl`，因此无法操作这个界面完成服务替换。

最新只读核验显示服务仍为 Stopped，正式镜像为 1856，`sc qfailure` 没有恢复动作；工作区 Release 主程序为 1859，但服务构件尚未复制到安装目录。代码测试通过只证明修复逻辑，不代表本机服务已修复。之后应在提供 Windows Computer Use 且保留本机已授权管理员维护入口的会话中，由 Argus 界面应用构建并复核 SCM 恢复设置。没有运行安装包、没有改管理员任务、没有提交或推送。

网站预览的稳定版文档已从 Argus v0.8.0 提交 `ce337336127e43fd410759c22668ac285636fa7d` 导出为 `website/upstream/v0.8.0/` 快照，附来源说明和 AGPL-3.0-or-later 许可证。Vercel 预览生成稳定文档时读取快照，不再查询 `v0.8.0` 标签或该历史提交；软件语言列表读取随仓库提交的目录。完整 `corepack pnpm --dir website build:vercel` 与 `check:vercel` 已在浅克隆（`git rev-parse --is-shallow-repository` 为 true，且无标签）中通过，生成 254 个页面。主工作树相同构建和定向检查也通过，网站语言测试 9 项通过。浅克隆中存在 Next.js 提示工作区文件位于嵌套仓库之外，此提示不影响构建或检查。

代码和本交接记录尚待提交推送。Vercel 导入应选单项目并把 Root Directory 设为仓库根目录 `.`，使用根目录 `vercel.json`；不要导入多服务项目。G6 独立工作树保持原样。

## 2026-12-17 Vercel 构建修正

Vercel 日志显示实际构建来源为 `worlt/argus-nexus-website`。该仓库由 Vercel 单次导入生成，没有 Git 历史中的 `v0.8.0` 标签。完整仓库 `worlt/argus-nexus` 保留对应上游文档提交 `ce337336127e43fd410759c22668ac285636fa7d`，但没有公开该版本标签，以免与 Nexus 版本发布混淆。预览构建已改用固定提交号，并在移除全部 Git 标签的完整历史克隆中通过构建和定向测试。仍需将 Vercel 项目 Git 来源切换到 `worlt/argus-nexus`，根目录使用仓库根目录。

## 2026-12-17 Task 1.22 当前结论

Task 1.22 的 Nexus 更新信任根与发布身份适配已完成，Node 定向测试 42 项、Rust 信任根隔离 1 项及更新清单测试 2 项通过。提交 `c7c71e0d` 已推送至 `origin/main`。公开仓库 `worlt/argus-nexus` 为 PUBLIC，主分支应保持与远端同步。公开历史、当前文件和本次差异的常见私钥头、GitHub/AWS/Stripe/Google/Slack/Azure 凭据扫描未发现匹配。GitHub Secret Scanning 已启用、开放告警 0；non-provider pattern scanning 关闭，故扫描并非所有凭据格式的穷尽证明。

发布身份通过独立 `resources/nexus-update.json` 与 Nexus 产品身份绑定，更新验签不会回退到 Argus 上游公钥。发布工作流使用 Nexus 专属 Secret 名称、产物名和网站门禁。当前没有 Nexus 签名密钥或 Cloudflare Nexus 项目条件，`NEXUS_DISTRIBUTION_ENABLED=false`，无 Actions secrets，未签名、未推标签、未发 Release、未部署网站。不得复用 Argus 上游密钥、域名、SignPath 或 Cloudflare 项目。

G6 工作树 `target/worktrees/g6-nexus-20261212-bcc19ba4` 保持独立，含其原有未提交改动，严禁清理或覆盖。全量 `pnpm test` 的 4 个 Windows `uninstall-smoke` 子进程返回 101，未通过；与本次发布适配文件无关。Rust 定向验证已使用 `Use-ArgusBuildEnvironment.ps1` 加载项目工具链。提交后文档状态更新还需提交推送。

## 2026-12-17 Task 1.22 发布身份适配进展

当前工作树正完成 Task 1.22 的发布身份隔离。`resources/nexus-update.json` 已包含 Nexus 专属的产物前缀和更新说明命名空间。发布脚本与验收逻辑改为从 Nexus 身份读取 `Argus Nexus` 文件名，并从独立更新配置读取密钥；空 Nexus 公钥不会回退到 `resources/app.json`。运行时按活动身份分别读取 Argus 的 `argus` 或 Nexus 的 `nexus` 更新说明。

`.github/workflows/release.yml` 已改为 `NEXUS_SIGNING_PRIVATE_KEY`、`NEXUS_SIGNING_PRIVATE_KEY_PASSWORD`、`NEXUS_PQ_SIGNING_KEY` 和 Nexus 产物命名，签名环境仍只传给运行预构建签名器的步骤。发布门禁保持 `NEXUS_DISTRIBUTION_ENABLED=false`。GitHub 当前没有 Actions secrets，也没有 Nexus 代码签名密钥，因此没有推版本标签、签名产物或创建 Release。网站部署继续未启用，当前网站脚本仍含 Argus 域名和 Worker 配置，Cloudflare Nexus 项目条件未具备。

发布/更新相关 Node 定向测试 42 项通过。Rust 更新信任隔离、Nexus 更新说明键和带空格产物路径定向测试通过。完整 `pnpm test` 在 4 个 Windows 卸载器冒烟用例处未通过，子进程均返回 101，失败来自 `uninstall-smoke` 测试流程，与本次发布适配文件无关。GitHub 仓库仍为 PUBLIC，Secret Scanning 已启用且开放告警为 0，non-provider patterns 仍关闭。G6 工作树必须保留原样。

## 2026-12-17 Task 1.22 公开仓库进展

用户确认“开手机信”指现在公开 GitHub 仓库。提交 `9496f8ab` 已推送到 `origin/main`，仓库 `worlt/argus-nexus` 已设为 PUBLIC。公开前扫描全部 Git 历史补丁及当前跟踪文件中的常见私钥头、GitHub/AWS/Stripe/Google 凭据模式，未命中。公开后启用 GitHub Secret Scanning，当前告警数为 0。GitHub 的 non-provider pattern scanning 仍显示 disabled，因此本次审查不等于所有可能凭据格式的穷尽证明。

当前 `main` 与 `origin/main` 同步，工作区干净。Nexus 更新信任隔离改动为 `9496f8ab`；更新信任配置仍没有生产公钥并要求 ML-DSA 签名，故更新渠道保持失败关闭。G6 工作树 `target/worktrees/g6-nexus-20261212-bcc19ba4` 未修改。

公开仓库不代表发布渠道已就绪。`NEXUS_DISTRIBUTION_ENABLED=false`，Actions secrets 为空；网站的 `NEXUS_WEBSITE_ENABLED` 未开启，Cloudflare token/account 未配置。发布脚本、产物命名、签名 secret 映射和网站内容仍有上游 Argus 身份/域名引用，未完成 Nexus 专属发布适配。不要推版本标签、创建 Release、签名产物或部署网站，直到独立渠道实现并验证。代码签名与 Cloudflare 项目条件仍缺失。

## 2026-12-17 Task 1.22 续办记录

已新增 `resources/nexus-update.json`，为 Nexus 更新签名配置建立独立资源入口；`src-gpui/src/update_signature.rs` 的 Nexus 身份只读取该文件，并核对 schema 与 Nexus 产品标识。当前 minisign 公钥为空、ML-DSA 公钥列表为空且 `pqRequired=true`，因此所有 Nexus 更新验签均失败关闭，不会信任 `resources/app.json` 中的 Argus 上游密钥。没有生成或复用生产私钥。

定向验证：`cargo test -p argus nexus_identity_does_not_trust_upstream_update_keys` 通过（1 项）；Node 发布/更新验签测试 19 项通过；变更 Rust 文件由 `rustfmt --edition 2024` 格式化；资源 Biome 检查通过；`git diff --check` 通过。`cargo fmt --all --check` 因仓库多处既有无关差异失败，未全库改格式。

未完成发布身份适配。当前 `scripts/lib/update-acceptance.mjs`、发布工作流及发布说明仍硬编码 Argus 产物名，`.github/workflows/release.yml` 仍映射 Argus 命名的签名 secrets，网站工作流/内容仍绑定 Argus 域名和 Cloudflare Worker。Actions 变量 `NEXUS_DISTRIBUTION_ENABLED=false`，未设置可用 secrets。不得启用这些工作流或复用上游凭据。公开仓库前还需完成发布身份/产物适配，并进行完整历史与敏感内容审查。

本轮未公开仓库。工作区仅有上述代码与资源改动，G6 工作树保持原样。当前历史共 1,837 个提交；对 `v0.8.0..HEAD` 补丁中常见私钥头、GitHub token、AWS key 和 Stripe live key 模式的扫描未命中。该正则扫描不等于完整凭据审计，尚未完成整库历史扫描。

## 2026-12-17 Task 1.22 接续

用户已明确授权代理自主推进，包括公开仓库、签名、GitHub Release 和网站部署，不再要求每项发布动作单独确认。此授权已记录，后续只在真实技术/账户条件缺失或会误发上游时暂停相应步骤。

Task 1.21 按用户确认的范围结束：可由托管 Windows 运行器真实覆盖的场景已有报告，剩余拆分令牌交互桌面、不同版本降级、PawnIO 硬件等环境专属项目不作为继续阻塞下一任务的必要条件。保留原始 coverage `fullTaskAccepted=false` 和所有未覆盖项，不宣称完整矩阵通过。详细证据见 `nexus/ACCEPTANCE-1.21.md`。

Task 1.22 发布链尚未就绪。核对时 `origin` 是 `worlt/argus-nexus`，仓库为私有且没有 Nexus Release；`NEXUS_DISTRIBUTION_ENABLED=false`。没有 GitHub Actions secrets，且该仓库唯一可见变量为上述关闭开关。Nexus 更新器运行时无信任根，`resources/nexus-public-links.json` 所有链接为空；`resources/app.json` 和发布/网站工作流仍有 Argus 上游密钥、公示文案、发布者、官网及 Cloudflare 项目配置。不得开启当前发布工作流或将上游凭据用于 Nexus。优先完成独立签名信任根与发布产物适配、定向测试、公开历史泄漏审查；然后用已获授权的范围公开仓库并配置/验证可用的签名与部署渠道。AuthentiCode/SignPath 和 Cloudflare 还需可用的 Nexus 项目/账户条件，检查时未发现。

当前本地 `main` 与 `origin/main` 同步，最新提交 `5e154f87` 记录 Task 1.21 范围收尾及发布授权；工作区干净。独立 G6 工作树 `target/worktrees/g6-nexus-20261212-bcc19ba4` 保持原样，不覆盖其未提交实验改动。Actions 必须显式使用 `-R worlt/argus-nexus`，否则多远端环境会默认选中上游 Argus。最近 Nexus Task 1.21 补测为 `49987134175`，成功。

## 2026-12-17 Task 1.21 当前状态

最新补测运行是 GitHub Actions `49987134175`，源码提交 `edf8b8c77561bf3ba48db4a07f128c496be79ac1`，特权验收和 coverage 汇总均通过，复用已验证安装包 `49771818266`。服务更新失败恢复、系统 IFEO 恢复失败，以及新增的跨账户共享服务引用场景均有真实报告。多账户用例确认其他账户的有效授权导致卸载准备返回共享引用状态，授权记录与 RUNNING 服务保留；删除第二账户夹具后，最终引用解除，服务按后续卸载步骤清理。临时账户名长度问题已修正，失败运行 `49986724955` 仅为夹具错误，不算产品失败。报告制品为 `task-1-21-privileged-49987134175` 与 `task-1-21-coverage-49987134175`。

运行 `49987134175` 的 coverage 仍为 `fullTaskAccepted=false`。多账户覆盖仅限共享授权/卸载准备的这条路径，跨账户任务授权撤销、多副本撤销仍未完成。真实降级、卸载 UI 显式清理选择、安装失败恢复、交互式 UAC 拆分令牌桌面和 PawnIO 硬件仍未验收。Task 1.21 部分通过但整体未完成。未发布 Release、未签名、未部署网站。

新增系统级故障注入在临时 Windows 运行器上通过。脚本临时收紧 IFEO 注册表 ACL，使恢复命令实际遇到拒绝访问；报告确认 IFEO 原值保留、结构化失败报告生成，以及 `taskmgr-recovery.json`、`argus-taskmgr-recover.exe` 和 `argus-taskmgr-launcher.exe` 均保留。恢复 ACL 后再次调用产品恢复命令，清理成功。服务安装、运行、更新、授权修复、删除，任务管理器 UI 就绪握手，以及 IFEO 他方值冲突保护也通过。

本次运行的 `coverage.json` 仍为 `fullTaskAccepted=false`。真实不同版本降级、安装/维护失败恢复、多账户/多副本撤销、交互式 UAC 拆分令牌桌面、卸载 UI 显式清理选择和 PawnIO 双服务硬件仍未验收。先前数据清理命令的受限令牌集成证据见运行 `49971026814`，其账户仍属于 Administrators 组，不等同于标准账户交互桌面或卸载 UI 验收。此前验收脚本故障及失败运行均保留原记录，不计作产品通过。

此前未把系统级 IFEO 恢复失败纳入可执行的托管运行器测试，本轮增加故障注入后取得真实证据。除此之外没有启动重复矩阵。Task 1.21 部分通过但未完成。未发布 Release、未签名、未部署网站。除非出现新的可丢弃环境或可增加真实覆盖的新条件，不再为相同场景重复启动 Actions。

接续时先读本段、`nexus/STATUS.md` 首节、`nexus/ACCEPTANCE-1.21.md` 和 `tasks/todo.md`，再检查 `git status -sb` 与 `git log -3 --oneline`。

## 2026-12-16 当前接续点

用户不懂开发，希望代理直接合并处理、少打扰、少跑重复测试，并给一条完整接续提示词。当前 `main` 与 `origin/main` 同步，清理验收代码最新提交为 `4ef13fa7`。本次交接文档提交后再次核对最终 HEAD。

最新 Actions `49785176322` 改用计划任务运行临时普通账户脚本，但没有生成报告，任务结果为 `267011`。临时账户和配置文件删除通过。此前 `49781813394` 的普通账户 Known Folder 查询收到 `0x80070005`。这些运行都没有有效执行产品清理命令，失败事实保留，不能记为通过。最新制品名为 `task-1-21-privileged-49785176322`。

代码提交 `2145863a` 让数据清理打开上级目录时仅请求 traversal 权限，待清理目录仍需列目录权限。对应定向单测 1 项通过，但真实账户集成没有通过。普通凭据与任务计划两种启动尝试都未有效执行清理命令。管理员运行器账户已有数据被安全保留。不要在相同托管运行器反复换包装方式重跑，也不要把单测或夹具清理说成产品集成通过。继续验收需要可交互登录并能加载标准账户用户资料的可丢弃 Windows 会话。

工作流新增 `acceptance-scope=privileged`、`reuse-package-run` 两项省时输入，但 live-tests 输入实际名为 `include-live-tests`。错误输入 `run-live-tests` 曾触发 GitHub 422，没有产生运行。随后 `49769560683` 默认启动 live-tests，已取消该冗余作业。正确派发示例为 `gh workflow run task-1-21.yml -R worlt/argus-nexus --ref main -f include-live-tests=false -f acceptance-scope=privileged`。只有复用与当前源码完全对应且包构建成功的运行制品时，才使用 `reuse-package-run`。

不要继续 Direct3D 专项。不要发布 Release、签名或部署网站。剩余限制包括真实不同版本降级包、交互式 UAC 拆分令牌桌面、PawnIO 硬件、系统级失败注入、多账户/多副本，以及需交互登录的普通账户数据清理集成。Task 1.21 仍未完成，coverage 为 `fullTaskAccepted=false`。不要重复当前失败 Actions 路径。交接时应一次性给出仓库路径、最新提交、报告、已通过项和环境限制，并说明本轮额外尝试没有取得新增验收通过。

## 2026-12-16 Task 1.21 接续更新

用户希望把可合并的验收集中完成，减少重复 Actions 与中间打扰。最近完整运行 `49749310035` 已对当前代码完成 8 个作业，全部通过；不要为相同代码和相同场景重复启动来制造进度。汇总检查确认工作区干净，默认旧 Nexus 包运行 `49061972972` 的产品版本仍是 `0.8.0`，不能充当降级测试的旧版本。当前托管运行器缺少交互式 UAC 拆分令牌桌面和 PawnIO 硬件。剩余真实边界包括安装/维护失败后的系统级恢复、多账户/多副本引用、显式卸载清理 UI 与系统层 IFEO 恢复失败。若继续，先把托管临时 Windows 运行器能真实覆盖的新增场景合成一个验收改动和一次 Actions；不得把重复的既有结果当新证据。若没有能安全实现且能增加真实覆盖的场景，明确说明 Task 1.21 仍部分验收，并列出需要另一种环境的项目，不要求用户自行配置。

本轮已把真实 Nexus 数据清理命令的验收加入现有 `privileged` 作业，覆盖删除当前用户数据、保留自定义历史、移除目录联接且不改外部目标。对应 8 项清理单测通过，YAML 和 PowerShell 语法检查通过。新真实 Windows 集成场景正在等待本次提交后的 Actions 运行结果。它不声称已自动点击卸载 UI 复选框。

最新完整验收为 Actions `49749310035`，提交 `34baa9ebc6d28296a1ed62f53ad881aee74a03f2`，8 个作业全部通过。原 9 项目录冲突及新增目录联接目标都通过，联接目标返回拒绝码 `5`、内容未变且清理成功。IFEO 启用前遇到他方值时拒绝接管，启用后被他方改写时恢复操作保留后来值；随后 Nexus 自己的设置正常恢复。任务管理器 UI readiness handshake、服务安装/更新/授权修复/删除均通过。

前一轮 `49744191466` 的目录联接、启用前 IFEO 冲突和 UI 握手通过，但测试误把恢复命令非零退出当作必需条件，导致特权作业失败，后来值检查未执行。已保留该失败运行和报告，修正后完整重跑通过。coverage 仍为 `fullTaskAccepted=false`。未覆盖项包括合适的降级包、显式数据清理交互、安装失败恢复、多账户/多副本撤销、系统层 IFEO 恢复失败注入、UAC 拆分令牌桌面和 PawnIO 双服务硬件条件。未发布 Release、未签名、未部署网站，Direct3D 专项保持收口。

Argus 用户数据目录保护漏洞已修复。提交 `b05e9b8a` 已推送到 `origin/main`，修复后的 Actions `49735961532` 8 个作业全部成功。9 个冲突目标均返回拒绝码 `5`，内容未变、无 Nexus 卸载项、清理成功。任务管理器 UI 握手、IFEO 恢复和服务删除通过；live-tests 有 34 项通过，临时普通账户撤销测试通过。管理员运行器里的标准账户和拆分令牌组各跳过 1 项。失败运行 `49731159598` 保留为漏洞发现记录。coverage 仍是 `fullTaskAccepted=false`，降级包、显式数据清理、链接/失败恢复、多账户、多副本、IFEO 冲突和 PawnIO 双服务硬件条件仍未验收。未发布 Release、未签名、未部署网站，Direct3D 专项不再追查。

前一轮完整验收为 Actions `49735961532`，提交 `b05e9b8a`，8 个作业全部通过。9 项安装目录冲突均通过。详细结果见 `nexus/STATUS.md` 与 `nexus/ACCEPTANCE-1.21.md`。

live-tests 有 10 组、34 项通过。临时标准账户运行任务撤销测试也通过。管理员进程下的标准账户原组和拆分令牌测试仍各跳过 1 项，原因分别是当前进程为管理员和运行器不提供 UAC 拆分令牌桌面。coverage 报告仍为 `fullTaskAccepted=false`。尚缺已有 Argus 数据导入、有效降级包、显式清理界面、其他目录/链接冲突、失败恢复、多账户/多副本、他方 IFEO 冲突与恢复失败、双服务 PawnIO 硬件场景。

曾有一次验收脚本失误：`49720166726` 把 NSIS `/D` 参数错误地加了引号，导致首次安装和目录冲突两个场景失败。已在 `84de66c6` 修正参数并重跑通过，保留该次失败事实。没有发布 Release、签名或部署网站，Direct3D 专项不再追查。工作区最新状态应检查 `git status -sb` 和 `git log -3 --oneline`。下一步从尚未覆盖的矩阵挑选能在 Actions 临时运行器真实验证的项目，继续保持所有跳过和缺失证据为未验收。

## 2026-12-16 Task 1.21 前次接续记录

当时最新验收为 GitHub Actions 运行 `49713144262`，提交 `df20de5c`，全部 7 个作业通过。新增的首次安装场景确认安装程序和卸载项正常，安装没有改动服务、管理员任务、任务管理器 IFEO 或 Nexus 用户数据目录，且测试后卸载清理成功。构建、升级与普通卸载、双产品并存、特权服务、任务管理器 UI 就绪握手、IFEO 恢复和 live-tests 均通过。live-tests 10 组的 34 项通过；额外临时普通账户撤销测试也通过，账户创建、测试退出码 0 和账户删除均有报告记录。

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

## 2026-12-18 Nexus 应用内品牌清理

关于页已移除上游 QQ 群和 Telegram 联系卡片及其 UI 命令，9 种语言中的对应文案已同步清理。上游代码仓库入口、原作者版权/许可声明、Argus 配置与历史导入说明均保留。诊断日志文案不再展示旧日志文件名。更新设置及现有自动更新开关未改动，Nexus 更新信任与分发配置仍按当前未配置状态处理。
开发热更新副本使用 `ArgusNexus.exe`，Cargo 构建目标仍保留 `argus.exe` 以兼容上游构建链。安装版主程序迁移及旧名兼容已在本文件上方记录，并由 Package run `50231044238` 验证通过。

验证通过：`cargo check --locked --offline -p argus --bin argus`、`pnpm i18n`、本地构建脚本与开发启动脚本 Node 语法检查、开发运行目录测试 2 项。全仓 `cargo fmt --check` 会触及既有未提交 Rust 文件的格式差异，因此未自动格式化。

本机发布配置 `corepack pnpm exec node scripts/build.mjs` 构建成功，生成 `target/release/ArgusNexus.exe`。该文件与 `target/release/argus.exe` 内容相同（SHA-256 `76804668740DECF5FAB1357224933982FE563404F5249AE9262D9F16E45E4031`），PE 资源的 ProductName 与 FileDescription 均为 Argus Nexus，ProductVersion 为 `0.8.0+1856.g4f0b542`。未启动程序或安装器。

## 2026-12-18 全量检查补充修复

已继续处理能在代码层解决的失败。启动项删除拒绝测试不再依赖机器一定存在 HKLM Run 键，也不再把管理员令牌下的缺失项误判为失败。计划任务分类已让当前用户登录触发器优先归入 `userTask`，真实任务往返测试通过。Program Files 缺失组件测试已改为按实际 ACL 分支验证安全边界。

验证结果为 `pnpm test` 291/291 通过，workspace Clippy 全通过，低资源串行 workspace Rust 测试通过。并行 workspace 测试曾因页面文件不足导致 `windows` 元数据映射失败。全仓格式检查仍报告 HEAD 中已有的多文件格式差异，没有自动格式化，以保留其他未提交改动。未提交、未推送、未运行安装器。

## 2026-12-19 特权服务复发记录与当前状态复核

复核此前 15:55 左右设置页显示的“特权服务已停止”后，确认 Windows 系统日志于 2026-12-19 15:55:19 记录 `ArgusNexusPrivileged` 异常退出（SCM 7031），并计划 60 秒后重启。服务于 15:56:19 自动重新启动；本次复核时 `Get-Service` 显示 Running。安装路径仍为 `C:\Program Files\Argus Nexus Privileged\argus-service.exe`，文件版本 `0.8.0+1859.ge2c2ac9`，SHA-256 与当前 Release 一致，为 `F3B8C52D34D45E444FE699FF1838996E9A3439C1930031D3F0D78768DE96A9F6`。SCM 当前确认 5/30/60 秒三次恢复动作、24 小时重置周期及非崩溃失败恢复均已启用。

因此，恢复机制已在本机生效，但服务进程仍曾偶发退出，根因尚未查明。7031 事件没有提供崩溃堆栈，本轮没有发现足以归因于旧版 Argus 或 PawnIO 的证据。旧 `ArgusPrivileged` 当前为 Stopped。不要通过卸载旧版或删除 PawnIO 来处理这次现象，也不要宣称根因已修复。后续应在再次发生时立即采集同一时刻的 Nexus 服务诊断日志和 Windows 应用程序/WER 事件，以定位退出路径；无需用户进行复杂操作。

保留工作区已有改动，未运行安装包，未提交或推送。

## 2026-12-19 崩溃证据补查

已检查 15:50–16:05 的 Windows Application 日志与 WER 归档，没有找到 `argus-service.exe` 对应的 Application Error、WER 报告或崩溃转储。现存 WER 归档均为 2026-12-18 隔离 UI 测试中的 `argus.exe` 记录，不能作为特权服务崩溃证据。Nexus 主程序日志只记录了 SCM 返回的 1067，没有服务端退出堆栈。当前命令会话不是管理员令牌，无法直接附加到 LocalSystem 服务或配置系统级 WER 转储；不能据此推断卸载旧 Argus 可解决问题。服务此刻仍为 Running，旧 `ArgusPrivileged` 为 Stopped。

## 2026-12-19 特权服务崩溃恢复加固已部署

在管理员会话中对当前异常退出路径继续处理。原先 SCM 仅有三次 5/30/60 秒重启，且失败计数 24 小时才清零；已有事件显示该计数已到第三次，下一次失败可能不再自动恢复。现已把源码恢复策略扩展为 5/30/60/120/300 秒五次重启，随后停止重试，计数在连续运行一小时后清零；增加恢复预算测试。服务 crate 全量测试 300 通过、25 忽略，Clippy 与格式检查通过。

已构建包含该策略的 x64 Release，并通过 Argus Nexus 自带管理员维护模式更新受保护服务。已安装 `argus-service.exe` 版本 `0.8.0+1859.ge2c2ac9`，SHA-256 与 `target/release/argus.exe` 相同，为 `FEBB3AAA17BFF0B38DD436DF8B624419822826571D7BB82D43639DE71A6C8A71`。本机 SCM 复核为 3600 秒计数重置、5/30/60/120/300 秒重启，非崩溃退出恢复开启；服务当前 Running，PID 25656。

另已启用仅针对 `argus-service.exe` 的 Windows Error Reporting 本地小型转储，最多保留 2 个，位置 `%LOCALAPPDATA%\Argus Nexus\service-crash-dumps`。目录 ACL 仅允许 SYSTEM、Administrators 与当前账户访问。转储可能包含服务内存中的敏感数据，定位完成后应删除转储并移除对应 HKLM LocalDumps 配置。未人为终止服务做故障注入，避免主动中断当前传感器服务。历史退出根因仍未由现有事件还原；若再次崩溃，下一次应检查该目录中的转储。没有运行安装包、没有卸载旧 Argus/PawnIO、未提交或推送。

## 2026-12-20 发布前检查状态

本地发布前检查已完成。修复了 macOS 目标 Clippy 暴露的后台策略字段死代码和两个符号链接判断的跨平台 Clippy 问题。Windows 本机的完整 Rust、Node、文档、翻译、第三方声明和版本发布预检均通过。当前仅剩远端 macOS 目标交叉检查无法在本机复现，因为本机没有该 Rust target。推送前不再进行其他功能改动。

## 2026-12-26 0.8.7 本地测试包与安装入口清理（已完成，待用户试用）

- 用户要求只保留 `ArgusNexus.exe`，不再保留 Nexus 安装目录中的旧 `argus.exe` 入口。安装器模板、打包元数据、升级冒烟检查、CI 安装检查、README 和相关测试已完成修改。
- 初次重打包发现 `scripts/bundle.mjs` 仍把内部 Rust 构建文件 `argus.exe` 作为兼容文件复制到安装目录。该包没有交付，已改为读取活动安装身份的 `legacyBinaryName`，Nexus 当前为空，并补充打包回归测试。
- 最终本地版本为 `v0.8.7`，标签指向 `98193306`。x64 安装包为 `target/release/bundle/nsis/Argus Nexus_0.8.7_x64-setup.exe`，SHA-256 为 `29cfebef81e188cb2b2f0fcc2140cf74a183d129d02a4a22b344ff68a71d556b`。主程序为 `target/release/ArgusNexus.exe`，SHA-256 为 `f35ef4ee61529239ca7be315f393a3b9d72ff56df411892f7026b500c7c5ee23`。
- 已通过与本次打包改动直接相关的 Node 测试 19/19、文档检查和 `git diff --check`。没有运行安装器，因项目规则禁止在开发机启动安装包；用户应在本机自行安装测试包。
- 构建保留 NSIS `SkipIfPassive` 未引用警告，但构建退出码为 0。没有推送标签，没有创建 GitHub Release，也没有签名。

## 2026-12-26 磁盘空间扫描反馈（未完成根因定位）

空间分析页加入扫描色块预览，按实时文件数逐步展开，准确树图仍在扫描结束后显示。快速扫描遇到错误 13 时会显示可执行的恢复建议。编译、定向 Clippy、隔离 `disk-space` 步骤和 300 项 Node 测试通过。

错误 13 的具体来源没有在真实 NTFS 扫描中证实。为下次实测已在 `layout.rs` 加入仅测试构建输出，布局数据拒绝时打印源代码行号，Windows API 返回 13 时打印调用阶段；正式构建不输出这些诊断。`lab_fast_volume` 已登记到实机测试组，并新增手动触发的 `.github/workflows/space-fast-volume.yml`。工作流会在一次性 Windows runner 上创建 256 MiB VHDX，格式化成 NTFS，确认测试盘符属于该 VHDX，只将该盘符传给测试，并在结束时卸载、删除 VHDX。

本地检查通过：对应 Node 测试 7/7、全量 Node 测试 300/300、`cargo check --locked --offline -p argus-core`、定向布局解析测试和目标文件 rustfmt 检查。测试构建输出验证能显示布局校验行号。真实 `lab_fast_volume` 仍未运行，因为本地没有管理员隔离 VM，而新工作流还只在本地，用户要求本轮不推送。没有扫描 C: 或个人磁盘。需要用户之后明确允许推送这份本地准备，才可从 GitHub 手动触发并取得真实扫描证据。

## 2026-12-27 空间分析优化已完成

- 本地提交 `fc60990c1378d5ed79d63f139a9ab6b06a6284b0`，工作区干净，`main` 仅领先 `origin/main` 8 个提交。未推送。
- 更新目录优先扫描预览、树图块内展开模式、托盘隐藏时保留空间分析任务/结果、扫描结束释放索引容器多余容量。内存上限仍会使扫描提前停止，UI 文案和 9 种语言已解释后续文件不会进入结果。
- Debug 与 Release 的 `disk-space` 隔离 UI 测试均通过。应用空间测试 4/4、核心空间测试 12 passed / 3 ignored、定向 Clippy、Rust 格式检查、i18n 9×3,176、性能指南 lint 和 `git diff --check` 通过。只使用隔离模拟快照。
- 测试安装包 `target/release/bundle/nsis/Argus Nexus_0.8.7+1957.gfc60990_x64-setup.exe`，11,587,868 字节，SHA-256 `BE4F514C05DD44D33717847655D2ACFF4A298BA0F642F5E54D8B9E4DD993AAEB`，签名状态 `NotSigned`。未安装、未运行安装器。构建保留一条 NSIS `SkipIfPassive` 未引用警告。
- 内存取舍：扫描报告仍需驻留内存以支持互动式树图、目录/文件排行和路径操作。本轮仅整理容器闲置容量，没有测量真实用户扫描后的工作集，不能声称 350 MB 已降到 100 MB。若要进一步降低，需考虑磁盘缓存索引，改变目前结果只留在内存的隐私和清理边界。
- 未扫描 C 盘或个人磁盘。没有管理员隔离卷，本轮未运行 `lab_fast_volume`。没有远程动作。
- 下一步可由用户安装此测试版核对托盘返回、块内展开和内存变化。接续时先检查 Git 状态和本文件，再按反馈继续。

## 2026-12-27 选择文件夹后空间分析空白修复补充记录

## 2026-12-27 完整磁盘扫描开关（本地测试版已生成）

- 完整扫描开关默认关闭。普通扫描和快速扫描均把选项传到扫描线程。关闭时保留原有内存预算保护，开启时允许超过预算继续。内存耗尽时 Windows 仍可能结束程序，页面会显示风险提醒。
- 发现隔离 UI 步骤此前只是报告通过，实际没有点击按钮，因为缺少点击锚点。已按现有控件方式补齐。Debug 和 Release 隔离窗口均确认开关能切换，启用时显示提醒，关闭时提醒消失。所有 UI 验证只用模拟数据。
- 验证通过：空间扫描单测 3/3、严格 Clippy、目标 Rust 文件格式、i18n 9 种语言各 3,178 项、Node 300/300、Debug/Release 隔离 UI 和 `git diff --check`。
- 安装包位于 `target/release/bundle/nsis/Argus Nexus_0.8.7+1958.gaffa908_x64-setup.exe`，11,587,725 字节，SHA-256 `A50D4CD6EF54F2148FCA431C9BE3C781597B09898DFD997D2032AFAFBD577D79`。主程序 `target/release/ArgusNexus.exe` 为 40,646,656 字节，SHA-256 `CE2AC00F860E32DFBC14D31EC6920D96A562B351F0E804F8920F907D81D4F0E9`。Release 构建成功但显示已有 NSIS `SkipIfPassive` 未引用警告。没有运行安装器。
- 当前未提交、未推送。没有扫描 C: 或个人磁盘。错误 13 的 NTFS 隔离实测记录仍保留在前文，未由本轮重新运行。下一步是让用户安装测试包并反馈完整扫描行为；真实大卷压力和内存耗尽情况未在本轮模拟。
