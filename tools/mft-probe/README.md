# MFT 离线探测助手

`mft-probe-offline` 的读取器始终只处理内存样例。独立监控器可显式选择只读订阅 Windows 系统事件。默认命令和默认测试均不订阅。工具不打开卷或设备，不连接特权服务，不读取或恢复已保存的授权。旧程序和旧监控脚本保持停用。

此工具使用独立 Cargo 工作区，避免被应用打包或继承应用的 panic 终止配置。`roxmltree` 解析事件 XML，Windows 下的 `windows-sys` 提供事件日志接口。离线构建需已缓存锁文件所列依赖。根工作区的测试不会自动覆盖它。在本目录运行以下命令。

```powershell
cargo test --locked --offline
cargo test --release --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo fmt --all -- --check
```

用 `cargo run --locked --offline` 检查 1 MiB 和 7 MiB 两段样例。三个线程最多领取三块，覆盖 8,388,608 字节，预期有 8,192 个 `FILE` 签名。签名数不代表有效文件数。附加 `-- short` 可模拟每次最多返回 4,093 字节的短读，结果应相同。

单进程故障样例可在命令后附加 `-- cancel`、`-- read-error`、`-- eof`、`-- panic`、`-- denied` 或 `-- wrong-volume`。每次只接受一个内置场景。成功退出码为 0，输出一行 `DONE offline` 和统计。失败退出码为 1，输出一行 `STOP offline`，仅含阶段、原因和数值错误码。命令行测试检查标准错误为空。

## 独立监控与急停

`monitor` 模式由父进程计时，通过匿名管道控制同一份离线程序启动的一个子进程。只能运行内置场景，不能指定程序、读取路径或进程号。下列命令分别验证持续心跳、卡死时主动取消和无停止通知时的超时回收。后两条预期返回 1，Cargo 会额外提示子命令退出失败。

```powershell
cargo run --locked --offline -- monitor slow
cargo run --locked --offline -- monitor cancel-hang
cargo run --locked --offline -- monitor silent
```

| `monitor` 后的场景 | 预期结果 |
| --- | --- |
| 默认、`normal`、`short`、`slow` | 完整统计一致。`slow` 的多次短读跨过两个心跳有效期 |
| `cancel`、`disconnect`、`miss-heartbeat` | 确认进入读取后，分别发取消指令、关闭控制管道、保持连接但停止心跳。子进程报告对应原因并自行退出 |
| `read-error`、`eof`、`panic`、`denied`、`wrong-volume` | 保留单进程的失败原因 |
| `error-hang`、`cancel-hang` | 读取卡死后另一个线程报错 23，或由监控端主动取消。收到停止通知后仍须强制结束子进程 |
| `hang`、`silent` | 总时限到达后急停。前者会报告停止，后者不输出任何消息 |
| `crash` | 模拟子进程直接以 23 退出。缺少终态报告，监控端判定失败 |
| `storage-event` | 合成事件先发送无关事件和其他卷的 I/O 故障，再发送目标合成卷的 I/O 故障。监控端保留匹配事件作为首错并急停 |
| `event-source-lost` | 合成事件源先发送无关事件，再报告事件源失联。监控端按失联停止 |
| `event-noise` | 连续发送 32 条无关或属于其他合成卷的事件。扫描正常完成，不触发急停 |
| `log-fault` | 合成磁盘 80 和磁盘 8 的事件 51，目标为磁盘 8。匹配后立即断开事件源，保留事件 51 并急停 |
| `log-volume` | 合成 NTFS 事件 140，卷设备号匹配，急停 |
| `log-lost`、`log-stall` | 分别模拟事件线程退出和停止响应，按 `source-lost` 急停 |
| `log-noise` | 32 条合成事件都属于磁盘 80，目标磁盘 8 的任务正常完成 |
| `log-template` | 用结构化 `UserData` 模板提供明确的磁盘身份，仍按事件 51 急停 |
| `log-missing-identity` | 结构化模板只含消息文本而没有目标身份，任务正常完成，不误停 |
| `log-delayed-fault` | 目标事件延迟投递，仍在健康检查窗口内被处理并急停 |

可从监控进程的标准输入发送首字节 `C` 主动取消。子进程等候首次心跳最多 2 秒。父进程每 100 毫秒发送一次心跳，有效期为 800 毫秒。监控循环的总时限为 4 秒，续期不能延长总时限。收到停止通知、主动取消或超时后，只给一次 400 毫秒退出时间。仍未退出时，父进程仅对所启动的子进程调用 `Child::kill`，再用 `try_wait` 最多确认 2 秒。管道读写放在独立线程，计时线程无需等待管道返回。

监控汇总中的 `notified` 表示收到子进程的停止通知，`forced` 表示强制终止请求返回成功，`exited` 表示已确认进程退出，`child` 是可取得的退出码。保留监控器最先收到的停止原因，后续错误和迟到完成均不能延长宽限时间。仅收到唯一且统计正确的完成报告、输出管道关闭、子进程正常退出且监控无异常时返回 0。失败返回 1，无法确认退出时返回 2。管道最多解析 256 字节，仅接受预定义消息，不转发子进程标准错误或原始输入。

