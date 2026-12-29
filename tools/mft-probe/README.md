# MFT 离线探测助手

## 主文件表解析和急停演练

`6f89288a` 增加一组由独立父进程监督的合成卷样例。[读取器](src/records.rs) 共用 [Nexus 的原始记录解析代码](../../crates/argus-core/src/space/mft/shared.rs)，不含 Windows 卷适配器。需保留仓库相对目录构建。内置卷共 21 条记录，包含跨段记录、属性列表、扩展记录、稀疏流、备用流、文件名别名、硬链接及晚到的父目录。每次最多返回 333 字节。

| 在工具目录执行 | 预期结果 |
| --- | --- |
| `cargo run --release --locked --offline -- monitor records` | 返回 0。5 个文件、1 个非根目录、25,978 逻辑字节、22,568 分配字节、1 个保留槽跳过、1 个额外硬链接 |
| `cargo run --release --locked --offline -- monitor records-torn` | 尾记录 USA 校验失败，错误 13 |
| `cargo run --release --locked --offline -- monitor records-blocked` | 首通道阻塞，后续通道报告 23，父进程限时强制回收 |
| `cargo run --release --locked --offline -- monitor records-tail` | 收尾投递合成存储故障 51，拒绝已经退出的子进程结果 |
| `cargo run --release --locked --offline -- monitor records-lost` | 收尾监控失联，错误 995 |

后四项预期返回 1，所有场景均必须确认 `exited=true`。若退出未确认，停止试验。原有 8 MiB 签名样例仍可用，监控协议按场景分别校验结果，不接受相互替换。以下旧分块限制仅针对签名样例。两个系列都不能作为整卷性能数据。

## 构建和原有签名样例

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
| `monitor-panic` | 监控循环在读取卡死后发生可捕获的 panic。父进程保留子进程句柄，发出取消，在剩余宽限期后强制结束并确认退出 |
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
| `log-cooperative` | 磁盘故障触发取消，读取线程及时返回，父进程确认退出且未强制终止 |
| `log-mixed-noise`、`log-burst-fault` | 两者都先发送 128 条其他磁盘、身份冲突、文件名、其他类型和无身份记录。前者正常完成，后者紧接着发送目标故障并断开，仍按事件 51 急停 |
| `log-corrupt` | 损坏的 XML 使监控失去可信事件源，按 `source-lost` 急停 |

可从监控进程的标准输入发送首字节 `C` 主动取消。子进程等候首次心跳最多 2 秒。父进程每 100 毫秒发送一次心跳，有效期为 800 毫秒。监控循环的总时限为 4 秒，续期不能延长总时限。收到停止通知、主动取消或超时后，只给一次 400 毫秒退出时间。仍未退出时，父进程仅对所启动的子进程调用 `Child::kill`，再用 `try_wait` 最多确认 2 秒。管道读写放在独立线程，计时线程无需等待管道返回。

监控汇总中的 `notified` 表示收到子进程的停止通知，`forced` 表示强制终止请求返回成功，`exited` 表示已确认进程退出，`child` 是可取得的退出码。保留监控器最先收到的停止原因，后续错误和迟到完成均不能延长宽限时间。仅收到唯一且统计正确的完成报告、输出管道关闭、子进程正常退出且监控无异常时返回 0。失败返回 1，无法确认退出时返回 2。管道最多解析 256 字节，仅接受预定义消息，不转发子进程标准错误或原始输入。

若监控端消失，子进程在管道断开、心跳过期或内部 8 秒总时限到达时停止。停止后仍卡住的合成子进程由独立线程在 2 秒后自行退出。此后备措施依赖子进程仍可调度线程。所有时间值仅用于离线样例。

## 接入前的内存演练

`monitor guard-clean` 运行完整的启动检查、内存读取和退出复核。`src/identity.rs` 的 `Binding` 将模拟卷身份与一种明确的事件目标绑定。`src/events/rehearsal.rs` 在启动子进程前核对模拟授权与绑定，确认事件源就绪。子进程使用同一内置计划，每个读取器在打开后和每次读取前后核对 `Access`。即使授权或目标在最后一块读取期间变化，统计也会作废。所有 `guard-` 场景都不接受外部目标。

| `monitor` 后的场景 | 预期结果 |
| --- | --- |
| `guard-clean` | 返回 0，得到完整统计 |
| `guard-denied`、`guard-unbound`、`guard-mismatch` | 未授权、缺少绑定、同号但目标类型不同。返回 1，不启动子进程 |
| `guard-initial-fault`、`guard-initial-loss` | 首次检查已发现目标故障或事件源失联。返回 1，不启动子进程 |
| `guard-tail-fault`、`guard-tail-loss`、`guard-tail-stall` | 子进程成功退出后先返回两次空结果，再投递目标故障、断开或停止响应。监控仍返回 1，保留 `forced=false exited=true child=0` |

`log-` 和 `event-` 场景在子进程报告开始读取后注入事件，便于验证读取过程中的急停。上述 `guard-` 场景单独验证读取前和读取后的保护。两种演练都只使用合成事件。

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

设备路径和盘符忽略大小写。经典 `EventData` 的直接子项中，未命名的 `Data` 仅在 `disk` 事件中匹配完整磁盘路径，在 `Ntfs` 55、57、137 中匹配完整卷设备路径或盘符。裸数字、局部路径、控制器位置和卷 GUID 均不能确定目标。不推算不同标识的对应关系。所选类型存在多个互相矛盾的有效身份时忽略该记录，避免用字段顺序决定急停。

