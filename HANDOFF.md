# 2026-12-29 NTFS 原始记录扫描交接

当前开发仓库为内层 Argus Nexus。先完整读 [nexus/HANDOFF.md](nexus/HANDOFF.md)、[nexus/STATUS.md](nexus/STATUS.md)、[tasks/todo.md](tasks/todo.md)、[AGENTS.md](AGENTS.md)，检查 Git 实际状态与最近提交。详细文件、关键函数、限制、验收表和下一步见 [NTFS-MFT.md](nexus/NTFS-MFT.md)。以该任务对应的最新记录为准。

- 目标为完整 F6 从原始 NTFS 主文件表按编号并行读取和顺序交付，同一隔离卷统计一致后验证 10 秒以内。对照基线 `d87652b7`，离线实现 `032ac34e`，监控与工作流 `6f89288a`。应用仍使用原布局路径。未测整卷，未满足性能目标。
- 早期实现从 `410487f4` 开始。`ee1d3f1f` 修复读前失败通知，`0a0164ef` 修复日志补查提前读空并增加挂起管道试验，`cb367cb2` 扩展手动工作流。`git diff --name-only 410487f4 cb367cb2` 可列出精确源码清单。重点为 `space/mft/volume.rs::guarded`、`tools/mft-probe/src/events/journal.rs::Journal`、`events/lab.rs::Feed::bound`、`system_events/lab.rs::Binding` 与 `SystemLog`、`system_events.rs::pending_read`、`lab.rs::Lease::after_short`、`sample.rs::Short`、`supervise.rs::Session`。
- [运行 52487221539](https://github.com/worlt/argus-nexus/actions/runs/52487221539) 在一次性 Windows VM 和 256 MiB 专用 NTFS VHDX 上验证读中实际移除盘符、读中及收尾定向省略一条测试事件、匿名管道挂起时强制回收。11/11 确认退出。上轮重复请求 `52483697995` 已结束。实验临时分支已删除，远端 main 未改。命令、计时与限制见[状态记录](nexus/STATUS.md)。
- 从 `ec171d3f` 到 `af1f0e5a` 的四个本地提交已补充短读组合、进程退出、盘符复用、卸载重挂和订阅试验。精确清单见 `git diff --name-only ec171d3f af1f0e5a`。工作流与独立工具之外未改动正式扫描。重点见 [nexus/HANDOFF.md](nexus/HANDOFF.md) 首节。
- 运行 `52493593923`、`52494671893` 均在重挂时拒绝新绑定，第二次发现 Identifier 变化。换卷拒绝、读中关闭真实订阅和[第三次投递复查](https://github.com/worlt/argus-nexus/actions/runs/52495776054)已完成，三次共 8 个实际读子进程均确认退出。专用镜像、事件源和三个临时分支已清理，三次单独授权均已用完。
- 接续时 HEAD 为 `af1f0e5a`，四份未提交记录已保留并补齐至 `34c33443`。后续文件范围见 `git diff --name-only af1f0e5a 1591a871`。`7df6e423` 修复 `lab/assert-trial.ps1::Assert-LabTrial` 校验与运行标记顺序。`ef525594` 的 `Binding::detached` 和 `Invoke-LabRemount` 增加离线身份与只读挂载检查。[第四次运行](https://github.com/worlt/argus-nexus/actions/runs/52497761826) 1/1 确认退出。两种镜像标识保持相同，旧会话拒绝，但新设备的 NTFS 98 未确认。镜像、来源、临时分支已清理。
- `5b2c3d7d` 补查离线命令与完整退出报告。`1591a871` 的 `Measure-LabNotices`、`Wait-LabMountNotice` 和 `Binding::notice_matches` 增加重挂后的独立查询与严格匹配。工具 Debug 97 项、Release 隔离配置 108 项通过，各 3 项忽略。命令及失败摘要见[状态记录](nexus/STATUS.md)。
- [第五次运行](https://github.com/worlt/argus-nexus/actions/runs/52498909681) 使用 `ebbbfc82`。1/1 确认退出，旧身份拒绝。只读重挂独立查询 8.1 秒，NTFS 98 候选为零，原生订阅同样为零。作业失败，未启动重挂后的读取。五次合计 10/10 确认退出，只有第三次作业整体成功。五个临时分支、各次镜像和来源已清理。远端 main 仍为 `77da1dfe`。本次运行授权已履行。
- 下一步先确认目标 Windows 版本只读重挂的事件支持。保留新设备 NTFS 98 校验，不重用旧事件或原绑定。再按[独立故障试验要求](nexus/NTFS-MFT.md#真实故障试验所需证据)核实能否单盘控制故障并在虚拟机外恢复。真实驱动异常、持续订阅期间实际缺失和存储请求挂起未经验证。匿名管道挂起与存储设备卡死应分开验收。
- 仍只读首记录，未确认退出就停止。禁止扫描开发机或个人卷、使用旧助手和旧监控脚本、共享异步句柄、固定跨段步长或等字节达标后才处理错误。不得停监控、改真实授权或接入正式 F5/F6、应用、特权服务。操作新临时分支前按原任务第 6 条列明精确提交和范围再获授权，不推送 main 或标签，不安装、不发布。
