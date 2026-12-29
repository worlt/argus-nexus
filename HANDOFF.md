# 2026-12-29 NTFS 原始记录扫描交接

当前开发仓库为内层 Argus Nexus。先完整读 [nexus/HANDOFF.md](nexus/HANDOFF.md)、[nexus/STATUS.md](nexus/STATUS.md)、[tasks/todo.md](tasks/todo.md)、[AGENTS.md](AGENTS.md)，检查 Git 实际状态与最近提交。详细文件、关键函数、限制、验收表和下一步见 [NTFS-MFT.md](nexus/NTFS-MFT.md)。以该任务对应的最新记录为准。

- 目标为完整 F6 从原始 NTFS 主文件表按编号并行读取和顺序交付，同一隔离卷统计一致后验证 10 秒以内。对照基线 `d87652b7`，离线实现 `032ac34e`，监控与工作流 `6f89288a`。应用仍使用原布局路径。未测整卷，未满足性能目标。
- 本轮从 `410487f4` 开始。`ee1d3f1f` 修复读前失败通知，`0a0164ef` 修复日志补查提前读空并增加挂起管道试验，`cb367cb2` 扩展手动工作流。`git diff --name-only 410487f4 cb367cb2` 可列出精确源码清单。重点为 `space/mft/volume.rs::guarded`、`tools/mft-probe/src/events/journal.rs::Journal`、`events/lab.rs::Feed::bound`、`system_events/lab.rs::Binding` 与 `SystemLog`、`system_events.rs::pending_read`、`lab.rs::Lease::after_short`、`sample.rs::Short`、`supervise.rs::Session`。
- [运行 52487221539](https://github.com/worlt/argus-nexus/actions/runs/52487221539) 在一次性 Windows VM 和 256 MiB 专用 NTFS VHDX 上验证读中实际移除盘符、读中及收尾定向省略一条测试事件、匿名管道挂起时强制回收。11/11 确认退出。上轮重复请求 `52483697995` 已结束。实验临时分支已删除，远端 main 未改。命令、计时与限制见[状态记录](nexus/STATUS.md)。
- 从 `ec171d3f` 到 `af1f0e5a` 的四个本地提交已补充短读组合、进程退出、盘符复用、卸载重挂和订阅试验。精确清单见 `git diff --name-only ec171d3f af1f0e5a`。工作流与独立工具之外未改动正式扫描。重点见 [nexus/HANDOFF.md](nexus/HANDOFF.md) 首节。
- 运行 `52493593923`、`52494671893` 均在重挂时拒绝新绑定，第二次发现 Identifier 变化。换卷拒绝、读中关闭真实订阅和[第三次投递复查](https://github.com/worlt/argus-nexus/actions/runs/52495776054)已完成，三次共 8 个实际读子进程均确认退出。专用镜像、事件源和三个临时分支已清理，三次单独授权均已用完。
- 下一步先检查退出证据和只读重挂。仍缺可控的单盘真实驱动异常、持续订阅时的事件缺失和挂起的存储请求。匿名管道挂起与存储设备卡死应分开验收。仍只读首记录，未确认退出就停止。禁止扫描开发机或个人卷、使用旧助手和旧监控脚本、共享异步句柄、固定跨段步长或等字节达标后才处理错误。不得停监控或改真实授权。未获新授权不推送、不安装。