若监控端消失，子进程在管道断开、心跳过期或内部 8 秒总时限到达时停止。停止后仍卡住的合成子进程由独立线程在 2 秒后自行退出。此后备措施依赖子进程仍可调度线程。所有时间值仅用于离线样例。

## 只读订阅 Windows 事件

仅 `monitor windows-events <目标>` 使用真实事件源。下例以虚构磁盘号检查订阅与退出。目标仅在父进程中比较，子进程固定执行 `slow` 合成读取。程序不会探测目标是否存在，正常完成也不能证明目标受到了有效保护。

```powershell
cargo run --release --locked --offline -- monitor windows-events disk:4294967294
```

每次只接受一个目标。磁盘号和卷设备号为十进制无符号 32 位数，盘符为单个英文字母。只匹配 `EventData/Data` 或结构化 `UserData` 中的显式身份字段，不查本地化消息、文件名或二进制内容。

| 示例 | 匹配的事件字段 |
| --- | --- |
| `disk:8` | `DiskNumber` 为 8，或 `DeviceName` 为 `\Device\Harddisk8\DR42` 等设备路径。只比较磁盘号，实例号须为数字 |
| `volume:81` | `DeviceName`、`VolumeName` 或 `VolumeId` 为 `\Device\HarddiskVolume81` |
| `drive:Q` | `DriveName`、`VolumeName` 或 `VolumeId` 为 `Q:` 或 `Q:\` |

经典事件的未命名字段也可按完整路径或盘符匹配。忽略大小写。不同标识之间不推算映射。没有明确目标、设备号不同、仅含控制器位置或仅含卷 GUID 的事件会忽略。

`UserData` 模板只接受 `DiskNumber`、`DeviceName`、`DriveName`、`VolumeName` 和 `VolumeId` 这些身份字段。没有目标身份的事件即使消息文本包含设备路径或盘符也会忽略。事件在收尾请求之后、剩余健康租约内到达时仍会先于成功判定处理。超过健康租约才到达的记录按事件源失联处理，不能重新放行任务。

`src/system_events.rs` 使用 `EvtSubscribeToFutureEvents | EvtSubscribeStrict` 持续订阅本机 `System` 的新记录，直到合成任务结束。`src/events/log.rs` 仅接受级别 1 至 3 的以下事件。NTFS 140 的 `Error` 或 150 的 `FailureStatus` 明确为零时忽略。

| 提供程序 | 事件 ID |
| --- | --- |
| `disk` | 7、11、15、51、153、157 |
| `Microsoft-Windows-Ntfs` | 7、140、150、162、163 |
| `Ntfs` | 55、57、137 |

订阅线程用 `EvtNext` 和 `EvtRender` 读取单条记录，XML 缓冲区上限 256 KiB。读空后等待通知，空闲时每约 40 毫秒检查通道和订阅状态。未出现新故障也可保持健康。匹配时输出 `stage=event reason=storage`，`code` 为事件 ID。原有合成卷场景的 `code` 仍为非零模拟 I/O 错误码。输出不含原始事件、路径或标识。

`src/events/feed.rs` 在启动子进程前最多等 2 秒确认订阅可用。初始化失败不启动子进程，也不降级到无监控模式。仅事件线程持有发送端，队列容量为 8，监控器每轮最多处理 8 条。订阅报错、记录丢失导致订阅失效、渲染或解析失败、发送端断开、连续 500 毫秒无响应均按 `stage=event reason=source-lost code=995` 停止。正常退出前还须在剩余健康时限内完成最后一次检查，处理队列中已到达的事件。

Windows 下可单独运行默认跳过的两项只读测试。第一项取一条已有的 `Microsoft-Windows-Ntfs` 信息事件 98 验证 XML 渲染，缺少该记录时测试会失败。另一项连续检查新事件订阅 25 次。两项均不写入日志或制造故障。

```powershell
cargo test --locked --offline live_ -- --ignored
```

## 测试边界

- `src/plan.rs` 接收已解码的簇段，按逻辑顺序规划每块最多 4 MiB 的读取。拒绝缺口、重叠、越界、算术溢出和需要跨段拼接记录的布局。离线计划最多 65,536 块。
- `src/probe.rs` 在工作线程内创建独立的同步读取器，按块编号领取工作。线程数限定为 1 到 64，实际数量不超过块数。只共享只读样例和调度状态。每次读取前复核模拟授权和卷身份。短读从实际返回位置继续，提前返回零字节即失败。
- `src/watch.rs` 控制进程内的心跳和首错通知。单进程命令只发送启动心跳，默认有效期 2 秒，总时限 600 秒。程序先报告首个失败，再等待线程退出。停止通知本身无法中断阻塞的同步调用。
- `src/supervise.rs` 和 `src/supervise/pipe.rs` 负责独立监控与消息校验，`src/worker.rs` 接收控制指令并模拟故障。`tests/monitor.rs` 检查实际子进程的输出、退出码和限时回收。未接入卷句柄、真实授权或内核 I/O。
- `src/events/fixtures.rs` 用合成事件验证过滤和急停。系统日志可能延迟、缺失或使用其他字段，任务结束后到达的记录无法补救。通道状态正常也不能证明驱动已报告全部异常。未使用 ETW 或存储驱动通知。
