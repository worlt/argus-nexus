# 原版构建与隔离验证基线

记录日期：2026-12-10。Task 1.0 已完成：原版主程序、辅助程序和窗口探针构建通过，两轮隔离启动、测试清理及现有安装保护核对通过。

## 来源与范围

- 实际构建源码提交：`60b9abbcd172d208b4f0a0e249d01484d992194e`，基线为 Argus `v0.8.0`。
- 当前提交保留基线之后的四项 Nexus 准备提交；应用代码、锁文件、运行时清单与语言资源保持原版内容。
- 构建使用原有产品身份。Task 1.1 与 Task 1.2 完成前，不修改运行时身份、数据格式或更新渠道。
- 原始日志、环境路径、配置保护快照和测试输出保存在本地忽略目录 `archives.local/2026-12-10/task-1.0/`，不作为公开内容提交。

## 已核实的环境

| 项目 | 实际结果 |
| --- | --- |
| Rust 目标 | `1.100.1-x86_64-pc-windows-msvc`，满足 Cargo 的最低 `1.100.0` 要求 |
| rustc | `1.100.1 (20ddd0171 2026-11-25)` |
| Cargo | `1.100.1 (3acc79c0c 2026-11-05)` |
| rustup | `1.29.3 (edbc831ce 2026-11-02)`，minimal profile |
| MSVC | 已有工具目录 `14.44.35207`，cl `19.44.35229.0`、link `14.44.35229.0` |
| Windows SDK | `10.0.26100.0`，x64 头文件、库、rc 与 fxc 均存在；link 与 rc 实际运行成功 |
| 项目 Node / pnpm | `26.13.1` / `12.26.0`，由 `corepack pnpm` 使用项目环境 |
| 系统版本 | Windows 内部版本 `26200.9457`；本记录只覆盖该环境 |

安装 Rust 前已检查 PATH、持久环境变量、常见安装位置、工具根目录与项目工具目录。已有 MSVC/SDK 被复用，Rust 安装到独立工具根目录；安装器与官方 SHA-256 对照通过。

构建环境由本机环境说明中的 `Use-ArgusBuildEnvironment.ps1` 加载，显式选择 x64 编译器、链接器、SDK 和固定 Rust 版本。加载只影响当前进程；重复加载结果一致，Machine/User 的既有 PATH、Java 与 Rust 相关变量保持原样，自定义 rustup home 未配置默认工具链。

## 构建命令与结果

从内层仓库运行，先按本机环境说明加载构建环境：

```powershell
corepack pnpm exec node scripts/build.mjs
cargo build --locked --release -p argus-window-probe --features capture
```

| 检查 | 结果 |
| --- | --- |
| 原版发行构建及嵌入的辅助程序 | 通过，退出码 `0`；总用时 `794.921` 秒 |
| 带窗口捕获的探针 | 通过，退出码 `0`；用时 `77.024` 秒 |
| 主程序构建版本 | `0.8.0+1661.g60b9abb`，包含实际构建提交的元数据 |

发行构建生成主程序、任务管理器启动器和恢复程序。`argus-service` 是构建包名，其特权服务代码由主程序承载。

| 产物 | 字节数 | SHA-256 |
| --- | --- | --- |
| `argus.exe` | 39263232 | `74EA136DA59FCDAC279948AAB60A879BDFBF507C8A732E5DC521289E1FE7240F` |
| `argus-taskmgr-launcher.exe` | 698880 | `7F0D1F2D4B10E777CE1EC965FE0D2F68F656F1F4926F8A4573E553C2C0FCEA24` |
| `argus-taskmgr-recover.exe` | 808448 | `6CCC359B0768220878ABD524991E41E5DB6943655E37B889008C406C8C518075` |
| `argus-window-probe.exe` | 847872 | `F497D6A185C231C8477DEF73C85A3207603DCFA489F54CF38A9468CAA5A3595E` |

命令日志和退出结果分别记录在本地归档的 `baseline-build.log` / `.json` 与 `baseline-probe.log` / `.json`。

## 隔离启动检查

测试前将进程级 `ARGUS_TEST_DATA_ROOT` 设为内层仓库的 `target/nexus-baseline-profiles` 绝对路径，按脚本传入 `--hidden --test --identifier dev.argus.taskmanager.test.<标签>`。测试关闭自动更新与历史写入，以不激活窗口的方式显示，仅捕获测试窗口。

```powershell
corepack pnpm exec node scripts/ui-smoke.mjs nexus-baseline-fixture-20261210
corepack pnpm exec node scripts/ui-smoke.mjs nexus-baseline-live-20261210 --live
```

| 场景 | 覆盖范围 | 结果 |
| --- | --- | --- |
| 固定模拟数据 | 页面、主题、语言、表头排序、窗口命中区域与窄窗口布局 | 通过，退出码 `0`；用时 `89.720` 秒，51 张窗口截图 |
| 实时采样 | 普通权限下的持续采样、性能页刷新、隐藏/恢复与退出 | 通过，退出码 `0`；用时 `30.695` 秒，2 张窗口截图 |
| 进程与数据清理 | 自建测试实例退出、测试配置目录删除、诊断日志保留 | 两个实例均正常退出；两个标识的配置与本地数据目录均已删除，诊断日志均已归档 |
| 前台与异常 | 前台抢占事件、被拒绝的测试控制和 panic 检查 | 两轮前台抢占 `0`、被拒绝控制 `0`、panic `0`，探针标准错误均为空 |

原始输出位于 `target/native-validation/<标签>/`，已复制到本地归档；`events.json` 保存事件与退出码，`logs/` 保存诊断日志。两轮应用本身与探针的退出码均为 `0`。实际查看了模拟进程页和实时性能页截图，未捕获整个桌面。

实时轮次可读取原有已授权服务提供的数据；本任务未安装、更新或配置服务。模拟快照中的示例版本与设备信息来自 fixture，实际构建版本以文件资源和诊断日志为准。

## 现有安装保护

启动测试前记录真实配置文件、已安装程序、服务、卸载项、任务管理器入口和快捷方式的状态或校验值，结束后核对。测试实例的数据经独立根目录隔离，不使用真实配置路径。

核对通过：记录的配置与快捷方式文件、已安装主程序 SHA-256、服务注册信息、卸载项和任务管理器入口均保持原样；持久环境变量保持原样。原始对照和汇总分别保存在本地归档的 `production-footprint-before.json`、`production-footprint-after.json` 与 `protection-verification.json`。

应用代码、资源、锁文件对上游的差异复核通过；构建前后的清单与锁文件校验值一致。此次仓库内的提交仅记录基线与交接，不修改运行时代码。

## 未覆盖范围与下一步

本任务不等于完整 Rust 工作区测试或发布验收。安装、升级、卸载、任务管理器替换、服务安装/更新、驱动与管理员路径，以及其他 Windows 版本、ARM64 和性能测量均未在本任务中验证。

Task 1.0 无剩余阻塞。下一步为 Task 1.1 盘点产品身份，随后完成 Task 1.2 的并存、数据与更新兼容策略。