`UserData` 支持直接字段或一层带命名空间的模板，字段名可来自元素名或 `Data` 的 `Name`。只接受上表五种身份字段，内容必须是单一文本值。消息中提及目标、嵌套在文件名里的字段以及被标记分割的数值都不能触发匹配。缺失、重复或损坏的必要 `System` 元数据按解析失败处理。

`src/system_events.rs` 使用 `EvtSubscribeToFutureEvents | EvtSubscribeStrict` 持续订阅本机 `System` 的新记录，直到合成任务结束。`src/events/log.rs` 仅接受级别 1 至 3 的以下事件。NTFS 140 的 `Error` 或 150 的 `FailureStatus` 明确为零时忽略。

| 提供程序 | 事件 ID |
| --- | --- |
| `disk` | 7、11、15、51、153、157 |
| `Microsoft-Windows-Ntfs` | 7、140、143、144、150、162、163、211 |
| `Ntfs` | 55、57、131、137 |

新增的 131 表示文件系统结构无法修复，143、144 对应有 DAX 映射时的意外移除或带已有映射的重新挂载，211 表示精简配置卷的映射修复失败。130、210 已报告修复成功，不触发急停。字段依据为本机 `Get-WinEvent -ListProvider` 暴露的模板，测试输入为虚构值。`disk` 未列出模板，未猜测驱动的数字字段位置。

订阅线程在创建时检查通道和查询状态，等待新事件通知后用 `EvtNext` 和 `EvtRender` 逐条读取。XML 缓冲区上限为 256 KiB。读空后重新等待通知。空闲时约每 40 毫秒检查状态，连续有记录时也定期检查。匹配时输出 `stage=event reason=storage`，`code` 为事件 ID。原有合成卷场景的 `code` 仍为非零模拟 I/O 错误码。输出不含原始事件、路径或标识。

`src/events/feed.rs` 将监控分成三个阶段。

1. 启动前最多等 2 秒，处理已到达的记录，直到第一次健康的空结果。故障、失联或超时均不启动子进程。
2. 运行中仅事件线程持有发送端，队列容量为 8，每轮最多处理 8 条。订阅报错、记录丢失导致订阅失效、渲染或解析失败、发送端断开、连续 500 毫秒无响应均按 `stage=event reason=source-lost code=995` 停止。过期后恢复投递也无法续期。
3. 确认子进程正常退出并收到完整结果后，继续观察至少 200 毫秒，再开始最后一次检查。读空并关闭事件源后才可返回成功。收尾总计最多 500 毫秒，且每次等待仍受剩余健康时限限制。迟到故障、主动取消、失联或持续积压无法读空都会否决成功。这个有界窗口无法覆盖更晚的投递。

Windows 下可显式运行默认跳过的三项只读测试。分别取一条已有的 `Microsoft-Windows-Ntfs` 信息事件 98 验证渲染，连续检查新事件订阅 25 次，以及用虚构目标完成真实订阅与内存子进程的全程联调。缺少事件 98 时第一项会失败。测试均不写入事件日志或制造故障。

```powershell
cargo test --locked --offline live_ -- --ignored
cargo test --release --locked --offline live_ -- --ignored
```

## 测试边界

- `src/plan.rs` 接收已解码的簇段，按逻辑顺序规划每块最多 4 MiB 的读取。拒绝缺口、重叠、越界、算术溢出和需要跨段拼接记录的布局。离线计划最多 65,536 块。
- `src/probe.rs` 在工作线程内创建独立的同步读取器，按块编号领取工作。线程数限定为 1 到 64，实际数量不超过块数。只共享只读样例和调度状态。短读从实际返回位置继续，提前返回零字节即失败。
- `src/watch.rs` 控制进程内的心跳和首错通知。单进程命令只发送启动心跳，默认有效期 2 秒，总时限 600 秒。程序先报告首个失败，再等待线程退出。停止通知本身无法中断阻塞的同步调用。
- `src/supervise.rs` 和 `src/supervise/pipe.rs` 负责独立监控与消息校验，`src/worker.rs` 接收控制指令并模拟故障。`tests/monitor.rs` 检查实际子进程的输出、退出码和限时回收。未接入卷句柄、真实授权或内核 I/O。
- `src/events/fixtures.rs` 用合成事件验证过滤和急停。系统日志可能延迟、缺失或使用其他字段，任务结束后到达的记录无法补救。通道状态正常也不能证明驱动已报告全部异常。未使用 ETW 或存储驱动通知。

## 真实接入前仍须验收

用户已授权一次性 Windows VM 中的专用 NTFS VHDX 方案，实际运行条件尚不具备。当前工具没有真实读取开关。不得把命令行选择器当作授权凭据，或把内存演练成功用作恢复实测的依据。详见[原始扫描验收条件](../../nexus/NTFS-MFT.md)。

- 在一次性专用 NTFS 测试卷上独立核实有效授权、卷身份和事件目标的对应关系。无法确认、发生重挂载或授权变化时停止。单一目标不能覆盖其他类型的记录。
- 每个线程分别打开独立同步句柄，禁止共享或复制同一异步文件对象。先限定小样本和总时限，核对读取前后复查、短读、首错通知与释放。保留外部急停和受限输出。
- 真实驱动模板、延迟与丢失、日志服务中断和内核 I/O 阻塞需要可控的隔离环境。分别记录故障发生、投递、取消、终止请求和实际退出。退出未确认时停止后续试验。不得在开发机上制造故障或更改服务。
- 通过上述验证后再评估正式 F5/F6 和特权服务接入。旧助手和旧监控脚本继续停用。
