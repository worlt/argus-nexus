# 2026-12-29 NTFS 原始记录扫描交接

当前开发仓库为内层 Argus Nexus。先完整读 [nexus/HANDOFF.md](nexus/HANDOFF.md)、[nexus/STATUS.md](nexus/STATUS.md)、[tasks/todo.md](tasks/todo.md)、[AGENTS.md](AGENTS.md)，检查 Git 实际状态与最近提交。详细文件、关键函数、限制、验收表和下一步见 [NTFS-MFT.md](nexus/NTFS-MFT.md)。以该任务对应的最新记录为准。

- 目标为完整 F6 从原始 NTFS 主文件表按编号并行读取和顺序交付，同一隔离卷统计一致后验证 10 秒以内。对照基线 `d87652b7`，离线实现 `032ac34e`，监控与工作流 `6f89288a`。应用仍使用原布局路径。未测整卷，未满足性能目标。
- 本轮从 `00c98a1d` 开始，实现提交 `826c5f42`。查看 `git show --stat 826c5f42` 获取精确文件清单。核心 `space/mft/volume.rs::guarded` 与独立工具的 `src/sample.rs::sample` 只对隔离卷首记录开放试验，完整 `supervised` 仍限测试。关键实现为 `tools/mft-probe/src/system_events/lab.rs` 的 Binding 和 Journal、`events/lab.rs::Feed::bound`、`lab.rs::Lease` 及 `supervise.rs::Session`。仅等订阅通知曾经超时，需保留按记录号补查、终态确认及最后排空。
- [运行 52484656624](https://github.com/worlt/argus-nexus/actions/runs/52484656624) 在一次性 Windows VM 和 256 MiB 专用 NTFS VHDX 上核实真实 NTFS 98 事件的卷设备名、首记录两次读取一致、暂停与急停。七次均确认退出。命令、失败经过、计时和局限详见[状态记录](nexus/STATUS.md)。本次获准的临时分支已删除，远端 main 未改。先核对更早的重复请求 `52483697995`，末次检查仍显示 queued 且无作业，GitHub 未接受取消。
- 后续先验证读中解绑、日志缺口，再检查真实驱动故障与挂起的内核请求，确认可回收后才考虑扩大样本并接入 F6。用户已授权隔离方案。不得用本机或个人卷、旧探测器、共享异步句柄、固定跨段步长、等字节达标后才处理错误的方案。不得停监控或改真实授权。未获新授权不推送、不安装。
