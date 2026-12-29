# 2026-12-29 NTFS 原始记录扫描交接

当前开发仓库为内层 Argus Nexus。先完整读 [nexus/HANDOFF.md](nexus/HANDOFF.md)、[nexus/STATUS.md](nexus/STATUS.md)、[tasks/todo.md](tasks/todo.md)、[AGENTS.md](AGENTS.md)，检查 Git 实际状态与最近提交。详细文件、关键函数、限制、验收表和下一步见 [NTFS-MFT.md](nexus/NTFS-MFT.md)。以该任务对应的最新记录为准。

- 目标为完整 F6 从原始 NTFS 主文件表按编号并行读取和顺序交付，同一隔离卷统计一致后验证 10 秒以内。对照基线 `d87652b7`，离线实现 `032ac34e`，监控与工作流 `6f89288a`。应用仍使用原布局路径。未测整卷，未满足性能目标。
- 核心 `space/mft/volume.rs::supervised` 缺少真实可信会话，`table.rs::resolve` 从已确认段取得扩展记录，`scan.rs::scan` 和 `index.rs::Audit` 负责有界交付与完整性。独立工具 `tools/mft-probe/src/records.rs` 只用内存设备，监控父进程在 `supervise.rs`。定向命令、实际结果和试验包见状态记录。
- 先补一次性 Windows VM 中独立监管进程与专用 VHDX 的可信绑定，再验有界样本与真实故障回收，通过后才接入完整 F6 并与基线、SpaceKnife 同卷比较。用户已授权隔离方案。不得用本机或个人卷、旧探测器、共享异步句柄、固定跨段步长、等字节达标后才处理错误的方案。不得停监控、改真实授权、推送或安装。
