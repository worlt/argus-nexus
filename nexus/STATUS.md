## 2026-12-29 MFT 合成事件模板、身份缺失与延迟投递补测

- 从文档基线 `35c9e93c` 继续，源码和工具说明已提交为 `1ffddc15`。改动只在 [独立工具](../tools/mft-probe/README.md)。`events/log.rs` 现在同时检查经典 `EventData/Data` 和结构化 `UserData`，但 `UserData` 只接受明确的磁盘、设备、卷或盘符字段，消息文本、文件名和任意未知字段不会成为身份。
- 新增 `log-template`、`log-missing-identity` 和 `log-delayed-fault` 合成场景。结构化模板中的 `DiskNumber=8` 触发事件 51 急停。只有消息文本而没有目标身份时，8,388,608 字节内存样例正常完成。延迟 120 毫秒的目标事件仍在监控中被处理并急停。
- `Feed` 收尾测试覆盖了停止请求之后才到达的目标故障。剩余健康租约内的故障先于成功判定处理。超过 500 毫秒健康租约的故障按 `source-lost` 处理，不能重新放行任务。单一标识仍不推断磁盘、卷设备号和盘符之间的对应关系。
- 在 `tools/mft-probe` 运行调试版和优化版 `cargo test --locked --offline`，各 59 项通过，2 项既有只读实测按设计忽略。`cargo clippy --locked --offline --all-targets -- -D warnings`、`cargo fmt --all -- --check` 和 `git diff --check` 通过。优化版合成程序的单次结果为 `log-template` 返回 1、451 毫秒，`log-missing-identity` 返回 0、2,013 毫秒，`log-delayed-fault` 返回 1、569 毫秒。输出分别保留事件 51 或完整成功统计。

真实 MFT 读取继续暂停。本轮没有打开真实卷、恢复授权、启动旧助手或旧脚本，也没有改正式 F5/F6、特权服务或系统设置。没有重跑两个 `live_` 只读事件测试。真实驱动使用的事件模板、日志服务中断、事件是否丢失及真实存储故障时序仍未验证，当前结论只适用于合成 XML 和用户态内存样例。

## 2026-12-29 MFT 独立监控接入只读 Windows 系统事件

- 从 `67370763` 继续，本地代码 `1cfefbea`。仅修改 [独立工具](../tools/mft-probe/README.md)，新增 `monitor windows-events <目标>`。父进程先建立 `System` 日志的严格订阅，只收新事件。目标按磁盘号、卷设备号或盘符之一精确匹配。子进程只运行 `slow` 内存样例。未打开或读取真实卷，未恢复或修改授权，未启动旧助手或旧脚本，未改 F5/F6 和特权服务。
- 对照本机事件提供程序模板，按 `disk`、`Microsoft-Windows-Ntfs` 和 `Ntfs` 的指定 ID、级别与结构化字段过滤。无需启动跟踪会话、安装驱动或更改系统设置。监控只输出事件 ID 或固定失联码。事件线程独占发送端，容量 8，每轮最多消费 8 条。初始检查限时 2 秒，运行中 500 毫秒无响应、订阅出错或通道断开均停止。仅在确认正常退出后等待最后一次健康检查，已排队故障仍可否决成功。
- 首次只读联调出现 `source-lost`，监控取消了内存任务并确认退出。独立测试定位为读空后未等通知再次调用 `EvtNext`，系统返回 4317。修正为读空后等待通知，空闲时由 `EvtGetLogInfo` 和 `EvtGetQueryInfo` 检查通道和订阅状态。没有把 4317 加入正常返回值。
- 在 `tools/mft-probe` 运行 `cargo test --locked --offline` 和 `cargo test --release --locked --offline`，各通过 53 项（33 项单元、2 项命令行、18 项进程），各默认跳过 2 项只读实测。另用 `cargo test --locked --offline live_ -- --ignored` 和对应 `--release` 命令分别通过 2/2。连续检查真实订阅 25 次，另从事件日志取一条现有 NTFS 98 信息事件验证渲染，不输出原文。严格 Clippy、Rust 格式、`node scripts/notices.mjs --check`、提交格式与差异空白检查通过。

下表为优化版从启动父进程至返回的单次总耗时。前四行均为合成事件配合用户态卡死样例，返回 1，`notified=true forced=true exited=true child=1`。后两行均返回 0，完成 8,388,608 字节内存样例，`forced=false exited=true child=0`。检查结束时未发现残留的新版助手进程。

| 场景 | 结果 | 毫秒 |
| --- | --- | ---: |
| `log-fault` | 磁盘 8 的事件 51。随后发送端断开、子进程报告取消，首错仍为 51 | 459 |
| `log-volume` | 目标卷 NTFS 事件 140，急停 | 455 |
| `log-lost` | 事件线程退出，失联停止 | 451 |
| `log-stall` | 事件线程无响应，失联停止 | 950 |
| `log-noise` | 目标磁盘 8，32 条磁盘 80 的事件均未误停 | 2,015 |
| `windows-events disk:4294967294` | 使用虚构目标只读订阅真实系统事件，无匹配故障 | 2,027 |

真实 MFT 读取继续暂停。此次没有制造磁盘故障、停止事件日志服务或清除日志。真实驱动上报时机、系统事件丢失或延迟、设备与卷的身份映射、未列出的提供程序、内核 I/O 卡死和真实急停时限均未验证。故障处置的依据来自合成输入。

## 2026-12-29 MFT 合成存储事件、失联与误停防护

- 本地代码提交 `27104b48`。在离线助手增加独立于子进程输出的合成事件队列，不订阅 Windows 事件源。目标卷使用固定的虚构标识。匹配到目标卷非零存储 I/O 故障或事件源明确失联时，监控保留第一个停止原因、发出取消并按既有宽限流程确认退出或急停。
- 无关事件、零错误码事件及其他卷上的存储故障都忽略。32 条噪声事件实际穿过容量为 8 的有界队列，正常任务仍以完整统计成功，未误停。匹配故障与事件源失联分别在子进程卡死时触发急停。单元测试覆盖事件分类、错误来源先后顺序与噪声过滤，进程测试覆盖事件急停和噪声下正常完成。
- 在 `tools/mft-probe` 最终运行调试版和优化版 `cargo test --locked --offline`、`cargo test --release --locked --offline`，各 40 项通过，无忽略。严格 Clippy、格式检查和 `git diff --check` 通过。首次全量测试发现噪声场景成功完成后被会话类型判成失败，已修正完成条件并复跑全套。
- 未接入或实测 Windows 事件日志、ETW、存储驱动通知、真实卷、真实授权或管理员路径。事件类别是否覆盖真实故障、真实事件源断开语义和真实急停时限仍未知。旧助手与旧监控脚本保持停用，真实读取保持暂停。

## 2026-12-28 MFT 独立监控和卡死急停（仅合成数据）

- 本地代码 `cdf4a80c`。在[离线助手](../tools/mft-probe/README.md)增加 `monitor` 模式，父进程只启动同一程序的合成子进程。标准库实现，不接收外部程序、路径或进程号。未运行旧助手或旧监控脚本，未读取真实卷，未改应用、服务、授权或系统设置。
- 控制管道先发送启动心跳，后续每 100 毫秒续期，有效期 800 毫秒。父进程独立计时，4 秒总时限到达时发出取消。停止通知、取消或超时启动一次 400 毫秒等待，仍未退出时对所持子进程句柄请求强制终止，再限时 2 秒确认退出。丢失监控连接后，仍能调度的子进程还有后备退出线程。仅接受预定的状态和统计，检查唯一终态、管道结束和进程退出码，拒绝迟到的成功报告。
- 在 `tools/mft-probe` 运行 `cargo test --locked --offline` 和 `cargo test --release --locked --offline`，各 34 项通过，无忽略。其中 21 项单元测试、2 项原命令行测试、11 项独立监控与子进程测试。覆盖跨心跳有效期的慢读、缺失启动心跳、心跳过期、管道断开、标准输入取消、直接退出、首错、停止通知与实际退出分离、无消息超时及断开后的后备退出。首次 Clippy 提示单字节数组写法，格式检查提示测试换行，修正后 `cargo clippy --locked --offline --all-targets -- -D warnings`、`cargo fmt --all -- --check` 和差异空白检查通过。
- 另用优化版逐一运行下表场景。耗时为本次单次调用从启动监控到返回的总时间。四次均报告 `forced=true exited=true child=1`，监控进程均按预期返回 1，结束后同名离线助手进程数为 0。

| 合成场景 | 首个停止原因 | 收到停止通知 | 总耗时 |
| --- | --- | --- | --- |
| `cancel-hang` | 主动取消，995 | 是 | 448 毫秒 |
| `error-hang` | 另一线程读取错误，23 | 是 | 449 毫秒 |
| `hang` | 总超时，1460 | 是 | 4,439 毫秒 |
| `silent` | 总超时，1460 | 否 | 4,447 毫秒 |

本次卡死由用户态线程永久等待模拟。未验证内核 I/O 卡死、真实 Windows 存储事件、卷身份与授权、强制终止请求失败或整个进程无法调度时的后备退出。真实读取继续暂停，以上时间不用于推断真实卷扫描速度或急停上限。

## 2026-12-28 新版 MFT 探测助手离线验证

- 本地代码 `e4c84c34`。新增独立的 [MFT 离线探测助手](../tools/mft-probe/README.md)，只用标准库和内存样例。主工作区、F5/F6、特权服务和现有授权未改。未运行旧助手或旧监控脚本，未读取真实卷。
- **分块。** 用固定步长的纯算术模型复现 1 MiB 与 7 MiB 两段仅覆盖 5 MiB 的问题。逐段按实际长度推进后，三块分别为 1、4、3 MiB。375 组分段与尾部组合核对了连续性和物理偏移。另对 32 段、超过 6 GiB 的合成布局核对 64 位偏移，只规划范围。越界、重叠、缺口、溢出和跨段半条记录都会拒绝。
- **并发。** 16 个线程各自创建并使用同步内存读取器，强制同时进入首轮读取，257 块各领取一次。97 个乱序物理段、2,048 字节记录和不同长度的短读，在 1、2、4、8、16、32、64 个工作线程配置下与逐条核算一致。测试覆盖模拟授权撤回和卷身份改变。
- **停止与错误。** 监控端等待首错或线程结束，最后核对字节数。两个线程分别报错时，首错通知能在另一线程解除阻塞前发出。补测发现清理阶段触发的取消曾覆盖读取错误 23，已改为先保存错误再释放读取器。主动取消和监控断开时，16 个阻塞中的模拟读取器解除阻塞后全部释放，未返回部分成功。另验证缺少启动心跳、续期、过期、迟到心跳、总超时、零字节、异常长度和线程 panic。
- **验证。** 在 `tools/mft-probe` 下运行 `cargo test --locked --offline` 与 `cargo test --release --locked --offline`，各通过 18 项单元测试和 2 项命令行测试，无忽略。命令行测试使用新构建的离线程序，核对成功与短读统计、8 个失败场景的单行输出、退出码及标准错误。首次严格 Clippy 提示测试类型过长，提取别名后 `cargo clippy --locked --offline --all-targets -- -D warnings` 和 `cargo fmt --all -- --check` 通过。
- **限制。** 本次只验证进程内控制和模拟数据，无法证明 Windows 同步句柄、系统级急停或真实吞吐量。真实读取继续暂停。后续先用合成助手验证独立监控与卡死回收，正式 NTFS 解析和卷访问仍待后续工作。

## 2026-12-28 MFT 探测助手离线诊断（已定位，未修复）

旧助手混用了异步句柄和同步读取。工作线程共用一个卷句柄，等待的是整个句柄的信号。其他请求完成也可能唤醒等待者。Rust 发现本次请求仍在进行，为避免返回后系统继续使用已失效的缓冲区，主动终止了进程。该证据只涉及临时助手，没有显示正式扫描器或磁盘损坏。

- **现场吻合。** 应用程序事件 1000、WER 1001 和小型转储指向 `probe-mft.exe+0x24914`。转储、PE 与 PDB 的 CodeView 标识及版本一致。异常 `0xC0000409` 的参数为 `7`，对应 Windows SDK 的 `FAST_FAIL_FATAL_APP_EXIT`，不能仅凭主码判为栈缓冲区越界。
- **调用链。** 转储中 5 个工作线程停在同一条 `int 29h`，保存的文件引用与句柄相同，请求偏移各不相同。两层返回地址为 `0x2D0E3` 和 `0x3195`，对应 `Handle::synchronous_read` 返回到 `FileExt::seek_read`，再返回到 `probe-mft.rs:149`。初始化读取的返回地址是 `0x5F30`。这些偏移只适用于归档的旧构建。
- **触发条件。** `probe-mft.rs:102–109,134,149` 以 `FILE_FLAG_OVERLAPPED` 打开文件，使用空重叠参数调用 `DeviceIoControl`，随后用 `Arc::clone` 共享文件。反汇编显示 `NtReadFile` 返回 `0x103` 后等待同一句柄，再查本次状态。若仍为 `STATUS_PENDING`，在 `0x24882` 跳入终止分支。该分支引用的静态文字为 `I/O error: operation failed to complete synchronously, aborting`。旧监控只留下 `client stderr present`，没有保存原始错误文本。终止发生在标准库内部，普通返回值处理和 panic 钩子无法拦截。
- **另有漏读和错误延迟。** 第 140–156 行固定领取 4 MiB，却只读到当前段末。合成的 1 MiB 与 7 MiB 两段会漏掉逻辑区间 `[1, 4) MiB`，仅累计 5 MiB。第 161–176 行先等字节达标再回收线程，遇到漏读或工作线程返回错误，会在心跳正常时等到超时。两者均不能解释本次终止指令。未根据合成样例推断实际卷漏读量。
- **离线核验。** 本地归档 `archives.local/2026-12-28/mft-diagnosis/` 的 `check_dump.py` 仅核查转储元数据、指定栈位置和归档二进制，`check_ranges.py` 的 4 个纯内存测试通过，含 250 组分段及尾部边界组合。转储保留在系统原处。未运行旧助手或监控脚本，未读取真实卷，未修改正式程序、授权或系统设置。尚未验证新助手、监控急停或真实读取。

### 首次暂停时的测量

- 用户要求扫描不受常规内存预算限制并尽量用满并行资源，同时保持系统异常监控和急停。
- 同机完整结果：F5 为 188.32 秒、3,858,000 左右文件和 4,903,000 左右节点；F6 为 47.63 秒、3,900,000 左右文件和 4,966,000 左右节点。两种权限路径能看到的文件范围不同，计数不完全相同。F6 热缓存直接测量为 16.18 秒，查询 12.92 秒、解析 0.45 秒、建索引约 2.07 秒。缓冲区 A/B 为 512 KiB 16.30 秒、4 MiB 16.18 秒、16 MiB 17.86 秒，未证明放大缓冲有稳定收益。SpaceKnife 截图为约 5.7–8.3 秒，当前 Nexus F6 约慢 2–3 倍。
- MFT 只读可行性探测通过授权卷句柄取得 NTFS 卷数据，读出 MFT 起始签名，并解析到 32 个数据段；MFT 有效数据约 5.999 GB。直接打开 `\\?\C:\$MFT` 被拒绝。
- 16 线程探测退出时没有观察到存储或服务事件，按“出问题就停”停止后续 MFT 读取。正式代码没有 MFT 改动，保留 512 KiB 查询缓冲。上次定向布局单测 1/1 通过，临时计时代码已移除。整体优化尚未完成，按原约定在完成后撤销 C: 快速扫描授权。

## 2026-12-28 普通扫描深层预读与扩展名汇总优化

- 代码提交 `b4705c44`。普通扫描在目录栈积累足够的待处理分支后，提前读取当前层的同级目录。深层少分支目录可以和上层兄弟目录重叠读取，宽目录仍限制在同级范围。索引写入顺序、权限令牌、硬链接归属、预算截断、暂停和取消行为保持不变。
- `Builder::finish` 复用连续文件名的后缀和小写结果，保留无扩展名、大小写折叠、超长后缀和 8,192 种类型上限的原有规则。新增单测覆盖大小写折叠和不可用后缀。
- 本地 Release 测量程序使用临时真实文件树和热缓存目录，10 轮交替运行并核对文件数、目录数、逻辑大小、分配空间、跳过和重复计数。32,768 个文件、5,461 个目录的深层树中位数由 245.4 ms 降至 143.9 ms，减少 41%。65,536 个文件、8,321 个目录的宽树由 158.7 ms 降至 152.5 ms，单目录 32,768 个文件由 28.8 ms 降至 27.9 ms。仓库 `crates` 和 `vendor` 小目录未见稳定退化。
- 1,000,000 条合成索引的 8 轮汇总测量中，均匀扩展名由 528.6 ms 降至 484.7 ms，减少 8.3%。混合扩展名由 531.4 ms 降至 530.6 ms，基本持平。该数据只覆盖内存索引汇总，不代表整盘扫描耗时。
- 当前已加载项目记录的 MSVC/Windows SDK 环境，发行配置 x64 安装包构建成功。包为 `archives.local/2026-12-28/Argus Nexus_0.8.7+1978.g2d103cc_x64-setup.exe`，大小 11,617,528 字节，SHA-256 `2C6E3DB9141C1196A869E833D6A770C5E5487B4372A3C86BF66A13490B4D5D40`。主程序版本为 `0.8.7+1978.g2d103cc`，主程序 SHA-256 `8E8F64BE22C913CE120EA6CFE0B8E46D84001926BD01180C95D2FBD4CF85F03A`，包未签名。构建仍有 NSIS `SkipIfPassive` 未引用警告。
- 当前代码通过核心空间测试 16 项、服务空间测试 7 项，3 项核心测试按设计忽略。`space::tests::generated_tree` 在 4,096 个文件和 64 个目录上三轮耗时为 3.6703、2.8231、2.4694 ms，逻辑大小 4,194,304 字节，分配空间 16,777,216 字节。
- 本机只有系统 C: 盘和恢复分区，当前进程未提升，未在个人磁盘或恢复分区运行快速扫描。已有一次性 Windows runner 的 `space::tests::lab_fast_volume` 在专用 NTFS VHDX 上通过，证明同一隔离卷的普通与快速扫描结果一致，但没有本次包的同机计时。用户试用时应在同一分区分别记录普通扫描和快速扫描的耗时、文件数、跳过数和重复数。

## 2026-12-28 NTFS 快速扫描与动态并发

- 最新 x64 测试安装包 `archives.local/2026-12-28/Argus Nexus_0.8.7+1974.g78f2f33_x64-setup.exe`。共 11,618,768 字节，SHA-256 `593EAB83264D039CDEF78DEC0AFC41CC7F4F376E05C345484D4A8F1B15DB7141`，与构建原件相同。未签名，未运行安装器，未提权、推送或发布。
- 本地代码 `78f2f333`，对照 `358d9894`。参考 SpaceKnife [NTFS 分段读取与顺序处理](https://github.com/DuskXi/SpaceKnife/blob/50e43a032b1a0f7638fe2f874fd555d049b5c906/crates/sk-native/src/mft/scan.rs)及[目录并发调节](https://github.com/DuskXi/SpaceKnife/blob/50e43a032b1a0f7638fe2f874fd555d049b5c906/crates/sk-native/src/hardscan/pace/mod.rs)。Nexus 继续使用 Windows 的文件布局查询，无新增原始卷读取、权限或依赖，未复制外部代码。
- F6 复用 255 个 UTF-16 单元的缓冲。扫描管道按现有 `Item` 解码顺序发送六字段数组，兼容旧对象。默认完整模式下，批次解码并经过暂停和取消检查后确认，允许发送端准备下一批。临时内存限制仍等当前批次完成后才确认。每批最多 512 项、每帧至多 1 MiB。服务端原有的进程身份、卷标识、授权复查与断开检测不变。
- F5 预读从最多 4 个后台线程起步，按首批回复的等待情况调节，最多 8 个且小于可用处理器数。初版按整个目录用时判断，包含了回复队列阻塞和用户暂停，故弃用。现在每个目录只取首批样本，重复长等待减半，供给充足时逐步缩减，保持深度优先写入和原有队列上限。

### 同机分段计时

- Windows x64，使用当前提交前后相同的输入与编译配置。全部时间为中位数。原始计时与临时测试代码见 `archives.local/2026-12-28/scan-ntfs/`。编译期间的初测有明显调度干扰，正式对照在编译结束后交替运行。
- F5 独立 Release 测量程序，每版 10 次。普通权限 NTFS 热缓存目录，每个文件 1 KiB，每 64 个末级目录放入一组。每轮检查文件数、逻辑大小、跳过和重复计数，两版分配空间相同。与上轮树形不同，本次未添加额外空目录。
  - 8,192 个末级目录、65,536 个文件，211.6 ms 降至 143.0 ms，减少 32%。两版范围分别为 199.8–214.5 和 139.3–147.9 ms。
  - 128 个末级目录、65,536 个文件，32.0 ms 降至 29.2 ms，约减少 9%，区间部分重叠。
  - 一个末级目录、32,768 个文件，35.9 ms 和 37.3 ms。该场景未启用预读，波动区间重叠。
- F6 Quick 构建，每组 16 次。合成 1,024,000 条 NTFS 布局记录，含中文和非基本多文种平面字符，解析及释放从 115.1 ms 降至 92.0 ms，减少 20%。记录来自内存。
- F6 本地管道测试用同一进程的两个线程传输 262,144 条模拟记录，含真实命名管道、确认、预览跟踪和最终索引汇总。旧版 187.1 ms，仅压缩字段表示 145.3 ms，再交叠发送和建索引为 107.2 ms，合计减少 43%。首批 JSON 由 53,151 字节降至 28,063 字节。每轮检查文件数、分配大小、逻辑大小及跳过和重复计数。
- 本机普通权限且未配置实验虚拟机。未在个人磁盘做整卷扫描，未实测本版管理员授权、真实 NTFS 卷查询、冷缓存、机械硬盘或与 SpaceKnife 的同机速度。以上两项 F6 测量分别覆盖独立阶段，不能相加或折算为整卷提速。已在测试构建中增加查询、解析和批次回调计时，专用卷测试的回调直接建索引，不含服务管道。

### 回归检查

- `cargo test --locked --offline --profile quick -p argus-core -p argus-service --lib space::` 核心 15 项通过、3 项默认忽略，服务 7 项通过。另显式运行 `space::tests::generated_tree`，临时树 4,096 个文件及八次预览核对通过。开发配置的核心 15 项与应用 `space_scan` 3 项通过。覆盖长文件名、无效编码、截断、旧版批次、帧上限、确认时机、取消、预算、硬链接、线程权限及退出。
- 定向 Clippy 初次指出测试中定长分组的写法，改用数组分组后 `-D warnings` 通过。三个 Rust 文件格式检查通过。宿主文档初次超过章节段落限制，按主题拆分后两篇架构文档和 1,807 份文件的引用检查通过。
- `corepack pnpm exec node scripts/build.mjs --installer --arch x64` 成功，NSIS 仍有 6010 警告，未引用的 `SkipIfPassive` 已由编译器剔除。核对主程序版本、PE 架构、导入及构建输入与 `ArgusNexus.exe` 的 SHA-256 一致。发行版 `disk-space` 隔离模拟检查通过，25 秒，无失败。已解除开发脚本暂停，测量用的 163,840 个临时文件和独立构建目录已清理。自动审批拦截了系统临时目录中参考副本的递归删除，副本不参与构建。

## 2026-12-28 空间分析扫描提速

- 免安装 x64 Quick 试用包 `archives.local/2026-12-28/ArgusNexus-scan-08fa0f5c-x64.zip`，版本 `0.8.7+1972.g08fa0f5`，16,765,992 字节，SHA-256 `6A6890E26D8ED31D7CBB2C3F14315CCF2809FA533DC70D516989C7660A7FDC08`。解压程序与构建结果 SHA-256 相同，均为 `58E24B4C6ABFE9BD10B147AE6E3E1964E1CE0823CF33DE27D06D75D62F06FA89`。解压版隔离深色 `disk-space` 模拟界面测试通过，未使用个人文件或真实管理员授权。已清理计时用的 163,840 个临时文件。试用包未签名、未安装、未推送。
- 本地代码 `08fa0f5c`。参考 [SpaceKnife 的并行遍历说明](https://github.com/DuskXi/SpaceKnife/blob/main/crates/sk-native/src/hardscan/walk.rs) 和[负载控制](https://github.com/DuskXi/SpaceKnife/blob/main/crates/sk-native/src/hardscan/pace/mod.rs)，在 Nexus 独立实现受限并行预读。普通扫描从逐目录等待改为同级目录最多 4 个额外后台线程提前取数，索引仍按原顺序合并。两种模式均减少父节点和预算的重复查表。没有复制外部代码或新增依赖。
- 对照 `e8d010fd`，Windows x64 Quick 构建，16 个逻辑处理器。固定临时目录和 1 KiB 文件，系统缓存已热，完整普通扫描含后台调度、进度回调、预览和最终汇总。交替各 9 次，以下为耗时中位数。每次核对文件数、逻辑字节和跳过数，两版分配空间一致。
  - 8,192 个存放文件的目录，外加多层分组和空目录，共 65,536 个文件。436.3 ms 降至 257.2 ms，耗时减少 41%。旧版范围 417–480 ms，新版 224–277 ms。
  - 128 个存放文件的目录，共 65,536 个文件。67.5 ms 降至 30.3 ms，耗时减少 55%。旧版范围 57–78 ms，新版 27–41 ms。
  - 一个目录内 32,768 个文件。43.2 ms 和 39.4 ms，波动范围重叠，未确认稳定收益。
- 两种模式共用的索引单独测量。50,000 个目录、1,000,000 个模拟文件，开启预览跟踪，各 12 次，含生成项目和汇总的中位数 541.8 ms 降至 481.1 ms，减少 11%。未测管理员 NTFS 整卷、冷缓存、机械硬盘或与 SpaceKnife 同机对照。
- 预读初版不区分目录层级，多目录约 303 / 251 ms。限制为相邻同级后，深层分支仍会积压上层兄弟目录，加入空目录的两次新旧对照约 469 / 441 和 491 / 475 ms。最终改为处理完一个目录并确认下一项仍同级后再预读。原始对照及临时测量程序归档在 `archives.local/2026-12-28/scan-perf/`。
- Quick 核心空间测试 13 项通过，默认忽略 3 项，另显式运行 `space::tests::generated_tree` 通过。覆盖工作线程令牌、分批交付和退出、硬链接归属、预算边界、取消、临时目录 4,096 个文件的八份预览。定向 Clippy、改动 Rust 文件格式、宿主文档及链接检查通过。已解除开发脚本暂停。

## 2026-12-28 扫描预览路径与确认弹窗

- 代码提交 `ca3e03d5`。扫描中悬停显示当前分块的路径、分配空间与逻辑大小，轻点保留当时的提示，Esc 先关闭已保留的提示。“其他”显示所属目录和合计占用空间。保留长文件名，缺少上级目录的项目先汇总，避免显示错误路径。普通扫描和快速扫描改用居中确认弹窗，保留旧结果、内存选项和独立授权。
- x64 测试版 `0.8.7+1970.gca3e03d` 由 `corepack pnpm exec node scripts/build.mjs --installer --arch x64` 生成。交付文件 `archives.local/2026-12-28/Argus Nexus_0.8.7+1970.gca3e03d_x64-setup.exe`，11,606,744 字节，SHA-256 `171FB4AAC6CB8CEFEB399F22C1F72DB17452855C09E076A30CA4FA5A9E837548`，与 `target/release/bundle/nsis/` 的原件一致。打包输入与发行版 ArgusNexus.exe 哈希相同。PE 架构、导入和版本检查通过，安装包未签名。NSIS 警告 6010 为未引用的 `SkipIfPassive`。
- 核心空间测试 10 项通过、默认忽略 3 项。另显式运行 `space::tests::generated_tree` 通过，在 64 个临时目录的 4,096 个文件上核对八次预览与最终结果。应用库 `space` 筛选 8 项通过。Clippy、目标 Rust 格式、九语 3,182 键、三篇文档和差异空白检查通过。
- 首轮弹窗没有绑定实际焦点，Esc 无法关闭。把焦点绑定至正文后，开发版深浅主题与打包使用的发行版深色主题 `disk-space` 步骤通过。发行版 62 步无失败或等待超时。窗口截图和文字识别核对了悬停位置随预览更新、轻点保留、Esc 收起、深层文件、汇总块、窄窗及弹窗下的原结果。隔离截图归档于 `archives.local/2026-12-28/space-ca3e03d5/`。
- 在 1280 × 850 模拟预览中用 `perf-ab.mjs` 对比上一测试版 `635d9911` 与本版，两对均约 2 FPS。帧间隔 P95 约 555 / 551 ms，最忙 GPU 引擎均约 0.08%，私有内存约 83.7 / 82.9 MiB。两对 CPU 方向不同。此场景只测定时刷新，不代表真实扫描速度或持续移动指针的开销。结果见 `target/native-validation/space-paths-ca3e03d5/summary.json`。
- 未运行安装器，未操作真实管理员授权或个人磁盘，触摸为隔离窗口合成输入。待用户自行安装试用。未推送或发布。

## 2026-12-28 空间树图 x64 测试安装包

- 从本地代码提交 `4f2d9d57` 与文档提交 `635d9911` 构建发行配置 x64 安装包 `target/release/bundle/nsis/Argus Nexus_0.8.7+1968.g635d991_x64-setup.exe`。文件 11,598,864 字节，SHA-256 `220A39DDB02578A278B93BFDF814C98B9A52D27D3DB748470E6EE1DE2CA1C20C`。主程序 ProductVersion 与 FileVersion 都是 `0.8.7+1968.g635d991`。
- 构建脚本的 PE 架构、版本与导入检查通过。Authenticode 状态为 `NotSigned`。NSIS 报告 `SkipIfPassive` 未引用警告，安装包仍成功生成。
- 安装包未在开发机运行或安装，未推送、未发布。请在目标机器安装后测试空间树图的扫描预览和逐层点击。

## 2026-12-28 空间树图分阶段预览与多层浏览

- 本地代码提交 `4f2d9d57`。旧预览先排目录、遇到小项就停止布局，后来的大文件或未保留的目录常被收进一个灰块。新预览保留较大的文件，按目录累计其余实际分配空间。第一份有效预览先铺大块，后续逐层绘制。每个可展开的目录按面积分到绘制名额，避免仅第一个目录细分。
- 参照 [SpaceKnife 的公开树图交互说明](https://github.com/DuskXi/SpaceKnife/blob/main/docs/UI-SPEC.md) 独立实现。目录结果默认开启块内展开，单击选中实际子项，双击目录放大，双击文件进入所在目录并选中。路径相关操作使用实际选中项。保留单层开关、上一级和根目录。未引入外部代码、资源或依赖。
- 逻辑测试 241 项、核心空间测试 9 项、应用库 `space` 筛选 7 项通过。核心默认跳过 3 项，另显式运行 `space::tests::generated_tree` 通过。临时 64 个文件夹、4,096 个文件，核对八份预览的目录数和逻辑字节，末次分配空间与结果一致。Clippy、改动 Rust 文件格式、3 篇文档检查及差异检查通过。
- 开发构建和 Quick 构建成功。首轮窗口截图发现首个目录占尽细分名额，修改后 Quick 深浅主题 `disk-space` 均通过，覆盖 8、128、3,840 文件预览、窄窗、第五层文件选择、双击目录及文件、逐层返回、单层视图与类型筛选。首次浅色截图写入遇到 Windows 错误 1224，读取上轮截图的进程退出后复测通过。模拟预览深色截图按图面宽度四等分，四段有色像素占比 97.7%、97.1%、97.3%、98.9%（RGB 通道极差大于 14），各段均有内部边界。
- Quick 模拟预览 A/B 两对，1280 × 850，结果在 `target/native-validation/space-tree-preview/summary.json`。两侧约 2 FPS，帧间隔 P95 约 551 / 559 ms，私有内存约 81.5 / 83.5 MiB，最忙 GPU 引擎均约 0.08%，每帧 CPU 周期约增加 19.4%。CPU 时间两对方向不一致。新版本夹具也经真实预览汇总，数据用于评估整段模拟预览，不能单独归因于绘图或外推到扫描速度。
- 本地 x64 免安装试用包 `target/ArgusNexus-treemap-4f2d9d57.zip`，16,529,355 字节，SHA-256 `57DAC808D49BC2085DC8AF39E08DF294A5EAF05346E0ED72D3BEED9B43A4BC9B`。包内 EXE 与通过隔离界面验证的程序一致，SHA-256 `1E35B6FF5D3A61CD175BA4A688BEC3060AA895D71284BFBF973B99A3E8D27581`。首次归档使用反斜杠条目，已重新归档为根目录内的程序和中文说明并核验。模拟窗口分阶段截图 `target/treemap-4f2d9d57.png`。未签名，和已安装版本共用账户设置。
- 未扫描个人磁盘，未实测管理员 NTFS 整卷、百万条压力及真实外壳操作。未安装、推送或发布。自动重建暂停已解除。

## 2026-12-28 默认完整扫描与可关闭的内存提醒（已完成）

- 本地代码提交 `f77335fa`。普通扫描、文件夹扫描和 NTFS 快速扫描默认完整统计可访问的文件。确认时可勾选**不再提醒内存风险**，以后通过**恢复扫描提醒**重新开启。**本次限制内存用量**只对本次生效。快速扫描的分区授权保持独立。
- 取消确认保留上次结果，切换至其他设备也会关闭确认，避免在其他性能页启动扫描。同步修正宿主说明中关于隐藏到托盘会取消扫描的过期描述。托盘行为本身未修改。
- x64 Quick 免安装试用包 `target/ArgusNexus-space-scan-f77335fa.zip`，16,506,968 字节，SHA-256 `01ED9B57C6FD2AC249438757CADF9C4E2A6FBE9655E0FD9CB59899C9E6A77181`。包中主程序与通过隔离 UI 验证的 Quick 构建哈希一致，SHA-256 `35D155CE09EA14D0262ED99CD74F669D9804484E709F270A104A858DEE62756E`。附中文说明。未签名，与安装版共用账户设置。
- `cargo test --locked --offline -p argus --lib space -- --nocapture` 7 项通过，含 5 项扫描相关测试。定向 Clippy、改动文件 rustfmt、9 语各 3,182 键、3 篇文档 lint、开发与 Quick 构建、`git diff --check` 通过。首次检查发现的俄文 JSON 逗号和单测排版问题已经修正并复查。
- 隔离 `disk-space` 步骤在开发构建浅色主题和 Quick 深色主题通过。用窗口截图文字及位置检查 650 × 560 确认卡。扫描工作线程仅扫描临时测试目录，界面使用模拟数据。未在真实大卷、管理员授权或耗尽内存条件下测试。未生成新安装器，未安装、推送或发布。

## 2026-12-27 空间分析内存整理、托盘保留与树图浏览优化

- 扫描预览中的目录优先排列，目录块内展开显示直接子项；保留原有双击进入目录方式，并新增可切换的“块内展开”模式。
- 修复关闭到托盘后清空扫描状态的三处生命周期逻辑。扫描结果和进行中的任务在托盘隐藏时保留，返回后可继续查看。
- 扫描完成时对索引节点、名称、子项、排行和扩展名向量释放多余容量。完整交互式索引仍驻留内存；本轮没有用真实个人磁盘进行内存对比，不能保证约 350 MB 降到 100 MB。
- 内存预算达到上限时扫描仍会提前停止。界面和九种语言的提示已明确说明后续文件不在结果中，避免误解为完整结果只是被折叠隐藏。
- 提交 `fc60990c1378d5ed79d63f139a9ab6b06a6284b0`，本地提交，未推送。测试安装包 `target/release/bundle/nsis/Argus Nexus_0.8.7+1957.gfc60990_x64-setup.exe`，11,587,868 字节，SHA-256 `BE4F514C05DD44D33717847655D2ACFF4A298BA0F642F5E54D8B9E4DD993AAEB`，未签名且未安装。
- 验证通过：应用空间单测 4/4，核心空间单测 12 项通过、3 项按环境要求忽略；Clippy `-D warnings`、触及 Rust 文件格式、i18n（9 种语言各 3,176 键）、性能指南 lint、Debug 与 Release 可执行文件的隔离 `disk-space` UI 步骤和 `git diff --check`。
- 发布构建成功，有一条已有 NSIS 未引用 `SkipIfPassive` 函数警告。未扫描 C 盘或个人磁盘，未在开发机安装包。

## 2026-12-27 修复选择文件夹后空间分析空白

- 用户反馈点击空间分析里的“选择文件夹”后主体变为空白。定位到原生文件夹选择期间主窗口可能暂时不可见，`space_tick` 会清掉整个空间分析状态，导致返回时只剩空视图。
- 现在文件夹选择请求仍在等待时保留页面状态；其它窗口隐藏场景仍会清理空间分析状态。
- 基于代码提交 `92f49b9c83705fa6bb1799fb7bbbf2c1f398224f` 生成 x64 未签名安装包：`target/release/bundle/nsis/Argus Nexus_0.8.7+1955.g92f49b9_x64-setup.exe`。
- 文件大小 11,581,848 字节，SHA-256：`4B5F3F90D324200C9C6495545CDAA53C50AF597EC92A85DBD3BA4818763F7ED1`，Authenticode 状态 `NotSigned`。
- 回归单测 1/1、隔离 `disk-space` UI 步骤、定向 Clippy、Rust 格式检查、打包脚本测试 5/5 通过。真实系统文件夹选择器未在开发机操作；待用户安装验证。
- 安装包未在开发机运行或安装，未推送、未发布。NSIS 保留一条未引用 `SkipIfPassive` 函数警告。

## 2026-12-27 空间分析文件类型筛选与树图高亮

- 文件类型页可选扩展名，切换到大文件视图并筛选已扫描结果中最大的 1,000 个文件；矩形树图保留其余排行文件为灰色参照区。
- 筛选范围在界面中明确标出，支持清除；切换到目录或类型页会清除筛选。无扩展名沿用索引分类规则，无法还原具体扩展名的聚合“其他”项不可选。
- 结果仍仅保存在本次运行内存中。未复用 SpaceKnife 代码或资源，不需新增第三方声明。
- 验证：扩展名匹配单测 1/1；`cargo build --locked --offline -p argus --bin argus`、定向 Clippy（`-D warnings`）、格式检查、i18n（9 语各 3,175 键）、文档 lint 均通过。隔离 `disk-space` 步骤在简体中文、英文、德文、深色和浅色主题通过，类型筛选 9/9 模拟文件的状态断言通过，并目视核对截图。
- 功能代码已由 `21b48673` 本地提交，未推送。Quick 免安装测试包 `target/ArgusNexus-space-filter-test-21b48673.zip`，SHA-256 `A9DCA2B4D93F689A44ED1C16C279D0301A4049543CE03197DAD6C294CAC5EEA5`；包内 EXE SHA-256 `78DF7F25C73249CDFF2D850DD124FB30F9A5EBFA6884106DBD1B9D89A1C0DE6F`。打包 EXE 的隔离 `disk-space` 步骤通过。测试包未签名、未安装，沿用当前账户数据与设置目录。未运行真实磁盘扫描。

## 2026-12-27 磁盘空间实时预览

- 已完成实时嵌套方块预览。预览只聚合扫描线程已经收到的目录项，有界保存，普通扫描与快速扫描共用同一实现。
- 已取消切页和最小化造成的自动暂停。手动暂停继续可用，托盘隐藏仍会取消任务。
- 隔离 UI 测试覆盖小量与大量模拟目录，并验证深浅主题。预览聚合两项单元测试通过，空间核心测试 12/12（3 忽略）、应用空间测试 4/4、Clippy、i18n 与文档 lint 通过。
- 两组模拟 A/B 显示每帧 CPU 周期约增加 29%、私有内存约增加 1.3%；呈现约 2 FPS，帧 P95 基本持平。环境负载偏高，因此不采用 CPU ms/s 差值作为稳定结论。
- 已核对 SpaceKnife 作者列出的筛选/类别高亮、其他图布局与快照比较。最适合后续基于 Nexus 现有索引独立实现的是筛选与类别高亮；快照比较涉及持久化扫描结果，本轮保留现有仅驻内存设计。没有复制代码或资源。
- 本次改动已由 `90362cf7` 本地提交，未推送。Quick 免安装测试包为 `target/ArgusNexus-space-preview-test-90362cf7.zip`，归档 SHA-256 `CABAF13DE9C0F9571E57D88C9367B964EE59DC65153471661AD37AEF0AD10E69`。打包后的 exe 通过深浅主题 `disk-space` 隔离 UI 步骤。未安装，也没有扫描真实磁盘。

## 2026-12-26 隔离特权服务验收（通过，部分覆盖仍保留）

- Actions run `51955552310` 基于 `23cec9b62ebb832efda812b1a994ef6624063c8d`，包构建、管理员特权场景、注册实机测试和 coverage 汇总全部成功。仅操作 `worlt/argus-nexus` 自有仓库及一次性 runner，没有向上游推送。
- 管理员隔离验收覆盖服务安装、更新、注入 SCM 禁用造成的更新失败、服务映像哈希和文件身份回滚、服务恢复、授权记录丢失后的 repair、IFEO 外部值冲突保护、IFEO 恢复被 ACL 拒绝后的故障留档与重试、另一账户仍引用时保留服务、释放最后引用后删除服务。
- 受限子令牌下的数据清理通过，Nexus 本地及漫游数据清理完成，联接点已移除且外部目标保留。临时标准账户的计划任务撤销测试通过，账户已删除。其余实际执行的注册实机测试组均通过。
- 同次 live-tests 的 `space::tests::lab_fast_volume` 跳过，因为该 workflow 没有创建独立 VHDX。独立 VHDX 测试已由 run `51953882624` 完成并通过。
- 本机 `cargo test --locked --offline -p argus-service` 通过，311 passed、25 ignored、0 failed。旧终端初始缺少 Rust PATH，按全局环境记录点源 `C:/Users/worlt/.config/dev-environment/Use-ArgusBuildEnvironment.ps1` 后运行成功。
- Actions coverage 保持 `fullTaskAccepted=false`。跨账户管理员任务授权/撤销、多副本撤销、交互式拆分令牌、部分安装失败场景和 PawnIO 硬件冲突仍未完整验收。外接功耗设备未提供，无法完成整机或扫描阶段功率实测。
- 报告制品下载在被忽略的 `target/task-1-21-51955552310-artifacts/`，不纳入 Git。

## 2026-12-26 本机普通权限补充核验

- 测试在 Medium 完整性级别运行，Administrators 组为 deny-only。应用层普通空间任务测试 4/4，核心空间测试 10 项通过、3 项忽略。核心扫描的 `generated_tree` 显式运行 4 次，每次对 4,096 文件、64 子目录扫描三轮，12 轮为 3.68–6.82 ms，逻辑空间 4,194,304 字节、分配空间 16,777,216 字节。临时测试树由用例清理。
- 百万条合成索引基准通过：382.587 ms，节点、名称与子项数组 62,720,260 字节，私有内存增量 62,898,176 字节，进程峰值工作集 110,968,832 字节。它没有扫描百万个真实文件，也没有覆盖实体树扫描的内存峰值。
- 百万实体空文件普通权限扫描通过：在 `target/` 临时创建 1,000,000 个空文件、1,041 个目录，分布于 1,024 个末级目录。创建耗时 58.064 秒，扫描耗时 590.920 ms；扫描前后私有内存增加 54,431,744 字节，测试进程峰值工作集 101,359,616 字节（包含建树阶段）。测试总计 146.11 秒并自动清理，临时 harness 已移除。该结果是普通目录枚举数据，不代表 NTFS 快速扫描的性能或内存。
- CPU 功耗传感器单元测试 28 项通过、1 项忽略；服务侧 CPU 传感器测试 35 项通过、2 项忽略。`disk-space` UI 步骤通过，10 秒，使用虚构目录与隔离模拟数据。
- 通过普通权限读取 Windows RAPL `\Energy Meter(*)\Power`。10 个一秒样本中 CPU 封装估算为 6.61–23.04 W，平均 14.50 W。该值是软件参考且未精确对齐到扫描区间，不是整机功耗。
- 管理员隔离环境、NTFS 元数据扫描与授权回收、外部功耗计仍未验证。百万实体文件树现有数据仅覆盖普通权限扫描与该进程的峰值工作集，不构成其他扫描模式的性能结论。保留原有限制。

## 2026-12-26 原生磁盘空间分析

- 功能实现提交为 `60081ad4`。扫描引擎位于 `crates/argus-core/src/space.rs`、`crates/argus-core/src/space/` 和 `src-gpui/src/space_scan.rs`，页面位于 `src-gpui/src/frontend/pages/performance/space/`。应用通过普通目录枚举执行普通扫描，通过短期本地管道和特权服务执行 NTFS 快速扫描。
- 快速扫描只读取 NTFS 文件布局元数据。授权按账户 SID、卷 GUID 和文件系统序列号绑定，支持长期授权、逐盘撤销和仅本次授权。没有服务或不支持快速扫描时保留普通扫描入口。
- 页面支持容量概览、矩形树图、目录排行、大文件排行、文件类型统计、双击进入、路径导航、暂停继续取消、打开文件位置、复制路径和占用进程查询。离开空间分析页、切换页面或最小化时暂停，关闭到托盘时取消任务并释放索引。结果不写历史、快照、诊断日志或自动化接口。
- 本轮代码修正由 `b33e7375` 提交，让普通磁盘概览和详情页不再调用空间分析初始化，并在偏好切换离开空间页时主动暂停扫描。这样保留了页面生命周期语义，未引入常驻线程或自动扫描。
- 验证通过：`cargo check --locked --offline -p argus --bin argus`，定向 Clippy，`argus-view-logic` 237 项，`argus` 空间扫描相关 2 项，`node scripts/ui-steps.mjs disk-space`，`corepack pnpm docs:lint` 和 `git diff --check`。
- Release 产物已重新核对。主程序 40,558,080 字节，SHA-256 为 `566faf461e4d72dc3eec80a4c5ba9908616a1ec0c87465ae8de69427488ef493`。安装包 11,563,590 字节，SHA-256 为 `b3c05efa1b59e75bfc982e88fad3ae6953bd8776b4feb687525402f1059e245a`。基线分别为 40,303,104 字节和 11,484,222 字节。
- 性能记录：`space-final-fluid2` CPU 约 +8.9%，界面线程约 +16.6%，私有内存约 +0.7%。`space-final-lifecycle` 隐藏阶段 CPU 为 0，隐藏私有内存约高出 4.8 MiB。恢复阶段差异方向不完全一致，当前不把这组结果写成整体性能回归已解决。
- 未覆盖真实管理员隔离环境的 NTFS 快速扫描、真实个人磁盘、特权服务安装与启动、实际功耗和百万级文件的峰值内存。安装包只完成构建，没有在开发机运行。代码和文档均已本地提交，暂不推送。

## 2026-12-23 官网文档品牌名称核查与修复

- 中文、英文官网文档和官网源码已按品牌边界核对。当前产品介绍、操作说明与演示文案使用 Argus Nexus；Argus 上游项目、历史版本、旧数据来源、原版发布记录和技术标识保留原名。
- 隐私政策中指代当前应用的旧称已修正。七种网站语言词典键数均为 664，键集合一致，并保留上游历史发布标签 “Argus Releases”。
- 官网翻译兼容新旧品牌词典键，回归测试覆盖 Argus v0.8.0 等历史名称，防止历史引用被改写。
- 验证通过：文档 lint 检查 1,787 个引用；官网构建生成 577 条路由；官网检查 19 项测试、313 个 HTML 页面及 32,549 个内部链接和锚点均通过。
- `website/upstream/v0.8.0/` 未修改。已本地提交，未推送或部署。

## 2026-12-23 Nexus README、指南与官网截图统一（已推送并部署）

- 已从当前 Nexus 构建和隔离模拟数据生成 README 中英文浅色、深色图共 4 张，以及使用指南简体中文、英文各 9 页的浅色和深色截图共 36 张。进程截图显示 Nexus 图标与名称；英文截图步骤会检查 Microsoft Edge 选中状态。
- README 托盘图、指南图片引用及截图生成说明已更新。原版 Argus README 的四张基线截图按 Git blob 哈希原样保存在 `docs/images/upstream/v0.8.0/`，九份 v0.8.0 原版 README 指向该目录；网站上游快照未动。
- 本地验证：Node 测试 298/298，文档 lint 通过，官网构建 577 条路由，Vercel 静态检查 17 项通过并覆盖 313 个 HTML 页面与 32,541 个链接、锚点。提交 `8862c302` 已推送，Vercel 状态 success；线上中英文指南全部 40 张图片逐字节匹配本地文件。

## 2026-12-22 文件占用功能说明与 Nexus 官网更新（已部署）

- README 九种语言和中英文使用指南已区分 Argus 原版已有的拖放查询，与 Nexus 新增的页面栏入口、Ctrl+L、路径输入和批量结束。路径输入格式已用表格归纳。官网首页以可交互功能模块展示路径输入，不使用功能截图；README 截图注明使用隔离测试与模拟数据。
- 版本说明模板及 v0.8.1、v0.8.2、v0.8.6 已发布说明现使用 GitHub 实际附件名。v0.8.6 说明功能继承关系；没有移动标签或替换安装包。
- `pnpm docs:lint` 通过，网站静态检查覆盖 313 个 HTML 页面与 32,541 个内部链接和锚点，17 项网站测试通过，`pnpm test` 294/294 通过。
- 提交 `ea3d73eb` 的 GitHub Vercel 状态为 success。README 指向的 `https://argus-nexus-silk.vercel.app/` 返回 HTTP 200，线上首页含 Ctrl+L 与路径输入内容。
- Cloudflare 工作流 run `51098746338` 因 `NEXUS_WEBSITE_ENABLED` 未开启而跳过。检查发现其固定配置目标为 `argustask.com`、`dl.argustask.com` 等上游域名，且仓库没有 Cloudflare API Token 和账户 ID。该门禁不应为 Nexus 官网开启。已通过 Vercel 项目完成 Nexus 网站更新，未改动 Cloudflare 配置。
- 线上 HTTP/HTML 与 Vercel 状态已核实；本机无头浏览器未能启动，未取得截图级目视证据。

## 2026-12-22 GitHub Release 更新清单修复（已完成）

- GitHub 上传会把安装包名中的空格规范为点号。v0.8.1、v0.8.2、v0.8.6 的 `latest.json` 与 `beta.json` 原先仍用 `%20`，造成更新下载 404。已原地更新这 6 个清单资产，保留安装包、更新说明、签名和已发布标签；v0.8.6 继续为 Latest。
- 用户当前使用的 v0.8.5 客户端通过 `releases/latest/download/latest.json` 取清单。修复 v0.8.6 latest 清单后，该客户端的更新入口可直接使用，无需重做 v0.8.5 安装包。
- 12 个清单平台条目与 Release API 中的真实资产名一致；6 个 x64/ARM64 安装器链接均返回 HTTP 200。重新下载六份清单后，SHA-256 与上传文件一致；latest 与 beta 入口均返回修正后的 v0.8.6 清单。
- 原始清单备份在工作区外层 `archives.local/2026-12-22/release-manifests-original/`。发布脚本变更提交为 `8155a129`；Node 测试 294/294、更新器 Rust 测试 31/31 通过。临时克隆中的 v0.8.7 发布流程与清单核验通过，推送被无效地址挡住；真实仓库没有创建 v0.8.7 标签。

## 2026-12-22 0.8.5 测试版 扩展解除文件占用路径写法

- 已补充常见引用符、文件 URL、环境变量及重复反斜杠支持。
- 路径定向测试 4/4、`argus` 库测试 512 项通过且 10 项忽略；Clippy、格式、文档、15 项 verify 脚本和版本核验通过。
- x64 安装包 `target/release/bundle/nsis/Argus Nexus_0.8.5_x64-setup.exe`，11,481,125 字节，SHA-256 `aedcc96fbd7cbb8585a4c68b4b8a2f8f6237e56355bb6e2c6587513152ff911b`。NSIS 有 `SkipIfPassive` 未引用警告，构建成功。标签 `v0.8.5` 未推送。

## 2026-12-22 0.8.4 测试版：解除文件占用（已提交，待用户安装实测）

- “解除文件占用”对话框新增路径输入框：可粘贴资源管理器“复制为路径”的带引号路径，也接受正斜杠；空路径和相对路径给出提示。
- 结果中有两个以上可结束的进程时显示“全部结束”，确认后结束并重新检查。服务、系统关键进程、桌面资源管理器、启动时间未知的进程和 Argus 自身不在范围内，界面会说明。
- 页面栏新增锁形按钮，快捷键 Ctrl+L；窗口变窄进入紧凑级别后，按钮收进“更多操作”菜单（菜单一直有该项）。9 种语言、用户指南与术语表同步。
- 验证：fmt、clippy 无警告；argus 510 项通过；i18n 3122 键；`nav-icons`、`file-lock-unlock` 窗口步骤通过；verify 15 项、docs lint 通过。未推送。
- 安装包 `target/release/bundle/nsis/Argus Nexus_0.8.4_x64-setup.exe`，SHA-256 `529089c8dc4515e355061c902385ebaec0086c725a1160c5c514c7f9eeb872c7`。

## 2026-12-22 0.8.3 测试版安装包：托盘卡片与特权服务随程序退出（用户实测通过，已提交）

- 托盘模式触摸任务栏或桌面监控时，卡片等待重建窗口的第一份采样后再打开；指针已离开则不打开。等待期间不收回托盘。
- 特权服务改为随 Argus 运行：安装或更新时授权账户获得启动和停止权限，服务改为手动启动。Argus 启动时无 UAC 启动服务，退出时停止服务。服务不再随 Windows 开机启动。卸载提示文本（9 种语言）同步修改。
- 安装包 `target/release/bundle/nsis/Argus Nexus_0.8.3_x64-setup.exe`，SHA-256 `6ee468b9f78fa174fe7f088ed67a4e5d3693964b1c04cda042c49227830cac67`。
- 验证：fmt、clippy 无警告；argus 507、argus-service 306、argus-view-logic 235 项测试通过；i18n 通过；Release 托盘重建 4 轮通过。
- 用户实测通过：托盘卡片正常，完全退出后特权服务消失。未推送。

# Argus Nexus 当前状态

## 2026-12-21 官网中英双语文档状态

官网文档已加入简体中文和英文两套路由。64 篇英文稿与中文来源一一对应，接入 `/en/docs/` 和 `/en/docs/dev/`，并分别生成搜索索引、侧栏导航、sitemap、Markdown 副本和机器可读文档。英文内容明确标为翻译草稿，因为它没有按历史稳定版本维护。中文索引和网站开发说明已同步更新。

英文文档已补入 Nexus 极轻量后台模式，纠正用户数据目录、下载入口、AI 配置中的 Nexus 程序路径与 MCP 名称，并清理部分错误的旧官网及上游发布服务信息。英文稿仍按翻译草稿维护，个别上游术语和历史功能说明后续需随产品迭代复核。

本地构建通过，生成 577 条静态路由。`website check:vercel` 通过，17 项测试通过，静态校验覆盖 313 个 HTML 页面与 32,353 个内部链接和锚点。中文文档检查覆盖 1,778 个引用，168 个 Markdown 文件的格式检查无问题。提交 `8656a7c5` 已推送，GitHub 的 Vercel 状态为 success。线上简中/英文稳定与开发文档、英文 AI 配置页、两份 64 篇英文搜索索引、英文全文输出及 sitemap 均返回 HTTP 200，AI 页确认显示 `ArgusNexus.exe` 与 `argus-nexus`。Chrome 和 Edge 独立无头检查都在启动时退出，未取得截图。构建时 GitHub Release 请求失败，使用已校验的 v0.8.1 本地发行元数据回退。

## 2026-12-20 回退更新日志分叉布局（本地完成，待部署）

- 用户认为分叉方案和后续版本导航卡都不好看，要求回退到分叉之前。已按历史提交 `6387b3e1` 恢复普通版本时间线布局，仅保留当前已修复的简体中文来源说明。
- 已移除分叉导航、分支轨道、来源徽标版导航和左侧卡片化占位。更新日志恢复为原来的版本索引、时间线正文和 Nexus 最新版本高亮。
- `check:vercel` 通过，14 项测试、185 个 HTML 页面和 18,007 个内部链接/锚点通过。`build:vercel` 成功生成 318 页，差异空白检查通过。
- 本地改动尚未提交和部署。构建期间 GitHub Release 文件请求失败，使用仓库内归档元数据。浏览器无头进程仍无法启动，未进行截图目视验收。

## 2026-12-20 更新日志整页样式优化（已部署）

- 根据用户截图把左侧版本区域恢复为完整导航卡。版本、来源和日期横向排布，当前版本有完整选中背景，左侧不再只占半栏而留下大片空白。
- 同步优化更新日志页首事实信息、来源说明、正文版本标题、内容间距和窄屏导航。保留已确认的单列版本方案，不恢复分叉图。
- `check:vercel` 通过：14 项测试、185 个静态页面和 18,007 个内部链接/锚点通过检查。提交 `abd5b124` 已推送到 `main`，Vercel 线上简中、英文和繁中更新日志均返回 200，并已确认新导航结构生效。
- 本机无头浏览器仍启动即退出，因此没有新增截图级目视证据。线上 HTML 和静态结构已核验，生产构建继续按仓库既有逻辑处理 GitHub Release 连接失败时的归档回退。

## 2026-12-20 更新日志放弃分叉图并改为版本清单（本地完成）

- 按用户反馈移除分支轨道、连接线和动态轨迹装饰。Argus 与 Nexus 更新记录合并成单列版本列表，按语义版本号从新到旧排列，每项标出来源；Nexus 最新版继续醒目显示。页首说明 Nexus 基于 Argus `v0.8.0`。
- 修复 `Changelog.tsx` 中的简体中文文案，补齐 Nexus 历史版本的来源徽标。导航保留当前阅读位置高亮与锚点跳转，窄屏使用横向版本条。
- `corepack pnpm --dir website run check:vercel` 通过，TypeScript 无错误，14 项测试全通过，静态检查覆盖 185 个 HTML 文件和 18,007 个内部链接/锚点。`build:vercel` 成功生成 318 页，`git diff --check` 通过。
- 浏览器截图未完成。项目无头 Chrome 一启动就退出；CDP 探测发现 113 个常规 Chrome 进程，因此没有触碰现有浏览器。本次未声称完成桌面或窄屏目视检查。
- GitHub Release 资产请求失败，构建使用仓库归档元数据。改动尚未提交或部署，生产站点仍是上一版分叉布局。

## 2026-12-20 更新日志分叉导航重做

- 按用户反馈废弃上一版双栏弯折布局。参考 GitHub Network Graph 把分支历史放在独立轨道中的表达方式，重排现有版本索引：Argus 主线节点移到左侧轨道外缘，Nexus 轨道在右侧从 `v0.8.0` 接出，连接线只走轨道间留白；Nexus 当前版继续高亮。
- 修正分支节点 CSS 选择器，Argus 颜色规则只匹配主线直接子项；移动端恢复为可横向滚动的版本条，并清除桌面轨道宽度约束。
- `build:vercel` 生成 318 页；`check:vercel` 14 项测试通过，静态检查覆盖 185 个 HTML 文件和 18,007 个内部链接/锚点。`git diff --check` 通过。
- 提交 `c6eef88d` 已推送到 `main`，Vercel 部署检查成功。生产简中、英文、繁中更新日志均返回 200；HTML 包含新分叉节点，生产 CSS 含轨道、分叉连接、颜色隔离和窄屏重置规则。
- Chrome 无头检查器仍在启动后立即退出，桌面和窄屏截图未能取得。因此本次完成构建和线上资源核验，但没有声称完成实际像素级目视验收。

## 2026-12-20 更新日志导航双轨分叉图

- 根据用户截图重做版本导航。Argus 主线穿过 v0.8.0 后继续向下，Nexus 独立放在右侧轨道，以弯折线从 v0.8.0 接出，避免继续呈现为主线下方缩进条目。
- `build:vercel` 通过并生成 318 页；`check:vercel` 的 14 项测试通过，静态校验覆盖 185 个 HTML 页面和 18,007 个内部链接/锚点。构建 CSS 含分叉轨道和连接器，旧分组卡不存在。
- 提交 `6daf97f8` 已推送且 Vercel 检查成功。线上简中、英文、繁中页面返回 200，生产 HTML 和 CSS 均包含双轨分叉结构与弯折连接线。
- Chrome/Edge 无头启动失败，截图未生成，实际像素级视觉仍未人工核验。构建读取 GitHub Release 资产失败，使用仓库回退元数据。

## 2026-12-20 更新日志 Git 式分叉效果

- 更新日志现按原版版本线呈现，在 Argus `v0.8.0` 节点嵌入 Nexus 支线；版本导航目录也在同一节点嵌套分叉。Nexus `v0.8.1` 仍突出显示。
- `website build:vercel` 通过并生成 318 页；`website check:vercel` 通过（14 项测试、185 个 HTML 文件、17,953 个内部链接/锚点）；`git diff --check` 通过。
- 本机 Chrome 和 Edge 均无法启动项目无头检查器，因此未能取得视觉截图。临时预览 `4388` 已关闭。
- 提交 `ebdfb40e` 已推送，GitHub 中该提交的 Vercel 检查成功。线上简中、英文、繁中更新日志返回 200，HTML 含分叉轨道与嵌套导航且不含旧并列卡片，新 CSS 资源已包含分叉样式。
- 浏览器自动检查器在 Chrome 和 Edge 上启动即退出，因此没有截图，窄屏视觉效果尚未人工目视核验。构建期间 GitHub Release 文件请求失败，本机构建使用仓库内回退元数据。

## 2026-12-20 更新日志分叉布局修复

- 更新日志按 Argus `v0.8.0` 基线分叉为 Argus 原版主线与 Argus Nexus 支线，分支内按版本号由新到旧排列，突出 Nexus `v0.8.1`。
- 修复中文来源说明乱码，给分支版本使用唯一锚点，并更新首页、下载页中的版本跳转。桌面版版本目录独立滚动，窄屏保留横向滚动。
- 提交 `41109c56` 已推送到 `main`，GitHub Vercel 状态为 success。构建和 `check:vercel` 通过，覆盖 185 个 HTML 文件、17,953 个内部链接和锚点，14 项网站测试通过。
- 无头浏览器启动失败，没能获取视觉截图；当前环境直连线上站点失败。GitHub API 403，构建以仓库归档作离线数据回退。
- 用户要求释放预览服务，Argus 的 `4321` 与本轮临时 `4388` 端口均已关闭并确认空闲。

## 2026-12-20 官网更新日志分支与隐私政策

- 更新日志按发布时间显示 Nexus 与 Argus 原版两条历史来源，Nexus 最新版采用强调卡片；保留已归档历史并支持构建时同步 GitHub Releases 中英文正文。
- 隐私策略已移除过期的 Cloudflare 托管与原版反馈信息，更新为 Vercel、Nexus GitHub 更新线路和 Nexus 安全反馈入口，七种网站语言同步完成。
- 新增更新正文解析测试。`website check:vercel` 14 项通过、静态构建生成 318 页、`docs:lint` 通过。
- 本机 GitHub API 匿名额度耗尽，因此本地构建使用仓库中的旧版历史回退；动态更新需在额度可用的部署环境复验。无头 Edge 自动检查仍启动即退出，未取得截图。
- 原先待推送的改动已随提交 `41109c56` 推送；Vercel 状态已成功。线上画面人工复核仍受当前环境无法连接公开站点及无头浏览器启动失败影响。

## 2026-12-20 官网内容与稳定文档复核

- 修复面向用户的原版官网/QQ/Telegram 入口、旧应用数据目录、原版简称与下载渠道文案；安装、快速入门、历史、更新和设置指南现按 Nexus 身份说明。
- 对照文档将 Argus 0.3.4 测量标为上游时期历史基线。官网首页的历史图表、多语言标题、摘要与图例均注明旧版本；曲线比较说明使用演示负载。
- 官网稳定文档默认从 `v0.8.1` 标签生成，开发文档读取工作区。网站开发说明现区分构建与部署检查，并标出尚沿用上游域名的 Cloudflare 配置不可用于 Nexus 生产部署。
- 最新构建、`website check`、`check:vercel`、`docs:lint` 与差异空白检查通过；静态检查为 185 个 HTML 页面、17,971 个内部链接与锚点，语言和下载测试 13 项通过。九种语言的首页、下载、更新日志和隐私页，以及文档和机器可读接口均从本地预览返回 HTTP 200。
- Release 版本为 `v0.8.1`。本次构建因本机连接 GitHub 超时使用仓库内回退元数据，`fallback=true`；四个文件的尺寸与 SHA-256 元数据通过本地结构检查，但公开文件本体未能下载并重算哈希。
- 无头浏览器检查器启动后立即退出，视觉截图未生成。预览服务运行于 `http://localhost:4321/`。未部署、推送或提交。

## 2026-12-20 官网直链发布校验与本地预览

- 官网构建现按 Argus Nexus GitHub Releases 资产生成下载元数据；本地校验不再要求镜像目录中的 `downloads/_redirects` 或复制的安装包，继续检查 GitHub 直链、文件大小、SHA-256 与更新清单签名字段。
- 修正离线回退元数据，使其也进入同一套直链校验；`check:vercel` 改为复用当前 Nexus 静态站校验，避免继续按旧的占位预览站规则断言。
- `corepack pnpm --dir website build`、`corepack pnpm --dir website check`、`corepack pnpm --dir website check:vercel` 均通过。网站检查覆盖 185 个 HTML 文件、18,009 个内部链接与锚点；本地语言和下载测试共 13 项通过。
- 已运行的 `http://localhost:4321/` 预览仍可访问。首页、下载页、开发版启动文档均返回 HTTP 200，首页包含极轻量模式说明。
- 项目无头 Chrome 与 Edge 检查器启动后立即退出，未生成视觉截图；未部署、未推送。公共 Release 文件的实际下载字节未在本轮逐个重新验哈希，构建读取了发布清单中的哈希并验证其格式与通道元数据。

## 2026-12-20 v0.8.1 发布检查与跨平台 Clippy 修复

- 完成对首发 CI 失败的全量复核。首次失败是 Windows runner 临时文件锁测试超时，重跑后该测试通过。随后 macOS 目标 Clippy 揭示 `OwnedDirectory.marker` 在非 Windows 目标上只用于持有文件锁、因而触发 dead-code 警告。
- 已将 `crates/argus-core/src/history/directory.rs` 的字段改为 `_marker`，Windows 原始句柄实现同步使用该字段，文件锁生命周期保持不变。
- 修复已提交至本地 `main` 与 `v0.8.1`，提交为 `350478e3`。修复后本机 Windows 全量 Rust workspace 测试、Clippy、格式、Biome、文档、国际化、292 项 Node 测试、第三方声明与发布校验通过。GitHub 重跑通过 Script tests、rustfmt、常规 Clippy、workspace tests 与 ARM64 Clippy，macOS 目标 Clippy 的字段告警已修正。
- 本机尝试安装 `aarch64-apple-darwin` Rust 标准库时下载长时间无进展，已停止安装；没有修改全局工具链配置。待原子推送 `main` 与 `v0.8.1` 后，由 CI 再确认 macOS Clippy 并继续监控正式构建、签名和 Release 资产。

## 2026-12-19 v0.8.1 推送状态

- `main` 与带签名更新说明的 `v0.8.1` 标签已原子推送。功能提交为 `3ede9eae`，版本提交为 `593431f6`。
- GitHub Actions Release run `50488836511` 当前运行中，待核对双架构构建、签名、Release 资产与最终结论。
- 发布前文档、提交、版本号、九语日志和密钥校验均通过。完整自动化验证摘要见本文件上方交接说明；初次并行 Rust 服务测试失败后已分别复测及串行 workspace 重跑通过。

## 2026-12-19 README 内存对比与 v0.8.1 发布准备

- README 中英文入口已分别整理为 Nexus 项目介绍；两张任务管理器原始截图已加入 `docs/images/nexus/`。本次单机测量显示两项进程合计由普通模式 101.9 MB 降至极轻量模式 12.5 MB，约减少 87.7%，文档注明设备差异。
- 原英文 Argus README 已作为上游资料保存在 `readme/README.argus-v0.8.0.en.md`，Nexus 英文页面为 `readme/README-Nexus-en.md`。保留 `readme/README.en.md` 上游兼容内容，避免破坏网站英文功能卡片与自动测试。
- 已起草并补齐九语 `0.8.1` 更新日志，包含双签名更新、导入、历史快照、首次特权服务启动修复、单机性能数据和升级提示。标签仍需版本 bump 工具生成，并通过正式 verify。
- README/文档链接检查、Biomе、国际化键检查、Node 292 项、Clippy 全工作区通过。Rust 全工作区测试使用串行执行通过；首次并行执行的两项服务时序测试单独重跑通过，发布日志加入后更新日志一致性测试通过。
- 只读独立审查未发现明确中高风险阻断。审查未覆盖 VM 安装验收和远端 Secrets 实际内容。

## 2026-12-19 最新本地 x64 Release 预览包（供极轻量模式内存对比截图）

- 基于当前完整工作区源码（含特权服务自动拉起与免安装授权过时检测 v2、纯 GitHub Releases 更新渠道与双公钥配置、Nexus 新版更新日志弹窗重开及极轻量模式入口），本地构建最新 x64 Release 优化版与 NSIS 安装包，输出至新目录 `target/ArgusNexus-x64-release-preview-20261219/`（附 `SHA256SUMS.txt`，未覆盖历史候选包）：
  - 免安装版 `ArgusNexus.exe`：40,192,000 字节，SHA-256 `B7A59C6C93FEB7C9566C9C3B4C70DAE5B0FAE4686FED43DF42C31DDF423A6DA7`（与 `target/release/ArgusNexus.exe`、`target/release/argus.exe` 完全一致）。
  - 安装版 `Argus Nexus_0.8.0+1859.ge2c2ac9_x64-setup.exe`：11,452,478 字节，SHA-256 `F2B2A9E6C910C610484D76FBB5908DAA9F874FC3F08FC9DA24E75330C89C6DE4`（NSIS 仅有既有 `SkipIfPassive` 未引用警告，打包成功）。
  - PE `ProductName` / `FileDescription` 均为 `Argus Nexus`，版本 `0.8.0+1859.ge2c2ac9`（本地未签名预览构建，非正式 Release）。
- 本轮实际验证：
  - 隔离 Release UI 探针 `ultra-lightweight-tray`（8s，1 通过、0 失败）与 `about-links`（11s，1 通过、0 失败，验证左下角版本徽标可打开 `whatsnew` 更新日志弹窗）全部通过。
  - 同步修复了 `nexus/HANDOFF.md`、`nexus/STATUS.md`、`nexus/UPDATE-GATE.md`、`tasks/todo.md` 的 10 处旧 markdownlint 排版问题，`corepack pnpm docs:lint` 与 `node scripts/notices.mjs --check` 均通过。
- 剩余事项：用户已在 GitHub 网页填好 3 个签名 Secrets 与 `NEXUS_DISTRIBUTION_ENABLED=true`，当前待用户使用本轮免安装版实测并截取普通模式与极轻量模式内存对比图；未运行安装包、未提交、未推送、未发正式 Release。

## 2026-12-19 启用纯 GitHub Releases + 免费代理更新渠道、生成双签名密钥并重开 Nexus 更新日志

- 按用户选定的 **纯 GitHub Releases + 免费代理（零服务器成本）** 方案，打通 Argus Nexus 独立应用内更新链路（指向 `https://github.com/worlt/argus-nexus`），并在本地离线生成双签名密钥（Ed25519 minisign + ML-DSA-65 后量子），同时为 Nexus 自有新版本（`>= 0.8.1`）重新打开软件内的更新日志弹窗。
- 密钥与签名工具：
  - `tools/update-signer/src/main.rs`：新增 `minisign-keygen <secret key file>` 子命令（读取 `ARGUS_SIGNING_PRIVATE_KEY_PASSWORD`，输出加密 minisign 私钥与 base64 公钥）及单测 `minisign_keygen_generates_a_verifiable_encrypted_keypair`。
  - 本地离线生成双私钥并保存在仓库外 `C:\D\A_code\Argus Nexus\archives.local\nexus-release-keys\`（不会进入 Git 仓库），内含 `nexus-minisign.secret.b64.txt`、`nexus-minisign.password.txt`、`nexus-ml-dsa-65.secret.txt`、`public-keys.json` 及中文操作说明 `GITHUB-SECRETS-README.txt`。
  - 公钥写入 `resources/nexus-update.json`（minisign 公钥指纹 `CAA09BBFEF003E66`、ML-DSA-65 密钥 ID `c6c1b05fee72b9dd`、`pqRequired: true`），已通过 `argus-update-signer` + `node scripts/release.mjs check-signature` 完成签名与双验签闭环实测。
- 更新源、分发能力与公开链接：
  - `resources/nexus-public-links.json`：补齐 `download`、`releaseTagBase`（`https://github.com/worlt/argus-nexus/releases/tag`）、`latestRelease`、`releases`，保持 `repository = https://github.com/worlt/argus-nexus`，不接入任何上游主页/社区渠道。
  - `crates/argus-app/src/public_links.rs` 与 `crates/argus-app/src/commands.rs`：`release_page` 针对 `.../releases/tag` 自动补齐 `v` 前缀（匹配 GitHub 标签 `v0.8.1`），并更新单测。
  - `crates/argus-app/src/config.rs`：新增 `Distribution::Configured`，在活动身份为 `ActiveIdentitySource::Nexus` 时返回 `Configured`（`UpstreamManifest` 保持 `Unconfigured`）。
  - `src-gpui/src/updater.rs`：将 `ReleaseProduct.mirror` 改为 `Option<OfficialMirror>`，Nexus 指向 `https://github.com/worlt/argus-nexus`、无自建镜像服务器（`mirror: None`，跳过 `ReleaseSource::Official`，自动走 GitHub 直连与免费代理兜底）、安装包前缀 `"Argus Nexus"`（URL 空格编码为 `%20`）；隔离测试身份（`test_mode`）继续保持更新禁用，避免自动 UI 测试联网。同步更新 `update_signature.rs`、`update_transport.rs`、`updater/gate_tests.rs`、`updater/observation.rs`、`crates/argus-app/tests/g6_history_evidence.rs`、`scripts/tests/g6-evidence.test.mjs` 与探针步骤 `update-gate-observation.json`、`settings-unread-observation.json`。
- 重开 Nexus 自有更新日志弹窗：
  - `src-gpui/src/frontend/welcome.rs`：以 `NEXUS_FIRST_CHANGELOG_VERSION = (0, 8, 1)` 过滤，继续隐藏上游 `<= 0.8.0` 条目，未来 Nexus 自有版本（`>= 0.8.1`）自动展示；恢复 `--updated` 启动后的更新日志弹窗/提示。
  - `src-gpui/src/frontend/pages/about.rs`、`src-gpui/src/frontend/pages/settings/update.rs`、`src-gpui/src/frontend/layout.rs`、`tools/window-probe/steps/about-links.json`：恢复关于页“更新内容”按钮、设置 → 更新页“更新后显示更新内容 / 查看更新内容”卡片及左下角版本徽标点击打开更新日志。
- 本轮实际验证：
  - `cargo fmt --all -- --check`、`corepack pnpm lint`（183 个文件）、`corepack pnpm i18n`（9 语各 3,105 键）、`corepack pnpm test`（292/292 通过）全部通过。
  - `cargo clippy --locked --offline -p argus-app -p argus-update-signer -p argus-update-signature -p argus --tests -- -D warnings` 通过（零警告）。
  - `cargo test --locked --offline -p argus-app -p argus-update-signer -p argus-update-signature --lib --tests`（`argus-app` 200 通过/10 忽略、`argus-update-signature` 7 通过、`argus-update-signer` 3 通过）与 `cargo test --locked --offline -p argus --lib`（507 通过/10 忽略）全部通过。
  - `git diff --check` 通过；确认 `git status` 不含任何私钥文件。
- 剩余事项：当前代码尚未提交或推送；用户需按 `archives.local/nexus-release-keys/GITHUB-SECRETS-README.txt` 在 GitHub 仓库网页填入 3 个 Secrets + 1 个 Variable（`NEXUS_DISTRIBUTION_ENABLED=true`），后续经用户明确授权提交、推送并打 `v0.8.1` 标签即可触发首个自动发布与软件内更新实测。

## 2026-12-19 修复免安装新版被旧管理员副本截胡、界面状态缓存滞后与管道误退出（v2 候选包）

- 用户复测 `target/ArgusNexus-x64-service-autostart-20261219/ArgusNexus.exe` 后反馈双击进入设置页仍显示“特权服务：已停止”（无 `0x8007042B` 报错），手动点“启动服务”即恢复。结合本机诊断日志（`argus.log`）、实时进程检查与源码审计，定位到三个叠加根因：
  1. **直接根因（新版免安装 EXE 根本没跑起来）**：`argus.log`（`17:47:08.640`）显示实际运行进程仍是 14:35 的受保护管理员副本 `argus-admin.exe`（SHA-256 `26E22767...`，不含自动拉起修复）。原因是开启“管理员运行”后，双击新目录的免安装 `ArgusNexus.exe` 会先走 `argus_service::admin::prepare()`，而 `admin::outdated()` 过去只拿受保护副本与 `grant.json` 中记录的旧路径 `record.source` 比较，完全不比对当前启动的 `std::env::current_exe()`；因此直接静默放行并交由旧 `argus-admin.exe` 启动，新 EXE 立即退出。
  2. **界面状态缓存滞后**：主程序 `src-gpui/src/lib.rs` 此前在后台自动拉起特权服务后只发了 `Control::Refresh` 刷新采样，未把最新的 `ServiceStatus` 推回前端状态缓存；同时 `src-gpui/src/frontend.rs` 在已提权且已有缓存时跳过 30 秒轮询，导致若设置页先缓存了 `Stopped` / `StartPending`，卡片会一直停留旧状态直到手动点“刷新状态”。
  3. **服务端管道等待防误退出**：`crates/argus-service/src/pipe_server.rs` 中 `ConnectNamedPipe` 收到 `ERROR_OPERATION_ABORTED (995)` 时原先无条件按 `Ok(())` 正常退出服务端循环（退出码 0，不触发 SCM 失败恢复），未核实 `stop` 事件是否真的已置位。
- 源码修复：
  - `crates/argus-service/src/admin/image.rs`：将哈希比对缓存从单条扩展为最多 4 条的有界缓存，避免同时比对 `record.source` 与 `current_exe()` 时重复计算 SHA-256；补充单测 `cache_tracks_multiple_sources_without_evicting_prior_pair`。
  - `crates/argus-service/src/admin/mod.rs` 与 `crates/argus-service/src/admin/ticket.rs`：新增 `outdated_for_current`（显式排除 `argus-admin.exe` 自身与 `argus-launcher.exe` 启动器），当当前启动的免安装 EXE 版本更新或同版本字节变化时，将现有管理员授权标为 `ADMIN_OUTDATED`，由新 EXE 本身以标准权限继续运行（严守不静默提权未批准二进制的安全边界）并在“设置 → 权限 → 管理员运行”中提示“修复授权”；补充单测 `newer_or_rebuilt_portable_candidate_marks_existing_grant_outdated`。
  - `crates/argus-service/src/pipe_server.rs`：拆分 `classify_connect_wait`，收到 `ERROR_OPERATION_ABORTED (995)` 时先用 `WaitForSingleObject(stop.0, 0)` 校验停止事件；只有真正收到停止信号才正常退出，否则断开并复用管道监听；补充单测 `connect_abort_only_stops_service_when_stop_event_is_signaled`。
  - `src-gpui/src/native_runtime.rs`、`src-gpui/src/diagnostics.rs`、`src-gpui/src/lib.rs`、`src-gpui/src/frontend/backend.rs`、`src-gpui/src/frontend.rs`：新增 `HostEvent::PrivilegedServiceStatus(ServiceStatus)`，后台自动拉起特权服务成功后立即同步最新 `ServiceStatus` 到前端缓存并清除旧权限错误提示；服务处于 `StartPending` / `StopPending` 过渡态时保持轮询直至稳定；更新单测 `stopped_authorized_service_autostarts_only_when_elevated`。
- 本轮实际验证：
  - 源码与质量门禁：`cargo fmt --all -- --check`、`cargo clippy --locked --offline -p argus-service -p argus --tests -- -D warnings`、`cargo test --locked --offline -p argus-service --lib`（304 通过、0 失败、25 忽略）、`cargo test --locked --offline -p argus --lib`（507 通过、0 失败、10 忽略）与 `git diff --check` 全部通过。
  - Release 构建与候选包：`corepack pnpm exec node scripts/build.mjs --arch x64` 成功完成，新整理免安装候选包 `target/ArgusNexus-x64-service-autostart-v2-20261219/ArgusNexus.exe`（附 `SHA256SUMS.txt`，未覆盖早期候选包）；与 `target/release/ArgusNexus.exe`、`target/release/argus.exe` 完全一致，大小 40,183,808 字节，SHA-256 `1D759853E8F110695AE5210CD92E436A342159987A5FE35067DFD51DA3DC3C55`，PE ProductName/FileDescription 均为 Argus Nexus，版本 `0.8.0+1859.ge2c2ac9`（未签名）。
  - 隔离 Release UI 探针：`corepack pnpm exec node scripts/ui-steps.mjs service-damaged --executable target/ArgusNexus-x64-service-autostart-v2-20261219/ArgusNexus.exe` 通过（1 通过、0 失败，退出码 0）。
- 剩余事项：按规则未自行提权或改动本机受保护的 `argus-admin.exe`、`argus-service.exe` 与计划任务。用户需先完全退出当前运行中的旧实例，再双击打开 v2 候选包，进入“设置 → 权限”依次点一次“管理员运行 → 修复授权”和“特权服务 → 更新服务”把本机受保护副本切到新版，随后实机验证双击打开自动拉起与状态实时刷新。此前历史 7034/1067 意外终止与 17:32–17:47 间停止仍无 Windows 应用错误/WER 崩溃记录。未运行安装包、未提交、未推送。

## 2026-12-19 管理员启动时自动拉起已停止特权服务

- 定位到“首次打开软件时特权服务显示已停止、内核传感器无数据，手动点启动服务才恢复”的两个叠加原因：
  1. 本机 `ArgusNexusPrivileged` 此前在 24 小时内连续异常终止 4 次（System 日志 7034/7031，SCM 退出码 1067 `0x8007042B`），触达 SCM 有限恢复表（5/30/60 秒 + 第 4 次 `NONE`）上限，因此停在 `Stopped` 状态。应用事件日志中无对应崩溃条目，原始意外终止根因仍未查明。
  2. 主程序启动流程（`src-gpui/src/lib.rs`、`src-gpui/src/diagnostics.rs`）此前只调用 `argus_service::status()` 做只读查询，即使当前进程已经以管理员权限运行（已启用“管理员运行”授权）且特权服务完整、归属当前账户，也不会自动拉起已停止的服务；用户必须手动进入“设置 → 权限”点击“启动服务”才会触发 `argus_service::manage(Start)` 与采样刷新。
- 源码修复：
  - `src-gpui/src/diagnostics.rs` 与 `src-gpui/src/lib.rs`：启动后台检测在确认当前进程已处于管理员权限、特权服务为 `Stopped`、已授权给当前账户且无安装损坏时，静默调用 `argus_service::manage(Start)`（不弹 UAC），成功启动后触发 `Control::Refresh` 立即刷新采样并重新连接内核传感器；标准用户、未授权、损坏或其他状态保持只读不自动启动。
  - `crates/argus-service/src/install/scm.rs`：`StartServiceW` 遇到 `ERROR_SERVICE_ALREADY_RUNNING (1056)` 时视为并发已启动，继续等待 `SERVICE_RUNNING`，避免与 SCM 恢复或手动启动竞态误报失败；将测试模块移至文件末尾满足 Clippy。
- 本轮实际验证：
  - 源码检查：`cargo clippy --locked --offline -p argus-service -p argus --tests -- -D warnings` 通过；`cargo test --locked --offline -p argus-service --lib` 301 通过、25 忽略；`cargo test --locked --offline -p argus --lib diagnostics::tests` 3 通过；`cargo fmt --all -- --check`、`cargo check --locked --offline -p argus --bin argus` 与 `git diff --check` 通过。
  - Release 构建与候选包：`corepack pnpm exec node scripts/build.mjs --arch x64` 成功完成，生成 `target/release/ArgusNexus.exe`、`target/release/argus.exe` 与免安装候选包 `target/ArgusNexus-x64-service-autostart-20261219/ArgusNexus.exe`（附 `SHA256SUMS.txt`）；三者大小均为 40,171,008 字节，SHA-256 均为 `622DC44B244A1FBC5747B6C7D63819A2986B297BCA5B8F955EE8A59BDB990555`，PE ProductName/FileDescription 均为 Argus Nexus，版本 `0.8.0+1859.ge2c2ac9`（未签名、未覆盖既有候选包）。
  - 隔离 Release UI 验证：`corepack pnpm exec node scripts/ui-steps.mjs service-damaged --executable target/ArgusNexus-x64-service-autostart-20261219/ArgusNexus.exe` 通过（1 通过、0 失败，退出码 0）。
- 剩余事项：隔离 `--test` 模式按设计不触发管理员提权与真实服务操作；规则禁止代理自行提权或改动本机受保护的 `argus-admin.exe`、`argus-service.exe` 与计划任务。用户需先退出当前运行的旧版 Argus Nexus，再运行新候选包并更新“管理员运行”授权与“特权服务”，使本机真正切换到新构建并实机验证启动自动拉起效果。历史 7034/1067 意外终止的底层触发原因仍待后续在崩溃现场进一步排查。未运行安装包、未提交、未推送。

## 2026-12-19 用户确认的首次自动打开现象

- 用户说明程序手动打开后运行一直正常，问题仅为第一次打开时未自动弹出，手动打开后即可使用。没有持续运行故障的报告。
- 此现象与历史特权服务异常退出记录分开处理。未要求用户执行诊断，也未卸载旧 Argus 或 PawnIO。本轮仅更新记录，没有改系统启动配置、运行安装包、提交或推送。
- 只读核验时特权服务为 Running，SCM 重试配置为 5/30/60 秒。已安装服务二进制与恢复后源码构建的一致性尚未复核，且没有证据表明它导致首次窗口问题。

## 2026-12-19 特权服务意外退出恢复

- 本机正式服务名为 `ArgusNexusPrivileged`，显示名称为 Argus Nexus 特权服务，启动类型 Automatic，镜像位于 Nexus 受保护目录，产品名 Argus Nexus。版本号显示为 `0.8.0+1856` 属于上游版本基线沿用，与服务已完成 Nexus 身份改名并不冲突。
- SCM 记录该服务异常终止（7034/1067），但无服务失败重启动作。应用报错来自进程退出后的停止状态，当前事件数据不足以查明进程为何终止。
- 新安装及已有服务更新会设置延迟 5/30/60 秒的三次重启，后续停止重试，并覆盖非崩溃错误退出；恢复配置写入失败会使更新/新安装失败关闭且按既有事务清理。
- `cargo test -p argus-service --lib` 300 通过、25 忽略；`cargo clippy -p argus-service -- -D warnings`、`cargo check -p argus`、`cargo fmt --all -- --check` 通过。
- 2026-12-19 本机复查：服务仍停止，已安装 1856 服务文件 SHA-256 为 `373EA91C01E863D3B2D205D66A6262E0A3C497ED7411FD0EE73682440F38913C`。`sc qfailure` 显示没有恢复动作；最新 7034 事件为 2026-12-19 13:29:57，记录该服务已异常退出两次。应用事件日志没有找到对应崩溃明细，根因仍未知。普通权限的启动请求被拒绝；提升权限请求被当前会话 `approval policy: Never` 拒绝。故真实服务尚未更新或启动，不能宣称本机问题已修复。尚需在管理员维护上下文更新服务并验证恢复动作。未运行安装包，未提交或推送。
- 当前工作区 Release 已重新构建，`target/release/argus.exe` 与 `ArgusNexus.exe` 版本 `0.8.0+1859.ge2c2ac9`，大小均为 40,169,472 字节，SHA-256 `F3B8C52D34D45E444FE699FF1838996E9A3439C1930031D3F0D78768DE96A9F6`。服务 crate 测试 300 通过、25 忽略，`git diff --check` 通过。构建产物尚未应用到受保护安装目录。现有管理员任务只按固定票据重开 Argus 界面，服务更新必须由提升后的应用执行；本会话缺少 Windows UI 自动化工具，提权执行被会话策略拒绝。没有运行安装包。

## 2026-12-19 关于页免安装版仍激活旧实例，管理员授权路径已更新

- 已在用户指定候选目录复现旧版激活。根因是本机受保护的管理员授权记录 `grant.json` 和 `launch.json` 原先都将 source 指向旧版 `target/Argus-Nexus-x64-portable/Argus-Nexus-0.8.0-x64-portable.exe`，任务计划程序的管理员启动链启动了该旧镜像，且与新版共用正式单实例身份。
- 已通过 1859 正式构建内置的 `--argus-admin-manage enable <当前用户 SID>` 维护模式更新授权记录。授权 source 现指向 `target/ArgusNexus-x64-about-refresh-20261219/Argus Nexus_0.8.0+1859.ge2c2ac9_x64.exe`。受保护目录的 `argus-admin.exe` 已刷新为 1859，SHA-256 `26E22767CEC3736053AA9C0C7FC81F7A013B765EF8D257446200569B54F21E5E`。
- 内存运行的旧管理员副本仍持有单实例并接收新版启动请求，尚未完成正常退出和 1859 实例接管。`target/ArgusNexus-x64-ready-20261219/ArgusNexus.exe` 与候选包字节相同，但不会绕过这个旧实例。还需正常结束旧实例，再从用户指定原目录启动并核对 1859 版本和运行二进制哈希。
- `ultra-lightweight-tray --release` 隔离 UI 测试对原目录源文件通过。正常启动旧实例期间系统更新了 Argus 本地历史和诊断日志，没有改设置文件。未强杀进程、未运行安装包、未提交或推送。免安装文件仍未签名。

## 2026-12-19 关于页候选包重新构建

- 复核发现此前交付的 x64 候选包与旧程序 SHA-256 完全相同，实际没有包含关于页整理。已使用当前工作区源代码重新构建 Release 程序和 NSIS 安装包。
- 关于页又移除了维护者邮箱，九种语言中清理对应的未使用文案。Release `about-links` UI 探针通过，截图确认双源码入口、无更新内容入口/社区联系方式/维护者邮箱，并保留上游版权、AGPL 与第三方声明。
- 新候选包：`target/ArgusNexus-x64-about-refresh-20261219/`。免安装版 40,168,448 字节，SHA-256 `26E22767CEC3736053AA9C0C7FC81F7A013B765EF8D257446200569B54F21E5E`；安装版 11,440,437 字节，SHA-256 `DB719454765D64574A22031D6F53D86BD175CB031BA9A4BC6803A0E6CD2C5F89`。产品名与文件描述均核实为 Argus Nexus。
- 两个文件未签名，未运行安装程序。NSIS 有既有 `SkipIfPassive` 未引用警告，打包成功。未提交、未推送。截图与探针结果位于 `target/native-validation/steps-about-links/`。

## 2026-12-19 关于页身份与更新内容清理

- Nexus 关于页现在并排显示 Argus 上游源码和 `worlt/argus-nexus` 仓库，两个卡片均有独立来源命令回归验证。
- 移除 Nexus UI 中属于上游的更新日志入口和内容，包括关于页按钮、更新设置里的“查看更新内容”、版本徽标点击、更新后弹窗/提示，以及上游静态 changelog。上游身份构建保留原有行为。
- 不删除更新实现或设置字段。Nexus 更新发行能力仍为 `Unconfigured`，更新检查/安装保持关闭；普通用途不受影响。上游 QQ/Telegram 联系卡片已从 Nexus 关于页移除，继续保留上游来源、版权、AGPL 许可、第三方声明与旧 Argus 数据导入说明。
- 九种语言的更新说明空状态不再提示去上游 GitHub 查看。`pnpm i18n`（3106 键）、Rust 格式检查、仓库链接定向测试、Nexus changelog 定向测试及 `about-links` UI 探针通过。界面证据：`target/native-validation/steps-about-links/`。
- 先前 Release 候选包不含本次界面整理，已重新构建为 `target/ArgusNexus-x64-about-refresh-20261219/` 并通过 Release UI 探针；哈希、文件大小及限制见本文顶部最新记录。没有运行安装包，未提交、未推送。

## 2026-12-19 本地 x64 Release 包待用户测量

- 按 `node scripts/build.mjs --installer --arch x64` 成功生成正式优化配置的本地候选包，文件和 SHA-256 清单位于 `target/ArgusNexus-x64-local-working-tree/`。包含免安装版与 NSIS 安装版。
- 构建版本为 `0.8.0+1859.ge2c2ac9`，基于 HEAD `e2c2ac94` 的工作区内容；工作区另含未提交改动。主程序和兼容 `argus.exe` 同为 40,167,424 字节，SHA-256 相同，PE ProductName/FileDescription 均为 Argus Nexus。安装包 11,438,632 字节。
- 两个包均为未签名候选，Nexus 发布门禁未开启，不能称为正式发布版。NSIS 提示 `SkipIfPassive` 未引用，安装包仍成功生成。
- 未手动运行应用或安装包，未测量内存。等待用户用免安装版检查极轻量模式并提供截图，再更新 README。暂不推送或发布。

## 2026-12-18 真实 Argus 导入 UI 提交与撤销

- 正式设置导入弹窗通过实时窗口探针完成真实 Argus 来源的预览、提交和撤销。隔离身份 `dev.worlt.argusnexus.test.real-argus-import-ui-26920` 确认 11 项偏好已提交并撤销，`settings.json` 与 `preferences.json` 来源哈希前后相同，退出码 0、前台违规 0，测试身份数据目录已清理。
- 截图及 `results.json`、来源哈希记录保存在 `target/native-validation/real-argus-import-ui-26920/`。为完成该验证，新增了实时测试提交/撤销的严格 opt-in，仅作用于完整 Nexus 测试身份和绝对 `ARGUS_TEST_DATA_ROOT`；测试控制默认继续拒绝实时提交。界面状态断言、受限控制的 Rust 单测、Rust 构建均通过。
- 该测试未运行安装包、更新器、服务维护或驱动操作；未修改真实 Argus/Nexus 用户数据。原工作区变更保留，未提交、未推送。

## 2026-12-18 卸载与维护失败路径定向复验

- 主程序安全替换的两项 Windows 临时文件测试通过，覆盖部分复制失败和目标文件被占用时保留原文件；管理员副本提交事务 7 项失败注入测试通过；Nexus 数据树清理边界测试 2 项通过。
- NSIS 安装器与卸载测试 10 项通过。新增结构断言检查 Nexus 卸载复选框默认关闭、状态读取、仅用户明确勾选且非更新时调用 Nexus 清理助手，并确保 Nexus 不走上游直接删除数据目录的路径。
- 以上是底层和脚本级证据，不等于实际卸载界面点击或安装维护链故障注入。开发机没有专用 VM 或 Windows Sandbox，且项目约定禁止在开发机运行安装包；未推送的工作区改动也无法送到远端 runner。故 UI 勾选和安装级主程序/管理员副本恢复仍保留未验收。

## 2026-12-18 UI 按钮验收前完整复验

- 真实 Argus 配置的正式 UI 只读预览、提交与撤销均已成功，证据见本节顶部。此前“UI 提交/撤销仍未执行”的记录是较早阶段状态。
- 对照 Argus `v0.8.0` 的差异审查确认，剩余主要缺项均涉及 Nexus 新增或改造的导入、安装器、任务身份、拆分令牌或 PawnIO 共用路径，没有可按“上游相同”直接跳过的项目。哪些需发布前完成、哪些可在限定适用范围后延后，见 `ACCEPTANCE-1.21.md` 的差异审查。
- 新增一次性本机隔离验证，以真实 Argus 配置为只读来源，通过应用命令层在临时 Nexus 配置中提交并撤销。定向测试通过，源文件 SHA-256 前后相同，临时数据清理完成。正式 UI 点击流程随后也已通过，见本节顶部；临时测试代码已移除。
- 随后重跑 `settings-import-dialog`、`cargo fmt --all -- --check`、`cargo check --locked --offline -p argus --bin argus`、`cargo test --workspace --all-targets -j 1 -- --test-threads=1`、workspace Clippy、Node 测试 291/291、Release 构建、`pnpm lint`、`pnpm i18n`、`pnpm docs:lint` 和 `git diff --check`，全部成功。10 项依赖桌面环境的 Rust 测试按设计忽略。
- 最新 Release `ArgusNexus.exe` 与兼容入口 `argus.exe` 均为 40,162,304 字节，SHA-256 同为 `5095901C2BC586A67BBF0BB56E906A56F3F91CBBD9425D1E30AB95AC9233B9D1`，PE ProductName/FileDescription 为 Argus Nexus，ProductVersion `0.8.0+1857.g1a3673a`。仅构建和检查元数据，没有启动程序或安装器。
- 保留原有工作区改动和未跟踪文件。未提交、未推送。

## 2026-12-18 真实 Argus 导入界面复核

- `src-gpui/src/frontend/dialogs.rs` 补齐 `settingsImport` 标题映射，避免该弹窗使用未知类型时提前退出。该补全未改变导入数据策略。
- 查明并修复三处缺陷：`settingsImport` 标题分支遗漏；onboarding 导入按钮缺少窗口探针锚点；导入弹窗缺公共正文/页脚测量容器，且表单初始化被放在非叠加弹窗分支中。
- 新增 `tools/window-probe/steps/settings-import-dialog.json`。重建开发版后，`node scripts/ui-steps.mjs settings-import-dialog` 通过；截图确认弹窗标题、Argus 配置目录输入框、浏览/预览按钮和页脚实际绘制。`history-picker` 既有界面回归也通过。
- 该 UI 回归使用隔离 fixture，验证首次启动中的界面打开与布局，不会调用真实预览后端。本轮未从 UI 提交导入、修改正式用户数据、启动正式服务或运行安装包。此前真实文件导入引擎隔离结果见本节更早记录，仍有效。
- 另有真实 UI 的只读预览实测，身份为 `dev.worlt.argusnexus.test.real-argus-import-ui-live`，来源是 `%APPDATA%\dev.argus.taskmanager`。`target/native-validation/real-argus-import-ui-live/results.json` 记录 `real-preview` 的 `settingsImportPreviewReady=true`、`hasError=false`，进程退出码 0、失败列表为空；截图为同目录 `real-preview.png`。该隔离测试身份只允许填写来源并请求预览，不能提交或撤销，没有改动正式 Argus 数据。后续独立测试身份已完成 UI 提交/撤销，见本节顶部。
- 未提交、未推送；保留工作区既有改动。管理员授权/UAC、拆分令牌交互桌面及 PawnIO 实物条件仍未由当前普通权限会话覆盖。

## 2026-12-18 最终本机验证汇总

- 完成当前工作区 Release 构建，命令成功退出。`target/release/ArgusNexus.exe` 与 `target/release/argus.exe` 均为 40,164,352 字节，SHA-256 均为 `F5AA8BCDF7F6DD6471FCA00AFDFF68C0257E9214BCF515E5C8C6D715EC3BC435`，PE ProductName、FileDescription 均为 Argus Nexus，ProductVersion 为 `0.8.0+1857.g1a3673a`。没有启动程序或安装器。
- 当前最新代码检查通过：`cargo fmt --all -- --check`、`cargo test --workspace --all-targets -j 1 -- --test-threads=1`、`cargo clippy --workspace --all-targets -- -D warnings`、`pnpm test`（291/291）、`pnpm lint`、`pnpm i18n`、`pnpm docs:lint` 与 `git diff --check`。workspace Rust 测试有 10 项按桌面环境要求忽略，其余通过。
- 安装身份迁移的 x64/ARM64 Package 旧名布局升级和 Task 1.21 Windows runner 证据见下方历史验收条目及 `ACCEPTANCE-1.21.md`。coverage 仍为 `fullTaskAccepted=false`，不得称完整系统验收全部通过。
- 使用本机真实 Argus 用户资料进行隔离导入冒烟。真实 `preferences.json` 的 11 个允许字段成功提交到临时 Nexus 目标并成功撤销；真实 `settings.json` 的 5 个字段按既定规则排除（内核传感器/托盘监控为副作用，onboarding/update 字段不迁移），没有剩余可导入设置。真实历史目录的 9 天、33 个文件、60,029,576 字节复制为只读 Nexus 历史快照，复制完整性检查和逐文件 SHA-256 对照通过。设置、偏好及历史源文件均未改变；测试数据仅写入系统临时目录并在成功后删除。它验证了真实数据格式经过导入引擎的路径，不代表安装器首次启动 UI 流程实测。
- 仍未覆盖不同产品版本降级、卸载界面清理勾选、交互式拆分令牌、多账户任务授权/多副本撤销及 Argus/Nexus 共用 PawnIO 的硬件实测。真实用户 Argus 文件已通过正式 UI 完成提交/撤销，源数据未改变。其余缺项需要不同版本安装包、交互式桌面或专用硬件环境。托管 runner 已可执行的新增场景已完成，本机未运行安装包或改动服务/驱动。
- 所有既有工作区改动和未跟踪文件均保留。未提交、未推送、未发布。

## 2026-12-18 Rust 全仓格式整理

- 按固定 Rust 1.100.1 工具链运行 `cargo fmt --all`，全仓格式化完成；`cargo fmt --all -- --check` 复查通过。
- 格式化后重新运行 `cargo test --workspace --all-targets -j 1 -- --test-threads=1`，全 workspace 通过；GPUI 514 项中 504 通过、10 项按桌面环境要求忽略，其他 crate 与集成测试均通过。
- `cargo clippy --workspace --all-targets -- -D warnings` 通过。未运行安装包，未提交或推送。
- 变更包含全仓 Rust 排版调整，原有工作区内容均保留；排版变化不改变程序逻辑。

## 2026-12-18 全项目检查失败修复

- Node 全量测试通过，291 项全部通过。模块依赖环通过托盘菜单改为向宿主事件队列提交 `SetUltraLightweight` 命令修复，验证规则补入 `ultra-lightweight-tray` 步骤。README 赞助卡片测试现在只对仍嵌入卡片的 README 校验内容，允许 Nexus 首页按品牌清理移除上游赞助区块。
- Workspace Clippy `cargo clippy --workspace --all-targets -- -D warnings` 通过。修复了服务、应用、GPUI 与窗口探针中被报告的简化项，并将 PawnIO 新增测试模块移至相关文件末尾。
- 定向模块环、验证规则与赞助者测试 30 项通过；PawnIO 共享访问新增 Rust 测试 2 项通过；`git diff --check` 通过。
- 当时 `cargo fmt --all -- --check` 在当前工作区和干净 `HEAD` 工作树未通过。2026-12-18 后续已完成全仓 Rust 格式整理，最新结果见本文顶部记录。
- GPUI Rust 单测 514 项中 503 项通过、10 项忽略、1 项失败。删除失败日志断言依赖本机文件拒绝行为，当前账户环境不能稳定产生该错误。此前 workspace 另有管理员权限、既存计划任务及 Program Files 状态相关用例失败，保持环境受限记录。
- 全量 Node 测试之前的 3 项失败已消除。完整 Rust workspace 测试仍未全绿，格式检查仍未全绿；不据此宣称全项目所有检查通过。

## 2026-12-18 安装版应用身份迁移验收

本轮验收基于提交 `1a3673aabb27effa403c99551f7a6ceed76d8c4b`，在 GitHub 托管的一次性 Windows runner 完成，没有在开发机运行安装器。

- x64 Package run `50231044238` 全部通过旧 `argus.exe` 文件布局升级冒烟。ARM64 Package run `50234624466` 全部通过构建、旧名布局升级、静默安装/卸载和制品上传。
- Task 1.21 Windows acceptance run `50234629040` 的 8 个作业全部成功。跨构建升级从 `0.8.0+1855.g4eb2d57` 到 `0.8.0+1857.g1a3673a`。升级器刷新 `argus.exe` 兼容入口，新主入口 `ArgusNexus.exe` 和旧兼容入口均启动成功；设置未丢失，7 个旧历史文件保留，新构建继续写入 5 个，日志检查无异常，普通卸载保留设置和历史。
- 同一 run 中首次安装、Argus/Nexus 两种安装顺序、10 种安装目录/数据目录/重解析点冲突、受限令牌数据清理、服务安装/更新/授权修复/卸载、服务更新失败恢复、任务管理器 IFEO 正常恢复与失败恢复、另一账户共享服务引用均通过。真实安装验收报告在 `target/acceptance-20261218/task-1-21-live-50234629040/`。
- live-tests 34 项通过。额外创建的临时标准账户撤销任务测试通过。管理员主进程中的标准权限组和拆分令牌组按预期跳过，原因分别为主进程权限和 runner 不具备交互式拆分令牌桌面。
- Coverage 报告 `fullTaskAccepted=false`，因此这不代表 Task 1.21 完整矩阵全部通过。真实用户 Argus 数据导入仍未验证，runner 没有预置真实数据且首次安装未启动应用。版本降级、卸载 UI 清理勾选、跨账户任务授权撤销、多副本撤销和 PawnIO 硬件冲突仍未验收。
- 本机补充验证通过：Package/Bundle/身份/卸载相关 Node 定向测试 24 项，`pnpm i18n` 检查 9 种语言各 3105 键，`pnpm docs:lint` 全部文档及 1702 项 docs 引用检查，`git diff --check`。卸载测试首次因终端未加载 Rust PATH 而在准备阶段失败，按全局开发环境说明加载固定 Rust 1.100.1/MSVC 环境后重跑 24 项全部通过。
- 扩展本轮完整工作区检查后，网站演示语言用例发现旧 Argus 联系文案已从 Nexus 应用语言包移除，更新预览过滤与对应测试后网站语言用例 9 项通过。完整 Node 集合现为 291 项中 288 项通过、3 项失败，失败是当前工作区内模块依赖环、新 README 缺支持者卡片标记、未被验证器规则引用的新增托盘步骤 JSON。完整日志在 `target/acceptance-20261218/pnpm-test-full-final.log`。
- 完整 Rust workspace 编译成功，但测试未全绿。`argus` 514 项中 503 通过、1 失败、10 忽略。`argus-core` 507 项中 480 通过、2 失败、25 忽略，失败涉及当前管理员令牌下的拒绝断言和运行器已有计划任务。`argus-service` 324 项中 298 通过、1 失败、25 忽略，失败为 Program Files 缺失组件探测环境断言。其余目标通过。与本次迁移直接相关的身份、安装器、更新、版本比较、数据导入、历史快照、服务安装和回滚定向测试全部通过，日志在 `target/acceptance-20261218/cargo-test-workspace-final.log` 及同目录的 `rust-*.log`。
- Release 构建通过。生成的 `ArgusNexus.exe` 与 `argus.exe` 均为 40,165,376 字节，SHA-256 同为 `6F79F9FC3CB3AFC9A872D92A77BBAFDA35D70D63A22AE2B3AF0BD85A6D2165EB`，PE ProductName/FileDescription 为 Argus Nexus，ProductVersion `0.8.0+1857.g1a3673a`。未启动程序或安装器。
- `cargo fmt --all --check` 报告未提交 Rust 工作区文件存在格式差异，未运行自动格式化以免重写其他改动。初始 Rust 工具链没有 Clippy，按固定工具链增加 clippy 组件后全 workspace clippy 仍因现有警告（包括当前驱动改动中的 items-after-test-module）未通过。`pnpm lint` 通过。
- 原上游来源和许可证声明、Argus 数据导入实现与更新开关均保留。此轮没有提交、推送、签名、发布，也未触碰现有工作区的其他改动。

## 2026-12-18 完整应用文件名迁移

- Nexus 安装版主程序名为 `ArgusNexus.exe`，Argus 上游安装名仍为 `argus.exe`。Cargo 产物名保持不变，Nexus 构建额外生成同字节的应用名副本。
- Nexus 安装/升级时先以新版身份安全替换旧 `argus.exe`，再安装 `ArgusNexus.exe`。`argus.exe` 作为兼容启动入口持续刷新为当前版本，旧版快捷方式与外部启动引用可继续使用。NSIS 注册表 `MainBinaryName`、显示图标、快捷方式和新建自启动指向主程序；卸载检查并删除两种文件。
- 安装复制辅助逻辑、文件占用识别、安装目录安全清理、更新安装身份和服务/特权维护入口接受新主程序及旧名兼容文件。原数据目录、旧版数据导入、更新配置和开关均未改动。来源、AGPL 许可与 Argus 上游边界保持原样。
- 包、Release、SignPath、nightly 和 Task 1.21 验收路径改为按活动产品读取安装主程序名。Package 工作流增加旧名布局安装后升级测试，并检查兼容 EXE 已刷新且两个入口都能启动。
- 固定 Rust 1.100.1/MSVC x64 Release 构建通过。NSIS 3.13 成功生成新版 Nexus 安装包及旧名布局迁移测试包。复核时两个 EXE 均为 40,165,376 字节、SHA-256 均为 `22C6FC963B7EDE370CEA75BA72F0B6E6A0B8E2D3E0B1326E128C2A20F9CC5DBA`，PE ProductName/FileDescription 均为 Argus Nexus。
- 本轮复核 Node 工作流/安装器/身份测试 25 项、卸载冒烟测试 5 项及 Rust 应用身份测试 16 项通过；此前 Rust 更新身份、安装复制器和服务目录相关测试通过。Program Files 下的服务 crate 既存权限测试此前在本机运行器失败，其他五项 folder 测试通过。
- Package workflow run `50231044238` 在一次性 Windows Server 2025 x64 runner 完成，整体成功，受测提交为 `1a3673aabb27effa403c99551f7a6ceed76d8c4b`。工作流构建新版安装包和旧 `argus.exe` 文件名布局安装包，随后真实执行旧布局安装与覆盖升级。旧程序启动成功并生成 7 个历史文件；新版安装后，`argus.exe` 已刷新为新版映像，兼容入口和 `ArgusNexus.exe` 均启动成功，设置无丢失，历史共 7 个文件且 5 个由新版写入，新版日志无错误。静默卸载退出码为 0，安装文件和卸载项移除，用户设置与历史保留。Package 常规静默安装/卸载及安装目录、更新安装类型检查也通过，Artifact `Argus-x64-1a3673aabb27effa403c99551f7a6ceed76d8c4b` 上传成功。
- 该 runner 冒烟由同一源码构建旧布局和新布局，覆盖文件名迁移及旧快捷方式兼容；它不代表不同应用版本间的升级测试，也未验证真实既有 Argus 用户数据导入。未在开发机安装或启动安装程序。Node 卸载测试需用的 Rust 工具链最初未在会话 PATH 中，按本机文档加载既有进程级配置后已通过。NSIS 编译仍有未引用函数 `SkipIfPassive` 警告，安装包生成成功。工作区中原有其他改动均保留。

### 2026-12-18 安装迁移验收记录

- GitHub Actions Package run `50231044238` 在一次性 Windows Server 2025 x64 runner 上成功，运行时长 16 分 38 秒。工作流构建新安装包和旧名布局安装包，受测提交为 `1a3673aabb27effa403c99551f7a6ceed76d8c4b`。
- 旧名布局安装后启动成功并生成 7 个历史文件。新版覆盖安装成功，`argus.exe` 的构建信息与新版主程序相同，证明兼容入口已刷新；`argus.exe` 与 `ArgusNexus.exe` 均启动成功。设置值无丢失，升级后仍有 7 个历史文件，其中 5 个由新版运行生成；新版日志检查未发现错误。
- 静默卸载退出码为 0，安装目录中的程序和卸载项移除，设置与历史数据保留。Package 常规安装/卸载及更新安装类型检查通过，unsigned x64 安装包和免安装程序已作为 Actions artifact 上传，保留期 14 天。
- 本冒烟以同一源码构建模拟旧文件名布局，因此证明文件名布局迁移、入口兼容、数据持续写入与卸载保留行为。它没有覆盖不同应用版本之间的升级，也没有准备真实旧 Argus 用户数据来验证首次导入。
- 本机静态与结构验证另有 Package/Bundle/卸载脚本测试 13 项及升级脚本语法检查通过。NSIS 对未引用函数 `SkipIfPassive` 有警告，但构建成功。开发机未运行安装程序。

## 2026-12-17 极轻量模式入口补齐

- 极轻量模式此前仅在“组件 → 托盘”选项里，用户反馈常规设置找不到。现加入“设置 → 启动与后台”，共用原有设置保存与采样策略更新命令；原组件页重复开关移除。
- 托盘快捷面板底栏新增叶子图标开关，读取同一持久设置并经既有命令切换。系统原生托盘右键菜单也新增带勾选状态的“极轻量后台模式”项。
- 托盘浮卡片底部重复的“打开 Argus Nexus”按钮按用户前一条要求移除。托盘单击主窗行为、暂停、设置和退出按钮保留。
- `cargo check --locked --offline -p argus --bin argus`、`cargo build --locked --offline -p argus --bin argus` 与相关 Rust 格式检查通过。隔离 UI 截图显示设置项和快捷面板叶子开关，测试前台违规 0。真实系统托盘右键菜单未在使用中的桌面弹出，原生菜单交互尚未实机核验；隔离测试的开关点击也未加入设置值断言，因此切换持久化需要后续定向验收。
- 截图目录：`target/native-validation/ultra-lightweight-toggle/`。其中设置页截图可见入口，面板截图可见叶子图标。

## 2026-12-17 Argus 与 Nexus 共用 PawnIO 试用构建

- 本机 Argus 特权服务 `ArgusPrivileged` 版本 0.8.0 正在运行；PawnIO 2.2.0 正在运行且签名有效。
- 同版 Argus 与 Nexus 的传感器代码使用相同 PCI 与 LPC 全局互斥锁。当前改动允许并行使用，但 Nexus 只复用已验证且 Ready 的 PawnIO；需要启动或改动共享驱动时仍拒绝。
- 本地试用文件：`target/Argus-Nexus-x64-shared-pawnio-trial/Argus-Nexus_0.8.0_x64_shared-pawnio-trial.exe`。SHA-256：`15dcaea0cbe715678e8dd881f14fc100bcb0edabdee921611b87715731bb1cf3`。未签名、非 Release、未推送。
- 互斥状态、只读 Ready 策略、未知运行版本拒绝共享测试通过，Release 构建通过。隔离 UI 实测约 30 秒，退出码 0、前台违规 0，普通实时采样正常；隔离测试模式按设计禁用内核传感器。
- 只读实机 `ensure_ready` 检查识别到旧 Argus 服务活跃、Nexus 特权服务运行且已授权，但已安装服务 Ping 未返回运行中 PawnIO 版本，Nexus 安全拒绝共享并返回 NotReady。双服务硬件采样没有通过验证。未改动服务或驱动。由于项目规则禁止代理停止本机服务，单程序回退需用户在维护窗口自行停止旧 Argus 后再测 Nexus。
- `folder::tests::missing_components_inside_program_files_are_assessed` 本机持续失败，和本次改动无关。

## 2026-12-17 x64 测试安装包与免安装包

- 提交 `4eb2d57d` 放开 `package.yml` 的手动测试打包入口。Nexus 正式发行开关仍为 `false`，正式 Release 工作流未改变。
- GitHub Actions `50049473889` 对该提交的 x64 作业全部成功：构建主程序与 NSIS 安装包、临时 Windows 环境静默安装和卸载、生成 SHA-256 清单并上传制品。
- 测试制品 `Argus-x64-4eb2d57d43268baf732e16de1eba558420edd18c` 含安装版、免安装 EXE 和 `SHA256SUMS.txt`，14 天后于 2026-12-31 12:22 UTC 到期。制品 SHA-256 `0484778e4e51577eba00313e24abe63b1e2b78eb1be05aa945df41a8a5b36c85`。它是未签名测试包，不是正式 Release。
- 本地没有 NSIS，未在开发机运行安装器；签名、正式 Release、ARM64 测试包均未做。

## 2026-12-17 官网文档恢复

- 官网品牌继续使用 Nexus logo 与 favicon。恢复稳定/开发文档页正文、站内搜索、单页 Markdown 和完整 Markdown 文档索引，并标注 Argus v0.8.0 原版存档及 Nexus 当前开发文档的来源。
- Vercel 预览构建、文档与品牌验证、TypeScript 检查、网站语言测试 9 项通过。浏览器在 1440、768、390 px 检查首页、文档切换和搜索，均返回 48 条结果。截图位于 `target/official-web/review/nexus-docs-20261217-final/`。
- 原 Task 1.22 的“文档在网站隐藏”已被用户本次明确要求取代。用户已授权本轮提交并推送，未手动部署网站。

## 2026-12-17 README 视觉整理

- 根 README 依照上游展示风格改为居中标题区、横向页内导航和明暗主题界面预览，功能展示紧随其后。
- 文档导航合并为分类表格，快捷键、多语言原作 README、上游徽章与签名说明收进折叠区。原版完整 README 与 logo、签名锚点和基线免责声明均保留。
- README 定向文档检查与 8 项演示、徽章、fixture 测试通过。全量文档检查被 HANDOFF/STATUS 各一处已有重复标题阻断。尚未浏览器截图核对或推送。

## 2026-12-17 README 精简

- 根 README 已改为简洁的 Nexus 项目入口，保留上游基线能力演示、语言导航、官网徽章和代码签名说明锚点。
- 新增 `README.argus-v0.8.0.md` 完整上游原文副本，并配套原版 `logo.svg`。正文与用户本地上游文件逐字比对一致，仅调整 logo 相对路径；八份上游译文也改为引用原版 logo。原作 logo blob 与 v0.8.0 基线一致。
- `docs:lint`（10 份 README）和 README 演示/徽章/fixture 定向测试通过。本轮仅本地提交，未推送。

## 2026-12-17 Logo 修改推送完成

- 用户确认深黑版本后，点阵镜像与底色加深两个提交 `495965c0`、`3fc0d97b` 已推送至 `origin/main`。
- 推送后本地与远端均指向 `3fc0d97b75b81436ac4d5462d025ffd2a8bfa574`，工作区干净。
- 只推送代码，未手动部署网站；线上页面和 Windows 外壳缓存效果未验证。

## 2026-12-17 Logo 深黑底色复调

- 收到反馈后将底色从偏蓝灰调至深石墨黑（最暗端 `#050608`），显著减弱表面反光和冷色感，保留轻微灰阶边缘层次。点阵方向和全部几何不变。
- 更新全部 10 份 SVG，并重新生成 PNG/11 尺寸 ICO；网站生成资源同步。SVG、ICO/PNG 帧和网站资源检查通过，已查看新对照图。
- 未运行完整应用、安装器或完整网站构建，未推送、未部署。待用户确认深黑版本视觉效果。

## 2026-12-17 Logo 视觉调整

- 已将主 SVG 与 9 份小尺寸 SVG 的点阵左右镜像，顶部三个圆点保持原位，继续保留矢量源文件。
- 首轮底色变化过弱，按反馈重新调整为冷色石墨黑底、局部柔和表面反光和方向性金属细边，无发光效果。
- 已重建 32 px PNG 和 11 尺寸 ICO，同步网站生成图标与 favicon。10 份 SVG 结构与镜像核对、图标帧一致性、网站资源字节一致性和深浅背景预览检查通过。
- 原生应用、安装器和完整网站构建本轮未运行，未推送、未部署。下一步确认视觉效果后，再按明确授权更新线上网站。详情见本轮 HANDOFF 记录。

## 2026-12-17 Vercel 浅克隆修复补充记录

## 2026-12-17 Nexus 网站身份与内容清理（已推送并部署）

Nexus 网站文案、页脚、隐私/安全/签名说明、应用演示“关于”页和更新弹窗已按 Nexus 实际状态调整，删除原作者联系方式、原官网/发行页、QQ群、Telegram、赞助者和不适用的原产品宣传。来源、AGPL、第三方声明及未发布状态继续保留。

上游稳定/开发文档正文不再出现在 Nexus 网站文档页、搜索索引或 Markdown/语言模型接口中，改为显示来源与许可证说明。文档原材料仍保留在仓库。Vercel 构建生成 318 个静态路由；TypeScript、9 项语言测试和 `check:vercel` 通过。新增静态产物扫描覆盖 HTML、JS、JSON、TXT 和 Markdown，针对原域名、邮箱、QQ群、Telegram 与上游仓库路径未命中。

提交 `a72789438c1e996969eea48515e0b98df32a363c` 已推送至 `main`，GitHub 上的 Vercel 检查状态为 success（Deployment has completed）。本轮只发布网站预览，未发布应用、未签名、未启用 Cloudflare，也未修改独立 G6 工作树。

## 2026-12-17 Vercel 浅克隆修复

## 2026-12-19 15:51 特权服务修复已应用

- 通过 Windows 标准 RunAs 提升，调用 Argus 当前 Release 的 `--argus-service-manage update <当前用户 SID>` 正式维护入口。由 Argus 事务更新受保护服务，未运行安装包，未改管理员任务。
- 已安装服务镜像 `C:\Program Files\Argus Nexus Privileged\argus-service.exe` 为 `0.8.0+1859.ge2c2ac9`，ProductName 为 Argus Nexus，40,169,472 字节，SHA-256 `F3B8C52D34D45E444FE699FF1838996E9A3439C1930031D3F0D78768DE96A9F6`，与当前 Release 主程序完全一致。
- `ArgusNexusPrivileged` 已 Running，退出码 0，复查间隔 8 秒 PID 不变。`sc qfailure` 显示 5/30/60 秒重启、第四次失败停止、86400 秒重置周期；`sc qfailureflag` 显示非崩溃失败恢复已启用。
- `cargo test -p argus-service --lib` 复跑为 300 通过、25 忽略，`git diff --check` 通过。
- 尚未主动制造崩溃来触发 SCM 重启动作；原先 7034 事件的崩溃原因仍未知。工作区改动保留，未运行安装包，未提交或推送。

## 2026-12-19 特权服务本机安装仍受 Windows 令牌限制

- 用户已经授权继续完成本机维护。当前 shell 实际为 Medium Integrity，管理员组 SID 仅 `Deny only`；工作区 full-access 权限不会提升 Windows 令牌。
- 现存 Nexus 管理任务以 Highest 运行，但只处理 Argus 维护的固定启动票据。没有更改该任务，也没有通过伪造参数或代理任务绕过 Windows 提权边界。
- 本会话未提供 Computer Use `node_repl`，无法操作 Argus 管理界面。最新只读状态为服务 Stopped、已安装镜像 1856、`sc qfailure` 无恢复动作；1859 工作区构建未部署到受保护目录。此项仍未完成，修复代码测试通过不能代替服务更新与本机恢复验证。
- 没有运行安装包，未提交或推送，所有工作区改动均予保留。

稳定版 Argus v0.8.0 文档已作为注明来源和 AGPL 许可证的静态快照提交到 `website/upstream/v0.8.0/`。Nexus 网站预览不再调用 Git 查找上游文档标签、提交或文件树；预览语言列表改从仓库文件目录读取。主工作树以及没有标签、只有单个提交的浅克隆中，`build:vercel` 均成功生成 254 个页面，`check:vercel`、TypeScript 和 9 项网站语言测试通过。实际检查确认克隆为 shallow repository。此改动尚待提交推送，不能视为 Vercel 云端部署已成功。

Vercel 导入选择单项目并使用仓库根目录 `.`，由根目录 `vercel.json` 提供构建命令与静态输出路径。不要选择多服务配置。云端仍需触发一次新部署验证。

## 2026-12-17 Vercel 构建修正

网站预览不再依赖未发布的 `v0.8.0` Git 标签，改用历史提交 `ce337336127e43fd410759c22668ac285636fa7d`。在无标签但保留完整提交历史的克隆中，254 页面构建、TypeScript、9 项网站语言测试和预览隔离检查全部通过。Vercel 当前连接的 `worlt/argus-nexus-website` 是 Vercel 生成的单提交副本，仍需改连完整仓库 `worlt/argus-nexus` 并使用仓库根目录。

## Task 1.22 当前结论（2026-12-17）

Nexus 独立更新信任根与发布身份适配已完成，Node 定向测试 42 项、Rust 信任根隔离 1 项、更新清单测试 2 项通过。适配已由 `c7c71e0d` 推送，当前交接文档状态更新随后另行提交。仓库 `worlt/argus-nexus` 已公开，远端唯一分发变量 `NEXUS_DISTRIBUTION_ENABLED=false`，Actions secrets 为空。Secret Scanning 已启用且开放告警 0，non-provider pattern scanning 关闭。

公开历史补丁、当前跟踪文件及工作区差异的常见私钥头和 GitHub/AWS/Stripe/Google/Slack/Azure 凭据格式扫描未命中。宽泛的密钥赋值扫描会把工作流中 Nexus Secret 到签名器环境变量的映射识别为误报，故不将其计为泄漏。上述扫描有明确模式范围，不构成所有凭据格式的穷尽证明。

发布和更新配置只使用 Nexus 信任根，不回退信任 Argus 上游密钥。尚无 Nexus 专属签名密钥、公钥或 Cloudflare 项目/凭据，因此保持发布门禁关闭，不签名、不推版本标签、不发 Release、不部署网站。绝不复用 Argus 上游密钥、域名、SignPath 或 Cloudflare 项目。G6 工作树保留其独立未提交改动，未修改。

完整 `pnpm test` 曾有 4 个 Windows `uninstall-smoke` 用例子进程返回 101，整体未通过；本轮发布适配定向测试通过，未重跑全量套件。提交前完成定向测试、差异检查与凭据模式复扫。

## 2026-12-17 Task 1.22 发布身份适配进展

已将 Nexus 更新配置扩展为独立发布身份来源，声明 `Argus Nexus` 产物前缀与 `nexus` 更新说明键。发布脚本、产物验收、发布工作流和下载说明现使用 Nexus 文件名。签名工作流只引用 Nexus 专属 Secret 名称，并仅将签名变量注入预构建签名器步骤。更新验收脚本读取 Nexus PQ 策略，运行时更新说明解析按活动身份在 `argus` 与 `nexus` 命名空间间隔离。

发布配置在缺少 Nexus minisign 公钥时明确拒绝签名检查和发布验证，且不读取 Argus 上游公钥作为回退。配置仍为空 minisign 公钥、空 ML-DSA 公钥列表并要求 PQ 签名，因此发布不可用。发布/更新相关 Node 定向测试 42 项通过；Rust 信任根、`nexus` 更新说明键和带空格产物路径测试通过。全量 `pnpm test` 有 4 个 Windows 卸载器冒烟用例未通过，子进程返回 101；本次改动未涉及这些卸载器文件。完整发布构建和 Windows 安装验收尚未运行。

GitHub `worlt/argus-nexus` 当前为 PUBLIC，唯一仓库变量 `NEXUS_DISTRIBUTION_ENABLED=false`，没有 Actions secrets。Secret Scanning 为 enabled，开放告警 0；non-provider pattern scanning 为 disabled。代码签名条件仍缺少 Nexus 专属私钥与对应公钥。网站工作流脚本仍引用 Argus 域名/Cloudflare Worker，未发现 Nexus 专属 Cloudflare 项目或令牌，因此不得启用部署。

G6 独立工作树 `target/worktrees/g6-nexus-20261212-bcc19ba4` 继续保留，不覆盖或修改。

## 2026-12-17 Task 1.22 仓库已公开

按用户明确要求，`worlt/argus-nexus` 已于本日切换为 PUBLIC。提交 `9496f8ab` 已推送，当前 `main` 与 `origin/main` 同步。公开前对完整 Git 历史补丁和当前跟踪文件进行常见凭据正则扫描，未发现匹配。GitHub Secret Scanning 已启用，当前告警为 0；平台 non-provider patterns 状态仍为 disabled，扫描结论有此限制。

公开仓库仅发布源码与历史，不表示 Nexus 发布渠道可用。分发门禁 `NEXUS_DISTRIBUTION_ENABLED=false`，无 Actions secrets；网站门禁未开启且无 Cloudflare 凭据。更新信任配置保持 fail-closed。发布产物身份、工作流 secret 映射、Argus 域名/Cloudflare 引用尚未完成 Nexus 专属适配。尚未签名、发 Release 或部署网站，不应推版本标签来触发发布。

## Task 1.22 最新续办进展

已建立独立 Nexus 更新信任配置资源 `resources/nexus-update.json`。Nexus 更新验签路径现在只读取该资源，并校验 schema 与 Nexus 产品标识，不再从 Argus 的 `resources/app.json` 获取信任键。密钥字段目前为空，且 ML-DSA 签名设为必需，故更新保持拒绝状态。没有生成或复用生产密钥。

定向测试通过：Rust Nexus 上游密钥隔离测试 1 项；Node 发布/更新验签测试 19 项；资源 Biome 检查、改动文件 rustfmt 和 `git diff --check` 通过。全仓库 `cargo fmt --all --check` 被多处已有差异阻断，未修改无关文件。

发布身份适配与完整敏感信息审计仍待完成。发布脚本/工作流仍有 Argus 产物命名和上游 secrets 引用，网站仍有 Argus 域名与 Worker 配置。Distribution 变量保持 false，仓库仍私有。本轮对 Nexus 后续提交补丁运行的常见凭据模式扫描未命中，但未完成覆盖全部历史的凭据审计，因此不公开仓库、不启用发布或部署。

## 2026-12-17 Task 1.21 范围收尾与 Task 1.22 发布准备

用户已明确授权代理自主执行公开仓库、签名、GitHub Release 与网站部署，不需要逐项再次确认。Task 1.21 按用户接受的范围收尾，可由现有托管 Windows 运行器安全执行且能增加证据的验收已完成。拆分令牌交互桌面、不同版本降级和 PawnIO 硬件等环境专属项继续如实列为未覆盖，不阻塞进入后续任务。原 coverage 的 `fullTaskAccepted=false` 保持不变，Task 1.21 不宣称全矩阵通过。具体证据和限制见 [Task 1.21 验收矩阵](ACCEPTANCE-1.21.md)。

Task 1.22 的当前外部状态已核实。Nexus 远端为 `worlt/argus-nexus`，当前私有且无 Nexus Release。变量 `NEXUS_DISTRIBUTION_ENABLED` 为 `false`，没有可用的 Actions secrets。应用运行时的 Nexus 更新信任根为空，Nexus 公开链接仍未配置。发布工作流仍使用 Argus 命名、Argus 上游发布说明/代码签名策略，SignPath 配置属于上游 Argus；网站构建和 Cloudflare Worker 配置仍指向 `argustask.com` 及上游仓库。故当前不能安全打开发布开关或直接运行发布/部署流程。授权已经明确，剩余阻塞是发布链适配与真实 Nexus 签名/Cloudflare 账户资源。

下一步应先完成 Task 1.22 的本地发布身份与信任链适配及拒绝路径测试，再检查公开 Git 历史与文件内容，之后按既有授权公开仓库。真实代码签名和网站部署需先核实能否取得 Nexus 专属 Authenticode/SignPath 与 Cloudflare 资源；不得复用 Argus 上游凭据或域名。`origin` 和 `upstream` 并存，GitHub 命令需显式指定 `worlt/argus-nexus`。

## 2026-12-17 Task 1.21 最新验收

GitHub Actions `49987134175` 在提交 `edf8b8c77561bf3ba48db4a07f128c496be79ac1` 上完成特权验收与 coverage 汇总。该次运行复用已验证包 `49771818266`，安装矩阵及 live-tests 按范围跳过。报告制品为 `task-1-21-privileged-49987134175` 和 `task-1-21-coverage-49987134175`。

新增跨账户共享服务场景通过。真实 `--argus-nexus-uninstall-prepare` 因第二账户仍持有有效 Nexus 授权而返回共享引用状态 `536870945`，授权记录保留且共享服务保持 `RUNNING`。移除临时账户和授权后，最后引用解除，后续服务清理通过。覆盖范围仅为共享引用保护，不代表跨账户任务授权撤销或多副本撤销矩阵完成。临时账户名长度导致的 `49986724955` 失败是测试夹具错误，修正后本轮通过。

本轮同时复核服务更新失败恢复，SCM 错误 `1058` 后旧服务映像恢复且服务回到 `RUNNING`；系统 IFEO ACL 拒绝写入时原值、结构化错误状态和恢复工具均保留，恢复 ACL 后重试清理成功。

GitHub Actions `49983378945` 在工作流提交 `0e7d94b1b18735dbd670d53957ed9c30a830a799` 上完成新增特权场景，特权验收及 coverage 汇总作业通过。该次运行复用已验证安装包 `49771818266`，跳过已完成的构建、安装矩阵和 live-tests，只执行特权验收。报告制品为 `task-1-21-privileged-49983378945` 与 `task-1-21-coverage-49983378945`。

新增系统层 IFEO 恢复失败注入通过。临时运行器的 IFEO 注册表 ACL 在恢复期间拒绝写入，产品退出码为 1；报告确认原值仍在、结构化失败状态已写入，且 `taskmgr-recovery.json`、`argus-taskmgr-recover.exe`、`argus-taskmgr-launcher.exe` 恢复工具均保留。测试恢复 ACL 后，产品恢复命令成功，IFEO 清除、失败状态移除。相同报告还确认 Nexus 服务安装、运行、更新、授权修复和删除通过，任务管理器 UI 完成就绪握手，启用前/启用后的他方 IFEO 值均得到保护。

运行 `49983378945` 的 `coverage.json` 仍将 `fullTaskAccepted` 记录为 `false`。真实不同版本降级、安装/维护失败恢复、多账户/多副本撤销、交互式 UAC 拆分令牌桌面、卸载 UI 显式清理选择和 PawnIO 双服务硬件仍未验收。运行 `49971026814` 的受限令牌数据清理命令通过，但运行账户仍属于 Administrators 组，且没有操作卸载 UI。其余历史失败仍按原记录保留。

本轮只为新增的系统层 IFEO 故障条件运行一次特权验收，没有重跑旧矩阵。Task 1.21 部分通过但未完成。未发布 Release、未签名、未部署网站。

本轮新增数据清理命令级集成证据：`data-cleanup.json` 记录受限子进程退出码 0，Nexus 漫游与本地数据已删除、自定义历史保留、目录联接已移除且外部目标未变。测试夹具仅在确认运行器用户数据目录原本不存在时创建。该子进程禁用了管理员组成员资格与管理特权，但其账户 `runneradmin` 仍属于 Administrators 组；这不是标准账户交互登录验收，也没有操作卸载界面的显式清理复选框。临时标准账户任务撤销测试独立通过，不能推导为普通账户数据清理通过。

失败运行 `49785176322` 的计划任务结果 `267011`、无产品清理报告，以及 `49781813394` 的 Known Folder `0x80070005` 均保留为历史失败，不被本轮成功覆盖或改写。当前不需要本机账户或机器配置变更，也不再启动重复 Actions。

**当前状态** Task 1.21 已取得部分真实验收证据但完整验收仍未完成，coverage 保持 `fullTaskAccepted=false`。本轮补测新增系统 IFEO 恢复失败、服务更新失败恢复和跨账户共享服务引用证据。真实不同版本降级拒绝、安装器维护失败恢复、跨账户任务授权撤销与多副本撤销、交互式拆分令牌桌面、卸载界面显式清理选择及 PawnIO 双服务硬件场景仍未验收。数据清理命令已有受限令牌证据，账户类别和交互界面边界继续保留。未发布 Release、未签名、未部署网站。

## 2026-12-16 最新进展：数据清理验收受运行器限制

提交 `2145863a` 已推送至 `origin/main`。新增代码修正清理目录逐级打开时的权限请求：上级目录只要求可经过，目标数据目录仍要求列目录；原有链接安全检查保留。`argus-service` 的自定义历史保留/外部目标保护定向单测 1 项通过，改动文件格式、工作流 YAML、内嵌 PowerShell 语法及 `git diff --check` 通过。

Actions `49771818266` 使用该提交重新构建当前安装包，构建成功；特权服务、任务管理器 UI 握手、IFEO 冲突保护和服务清理通过。数据清理验收后续多轮尝试均没有取得通过证据。最新运行 `49785176322` 改用 Windows 任务计划程序启动临时普通账户脚本，但未生成报告，任务结果为 `267011`；临时账户和配置文件清理通过。此前 `49781813394` 在 Known Folder API 返回访问拒绝 `0x80070005`。原运行器账户已有数据仍受保护，没有被触碰。报告见 `task-1-21-privileged-49785176322` 制品。

运行 `49769560683` 在更早的工作流提交上失败于清理命令启动，运行器已清理并取消其多余 live-tests 作业。其后 `49771818266` 明确关闭 live-tests 和其他安装场景，只重新构建并执行特权场景。没有将这些失败运行记为通过。

已尝试凭据启动和计划任务登录两种方式，均未能使产品清理命令得到有效执行。临时账户和资料清理通过。停止重复尝试，避免继续消耗 Actions。代码权限调整已有定向单测通过，但真实集成检查未通过，不能宣称修复验收通过。Task 1.21 仍未完成，coverage 为 `fullTaskAccepted=false`。合适的版本降级包、拆分令牌交互桌面、PawnIO 硬件等也受环境限制。未发布 Release、未签名、未部署网站。Direct3D 专项已收口。

## 2026-12-16 Task 1.21 补测合并通过

提交 `34baa9eb` 已推送到 `origin/main`。GitHub Actions `49749310035` 在提交 `34baa9ebc6d28296a1ed62f53ad881aee74a03f2` 上 8 个作业全部成功。原 9 项安装目录冲突继续通过，并新增真实目录联接目标用例，安装器以拒绝码 `5` 拒绝，标记内容不变、无卸载项、临时目录清理成功。

特权报告确认 IFEO 启用前遇到他方 Debugger 时拒绝接管；Nexus 启用后把 Debugger 改成他方值，再执行恢复，报告确认该值原样保留。随后恢复本轮 Nexus 设置并正常清除 IFEO。任务管理器 UI readiness handshake、特权服务安装/更新/授权修复/删除也通过。前一轮 `49744191466` 因验收脚本误要求安全无操作必须返回非零而失败，失败记录保留；修正断言后的本轮通过。

coverage 仍为 `fullTaskAccepted=false`。当前主要未覆盖项为不同版本降级、显式数据清理界面、安装器维护失败恢复、跨账户任务授权撤销与多副本撤销、交互式 UAC 拆分令牌，以及需要真实硬件/服务条件的 PawnIO 双产品冲突。系统层 IFEO 恢复失败和一条跨账户共享服务引用路径已在 `49987134175` 覆盖。标准账户独立撤销与 live-tests 的跳过项仍按制品报告区分。未发布 Release、未签名、未部署网站，Direct3D 专项保持收口。

针对可在托管运行器验证的数据清理路径，已把真实安装后的正式 Nexus 数据清理命令加入同一特权验收作业。场景使用预先确认不存在的当前运行器账户数据目录，检查普通 Nexus 数据删除、自定义历史保留、目录联接本身移除且外部目标不变，并清理本轮夹具。本机对应的 `argus-service` 清理单元测试 8 项通过，工作流 YAML 与新增 PowerShell 段落语法检查通过。该真实集成场景尚待本次推送后的 GitHub Actions 结果确认；卸载界面复选框点击本身仍未验收。

本轮汇总核对确认工作区干净，`origin/main` 与本地文档提交一致。直接查询 `worlt/argus-nexus` 后确认最近的 Task 1.21 Actions 仍是 `49749310035`，8 个作业全部成功。降级项进一步核对了工作流默认旧包运行 `49061972972`，但其产品版本与当前版本同为 `0.8.0`，不能证明版本降级保护。当前托管 Windows 运行器也不提供交互式 UAC 拆分令牌桌面或 PawnIO 专用硬件。重复启动相同验收只会重复已有证据，因此本轮不为制造活动而重跑；完整验收仍未完成，以上缺口继续如实保留。

## 2026-12-16 Task 1.21 Argus 用户数据目录保护修复通过

扩展后的 9 项安装目录冲突验收先在 GitHub Actions `49731159598` 中发现真实问题：安装器会拒绝 7 类目标，但错误地接受 Argus 的漫游和本地数据目录。该次运行整体失败，清理通过，失败记录保留。

修复提交 `b05e9b8a` 已推送。GitHub Actions `49735961532` 在提交 `b05e9b8a07f7a12f0a5a368025517ca20918a17c` 上 8 个作业全部成功。9 个真实安装器冲突场景全部返回拒绝码 `5`，原有内容保持不变、未生成 Nexus 卸载项、逐项清理通过。覆盖报告仍将 `fullTaskAccepted` 记为 `false`，未覆盖项见 [Task 1.21 验收矩阵](ACCEPTANCE-1.21.md)。Task 1.21 仍未全部完成。

本次特权报告还确认任务管理器替换后 UI 就绪握手完成，IFEO 已恢复、Nexus 服务已移除。live-tests 有 34 项通过；管理员运行器里的标准账户组和拆分令牌组各跳过 1 项，另一个临时普通账户的撤销测试通过。降级包、显式清理界面、链接目标和安装失败恢复、多账户/多副本、他方 IFEO 冲突/恢复失败、双服务 PawnIO 硬件冲突仍未完成验收。

## 2026-12-16 Task 1.21 补测过程记录

为减少重复运行，把目录联接安装目标拒绝、任务管理器 IFEO 启用前拒绝接管他方值，以及启用后被改写时保留他方值合并到同一次 Windows Actions 验收。测试只在临时运行器建立联接和写入 Task Manager 测试值，并清理本轮创建的项目。最终通过运行见本文件首节。

运行 `49744191466` 中，目录联接冲突、首次 IFEO 他方占用拒绝和任务管理器 UI 握手通过；特权作业因测试断言错误失败。恢复逻辑对已成为他方值的入口安全地执行无操作并返回成功，原测试误要求非零退出，因此未执行后来值核对。失败记录保留，更新脚本后在 `49749310035` 完整重跑通过。

当前没有合适的不同版本 Nexus 包、可交互 UAC 分拆令牌桌面或 PawnIO 双服务硬件环境。安装失败恢复和卸载清理界面也需要额外的受控交互/故障注入设计，不能靠静默安装报告代替。

## 2026-12-16 Task 1.21 冲突路径扩展的前置记录

已扩展手动 Windows 验收工作流的安装目标冲突场景，将检查范围从单一 Argus 安装目录扩为 9 种目标，包括 Argus 安装目录的子路径、Argus 特权/运行目录及 Nexus 特权目录，以及双方的漫游和本地用户数据目录。每个场景都会检查拒绝码、标记文件、Nexus 卸载项和临时文件清理，并只在确认目标原先不存在后创建测试内容。

该工作流改动已通过本机 PowerShell 语法解析、YAML 解析和 `git diff --check`，真实 Windows 安装器结果尚未取得。历史上只有 `C:\Program Files\Argus` 场景在运行 `49724532843` 实测通过；新增场景在新的 Actions 报告出来前均保持未验收。链接目标和安装失败恢复仍未加入本轮。

## 2026-12-16 Task 1.21 目录冲突实测通过

GitHub Actions `49724532843` 在提交 `84de66c6d7e505053ff46bea8e54193e3705deab` 上 8 个作业全部成功。首次安装、升级与普通卸载、Argus/Nexus 双产品并存、特权服务/任务管理器/IFEO、live-tests 和 coverage 均已执行。

新增的真实安装器目录冲突场景在临时 Windows 运行器中将 Argus 标准目录 `C:\Program Files\Argus` 作为目标，Nexus 安装器返回预期拒绝码 `5`。报告确认标记文件哈希及目录内容不变，没有创建 Nexus 卸载项，测试目录清理通过。报告见 `task-1-21-install-conflict-49724532843`。首次安装报告也通过，确认程序与卸载项创建成功、服务/管理员任务/IFEO/用户数据目录未变，卸载清理通过。此前 `49720166726` 两项安装作业因验收脚本错误给 NSIS `/D` 参数加引号而失败；代码 `84de66c6` 修正后重跑通过。失败运行保留为失败记录，不作为验收证据。

任务管理器 UI 就绪握手、IFEO 恢复及服务删除通过。升级报告确认不同构建覆盖、设置与历史保留、普通卸载后数据保留。live-tests 有 10 组、34 项通过。另以临时标准账户单独运行任务撤销测试并通过；管理员主体的标准账户测试组仍因权限条件跳过。拆分令牌测试仍因托管运行器没有启用 UAC 的交互式拆分令牌桌面而跳过。coverage 仍将 `fullTaskAccepted` 标为 `false`。

仍未覆盖已有 Argus 数据导入、适用于真实版本差异的降级拒绝、卸载界面显式数据清理、其他受保护/数据目录和链接冲突、安装与维护失败恢复、多账户/多副本撤销、他方 IFEO 占用与恢复失败，以及需要相应硬件的双服务 PawnIO 冲突。Direct3D 专项保持收口。本轮未发布 Release、未签名、未部署网站。

## 2026-12-16 Task 1.21 首次冲突验收的脚本故障记录

运行 `49720166726` 的首次安装和目录冲突作业因验收脚本给 NSIS `/D` 参数错误加引号而失败，该结果不作为产品行为的验收证据。提交 `84de66c6` 修正参数并添加默认目录检查与异常安装清理，后续运行 `49724532843` 已通过。完整结果见上方最新状态和验收矩阵。

## 2026-12-16 Task 1.21 前次托管运行器补充验收

当时 GitHub Actions 运行 `49713144262` 按提交 `df20de5cd3931793a57b0718294e0712d7f0759c` 完成，全部 7 个作业成功。新增的首次安装场景通过。报告确认 Nexus 程序与卸载项正常生成，安装前后特权服务、Nexus 管理员任务、任务管理器 IFEO 和 Nexus 用户数据目录保持不变，随后静默卸载与清理通过。报告位于 `task-1-21-first-install-49713144262` 制品。

该首次安装运行器没有预置 Argus 用户数据，且验收没有启动应用，因此只能确认安装过程没有启动数据导入，不能证明已有 Argus 数据的导入兼容性。其余原有流程也全部通过，包括构建、升级与普通卸载、Argus/Nexus 两种安装顺序、特权服务、任务管理器 UI 就绪握手与 IFEO 恢复。live-tests 中 10 组通过、34 项测试通过；原始标准账户组和拆分令牌组各保留 1 项跳过。另一个 Actions 临时普通账户的任务撤销测试通过，测试后账户删除。

为补上普通账户条件，工作流在 GitHub 一次性 Windows 运行器上创建随机临时本地账户，以该普通权限账户直接运行 `admin::task::tests::ordinary_user_revokes_tasks_without_runtime_directories`。报告 `task-1-21-live-49713144262/standard-account/summary.json` 记录账户已创建、测试通过、退出码为 0。测试结束后账户删除检查通过。密码只在临时运行器使用，未进入日志或制品。

之前两轮临时账户尝试分别暴露测试产物路径和账户名长度问题，均未将失败记为通过。修正后测试通过。托管运行器没有可交互登录的 UAC 分拆令牌桌面，因此 `tasks::tests::live_shell_helper` 仍跳过。coverage 真实报告 `fullTaskAccepted` 仍为 `false`。其余未完成项包括已有 Argus 数据导入实测、不同产品版本号降级、卸载界面显式清理、完整目录冲突与失败恢复、多账户/多副本撤销、他方 IFEO 冲突与恢复失败，以及需要特定硬件和双服务条件的 PawnIO 冲突。

本轮没有发布 Release、签名或部署网站。Direct3D 专项保持收口。完整证据见 [Task 1.21 验收矩阵](ACCEPTANCE-1.21.md) 和 Actions 运行 `49713144262` 的制品。

## 2026-12-15 Task 1.21 GitHub Actions 实际验收结果

修复提交 `42e88da0` 已推送到 `origin/main`。GitHub Actions `Task 1.21 Windows acceptance` 运行 `49557642113` 按该提交完成，构建、live-tests、升级、双产品并存、特权验收和结果汇总作业全部成功。托管运行器记录为 Windows 11 x64、管理员完整令牌、无拆分令牌，并且是可丢弃运行器。

本次修复让任务管理器 UI 副本显式接收并验证 Nexus 产品身份。特权验收改为等待启动器写出“readiness handshake acknowledged”，只有 UI 完成握手才通过。制品 `task-1-21-privileged-49557642113` 的报告记录任务管理器替换、UI 就绪、恢复 IFEO 和移除服务全部成功，`taskmgr.log` 中有对应握手完成记录。

构建当前 Nexus 与上游 Argus 包校验、同产品不同构建升级、普通卸载、Argus/Nexus 两种安装顺序并存均通过。live-tests 有 10 个组通过，共 34 项测试通过。标准账户组和拆分令牌组各跳过 1 项，因为运行器没有标准权限桌面令牌或拆分令牌。这两项不计为通过。

较早运行 `49547923656` 虽然 Actions 总状态显示成功，制品中的 `taskmgr.log` 实际记载 UI 在握手前以退出码 1 退出，旧脚本只检查到辅助进程出现而误报成功。该次结果不作为 UI 通过证据。运行 `49539237972` 的特权组曾失败。新运行的验收脚本已要求真实握手完成，`49557642113` 才是当前有效的任务管理器验收证据。

Task 1.21 仍未完整完成。coverage 报告也将 `fullTaskAccepted` 明确记为 `false`。未覆盖项包括独立标准账户与拆分令牌、可比较不同产品版本号的降级包、卸载界面的显式数据清理、完整目录冲突和失败恢复、多账户与多副本撤销、他方 IFEO 冲突及恢复失败、需要特定硬件条件的双服务 PawnIO 冲突。未创建凭据，未签名、发布 Release 或部署网站。Direct3D 专项保持收口。

本机验证包括完整 Release 构建、`argus-service` 二进制检查、任务管理器握手定向测试、27 项 Node 定向测试和 `git diff --check`。完整 `argus-service` 测试中 295 项通过、25 项忽略、1 项失败；失败为目录固定测试 `folder::tests::missing_components_inside_program_files_are_assessed`，单独重跑仍复现，与本次修改文件无关。全仓库 `cargo fmt --all -- --check` 也报告多处既有文件格式差异，本次改动行已手工按格式整理。

## 2026-12-15 Task 1.21 验收矩阵与报告判定补齐

继续完成电脑端可推进的准备，新增 [Task 1.21 验收矩阵](ACCEPTANCE-1.21.md)。逐项区分升级、特权和 live-tests 现有入口覆盖的流程与尚需真实环境补证的双产品、冲突、恢复失败、多账户和传感器场景。三个入口跑通也不能单独代表整项任务完成。

修复 `scripts/lib/live-tests.mjs` 的结果解析。此前有最终汇总行时，明确标为 `ignored` 的测试也会被计为通过。新增回归先复现误判，再保留 `ignored` 结果，所在组按已有全通过条件判为失败。相关四份 Node 测试共 27 项通过、0 失败、0 跳过，未运行任何实机测试入口。

改动的五份文档通过 `pnpm docs:lint`，其中全库 docs 引用检查覆盖 1,463 个文件。`git diff --check` 通过。未重跑完整构建或无关测试，未暂停开发自动重建。

本轮只读复核 argus-lab 默认配置仍不存在，`ARGUS_LAB_CONFIG`、`ARGUS_DISPOSABLE_MACHINE` 和 `GITHUB_ACTIONS` 均未设置。未创建凭据、查询或操作 VM，未改真实服务、任务、IFEO、驱动或系统设置。沿用已有 NSIS 缺失记录，没有生成安装包。Direct3D context 快照专项保持收口，未修改或复测其代码。Task 1.21 三项验收条件仍未完成，等待提供真实可丢弃 Windows 环境。保留全部既有改动，不提交、不推送、不发布。

## 2026-12-15 Task 1.21 电脑端验收准备

只读盘点确认 Task 1.21 的产品逻辑、安装模板、卸载边界、服务归属、管理员任务、IFEO 恢复和 PawnIO 冲突保护已有实现与定向测试。实际安装/升级/卸载、真实 SCM 服务、管理员任务、系统 IFEO 和双服务传感器并发仍需要可丢弃 Windows 环境。

补齐了 `scripts/lib/machine-smoke.mjs` 的活动身份派生。`IDENTIFIER`、卸载项路径、服务名和受保护目录不再固定使用上游 Argus 值；`privileged-smoke.mjs` 现在按当前活动契约定位 Nexus 服务和受保护目录。新增测试覆盖当前 `nexus` 身份的正式标识、卸载项、服务名和目录。

电脑端实际检查：`corepack pnpm exec node --test scripts/tests/machine-smoke.test.mjs scripts/tests/bundle.test.mjs scripts/tests/nexus-identity.test.mjs` 20 项通过；`machine-smoke.mjs`、`privileged-smoke.mjs`、`upgrade-smoke.mjs` 的 Node 语法检查通过。NSIS 编译器未在持久 PATH、常见安装位置或 `C:/E/dev-tools` 找到，因此只完成模板和纯逻辑检查，没有生成安装包，也没有运行安装器。

本机没有 `ARGUS_LAB_CONFIG`，默认 `C:/Users/worlt/.config/argus-lab/config.json` 及其配置目录不存在；`ARGUS_DISPOSABLE_MACHINE` 和 GitHub Actions 标志均未设置。没有创建凭据、查询或控制 VM，也没有伪造 VM 证据。当前开发机仍不具备可丢弃环境资格，Task 1.21 保持未完成。

## 2026-12-15 Direct3D 绑定快照归属补全

扩展 `ARGUS_GPUI_CONTEXT_DROP_SNAPSHOT=1` 的只读快照。renderer owner 候选登记图表滤镜 64 字节 `params` buffer、滤镜 shader、DSV 底层纹理，以及 renderer 持有的 shader、sampler、blend、depth-stencil 和 rasterizer 状态对象。DirectComposition device、target、swap visual 使用独立 owner 前缀。快照汇总分别报告三类候选数量，并逐条输出候选 COM identity 与类别；context 绑定日志区分资源绑定与状态对象绑定。

VS/PS 的 D3D11.1 constant-buffer 查询使用 `VSGetConstantBuffers1` / `PSGetConstantBuffers1`，记录 firstConstant 与 numConstants；其他阶段仍记录基础 constant-buffer 绑定。DSV 底层纹理由 `DirectXResources` 明确持有，以便按 canonical COM `IUnknown` identity 与 DSV `GetResource` 结果比较。getter 返回的接口只保存在快照局部变量中，函数返回时释放；不保留 getter 引用，也不更改 context 状态。

`cargo check --locked -p argus --bin argus` 通过；`rustfmt --edition 2024 --check --config skip_children=true` 对本轮调整的 `context_bindings.rs`、`chart_composition.rs`、`argus_renderer.rs` 通过；`git diff --check` 通过。对 `directx_renderer.rs` 整文件执行 rustfmt check 会报告已有改动附近的格式差异，本轮没有格式化该文件以免改写既有工作区内容。没有调用 ClearState、Flush、解绑 API，也没有连接或操作设备。运行时 owner 命中仍需后续隔离快照验证，本轮不把候选登记表述成运行时匹配证据。

滤镜 owner 与 DSV/`om-dsv` 的运行时 COM identity 命中属于专项诊断证据，不是 Argus 正常运行或本阶段产品可用性的门槛。当前电脑的 `AMD Radeon 780M Graphics` 没有在 Windows 图形设置中显示硬件加速 GPU 计划，已有隔离结果也没有形成可复用的 `supported=true` 图表准入样本。因此暂不继续追逐 HAGS、驱动或其他电脑环境，不修改注册表，不把缺少滤镜命中证据写成产品缺陷。已有 context identity、DSV 候选、只读 getter 和共享 context 安全边界结论继续有效。

## 2026-12-15 极轻量后台 · 运行恢复与 renderer drop 身份验证

完成隔离电脑端验证，结果目录为 `target/native-validation/steps-hardware-acceleration/`，步骤汇总为 `target/native-validation/steps/summary.json`。使用内层仓库开发构建和独立测试窗口，切换硬件/软件渲染并恢复到硬件，步骤通过、进程退出码 0、前台违规 0；没有操作普通桌面设置或设备。

诊断日志中同一 PID `35420`、主窗口 HWND `13831294`、构建身份 `057f4187ae7d798ced4791f75c187629d3cb843e` 出现 6 组完整恢复链。每组 `gpu-recovery-request`、成功的 `gpu-recovery-reply` 和 `phase=recovery` 的 `gpu-first-present` 具有同一 `requestId`，编号 1–6 均一一对应。恢复应答约 22.247–27.272 ms，恢复后首次成功提交约 54.883–77.537 ms。被测 `target/debug/argus.exe` 的 SHA-256 为 `82b810bcf3bfe95236a0951eb6facbbe8050dfd94001735fd364accf1f49bab8`，窗口探针 `target/release/argus-window-probe.exe` 的 SHA-256 为 `5feadcfedd2332fc232dd86bb738fb76c4d2f1e7a7584fee4d4fc68a1ab698db`。这里的 `buildId` 标记编译时读取的 Git HEAD；由于工作区有未提交改动，二进制 SHA-256 用于区分本次实际执行的文件。日志证明恢复请求、应答和恢复后首次成功提交的身份闭合；这些是软件/硬件适配器切换触发的设备替换恢复，不是人为模拟设备移除。

同一进程和构建中，辅助窗口 HWND `135791408` 有成对的 `gpu-renderer-drop-begin` 与 `gpu-renderer-drop-end`，中间记录 context drop 快照及 3 个 binding。VS/PS slot 0 的 64 字节对象归属显示为 `other-hwnd=0xd30c7e:global-params-buffer`，对应另一个仍存活窗口；65536 字节 slot 1 仍为 `unmatched`。这提供了共享 context 在一个 renderer 销毁时绑定着另一个窗口资源的直接运行时样本，也进一步说明不能在单窗口销毁时无条件清空共享 context。快照只读，没有解绑、ClearState 或 Flush。

本次硬件加速步骤首次遇到录制目录含空格时探针解析失败，随后修复了步骤脚本与探针对带引号录制路径的处理，再次构建探针并完成验证。结果目录保留两次验证记录，最终通过结果及日志为该目录中的 `results.json`、`logs/argus.log` 和录制帧。此前编译检查仍基于本轮诊断代码；本次额外检查包括窗口探针 release capture 构建、`cargo fmt --manifest-path tools/window-probe/Cargo.toml --check`、Node 语法检查和隔离窗口步骤。

因此，恢复事件的身份关联和 renderer drop 起止事件已由运行时证据证明。共享 context 的安全单窗口解绑边界仍未证明，65536 字节对象归属仍未明；不加入解绑逻辑，也不据 `ByteWidth` 推断 GPU 实际分配量。

## 2026-12-15 极轻量后台 · 存活窗口绑定交接复测

在独立 Desktop 中使用同一开发构建和 `ARGUS_GPUI_CONTEXT_DROP_SNAPSHOT=1`，先保持主窗口存活，再连续 4 轮启用并关闭桌面监控 renderer。每轮销毁快照使用同一个 immediate context，待销毁 renderer 的 VS/PS slot 0 绑定到存活主窗口的 `global-params-buffer`，VS slot 1 绑定到存活主窗口的 `batch-buffer-0`。对应描述分别为 64 字节和 65536 字节，两个 COM identity 在 4 轮中各自保持一致。

每轮销毁后，存活主窗口都完成了关闭前和关闭后的布局检查，共 8 个 `ui-layout` 结果。探针 `startup-result` 为 `exitCode=0`、`foregroundViolations=0`，4 组 `gpu-renderer-drop-begin` 与 `gpu-renderer-drop-end` 成对。原始输出保存在 `target/native-validation/context-handoff-main-live-2026-12-15.log`，编排脚本为同目录下的 `context-handoff-main-live.mjs`。

这组证据证明单窗口 renderer drop 时共享 immediate context 可能正持有另一个存活窗口的两个 constant buffer。它加强了不能使用全局 `ClearState` 或按槽位猜测解绑的边界，但没有证明对待销毁窗口资源做定向解绑是安全的，也没有证明释放绑定引用等同于释放 GPU 分配。因此继续保持只读诊断，不加入解绑、`ClearState`、Flush 或其他运行时释放逻辑。

## 2026-12-14 极轻量后台 · 共享立即上下文对象审计

只读诊断现会记录 immediate context 身份，并将每个 renderer 的候选资源集合与同一 `DirectXDevices` 中其他存活 renderer 比较；不调用 Set、ClearState 或 Flush。renderer 在创建、绘制、恢复和挂起后发布集合。

重新构建 release 主程序和探针后，独立 Desktop 中桌面监控启用、关闭并退出，结果为 `exitCode=0`、`foregroundViolations=0`。扩展关联结果在 `target/context-drop-object-snapshot/probe.stdout.association.jsonl`，不是归档结果。

待销毁 renderer 的 VS CB slot 0 与 PS CB slot 0 是同一 COM identity，`ByteWidth=64`，并匹配该 renderer 的 `global-params-buffer`；登记到 1 个其他存活 renderer、11 个其他 owner candidates，其他集合没有该 identity。VS CB slot 1 的 `ByteWidth=65536` 仍为 `owner=unmatched`。没有记录到待销毁 renderer 可识别的 SRV、OM target、IA vertex buffer。`ByteWidth` 是缓冲描述大小，不等同于实际 GPU/驱动分配量。

这首次证明 64 字节 constant buffer 属于正在销毁的 renderer，但仍未证明共享 immediate context 上单独解绑不会覆盖其他窗口状态，也未证明 65536 字节对象归属。因此没有加入解绑、`ClearState`、Flush 或其他运行时释放逻辑；后续继续只读验证状态交接边界。

## 2026-12-14 极轻量后台 · 强制合成位图释放

问题在隔离实例中稳定复现：强制 `ARGUS_GPUI_COMPOSED_PRESENT=1` 后，旧发布构建连续重建让 GPU 本地驻留累加。原归档中四轮为桌面监控关闭 74.39 → 290.70 MiB、开启 79.89 → 260.93 MiB。使用原 SHA-256 为 `3b3e0030…` 的发布程序，各跑两轮并将隐藏驻留延长至 60 秒，关闭组分别停在 74.64、146.40 MiB；开启组停在 79.89、139.89 MiB，第二个样本至 60 秒仅回落到 139.39 MiB。等待没有令累积值恢复。

基于实验构建的单变量对照中，只提交仍附有位图的合成设备不会降低占用；释放持有该窗口内容的 DirectComposition visual/target，再在同一合成设备提交释放事务，关闭组于驻留观察后归零，开启组两轮均约 20.89 MiB。未切换共享 Direct3D 设备或适配器，也未添加等待 GPU 空闲。

修复已进入发布构建 `29e5e200837edd69f4d3ba7073cde62455d00b5e2a71cd0b630ff7951d477b1b`。仅在显式强制合成路径、窗口暂停绘制资源时，按窗口释放其 DirectComposition 对象并提交释放；默认交换链路径及共享设备、适配器选择、故障回退与恢复首帧行为未改。新增 `gpu-composed-release` 窗口诊断事件。

同一 SHA 的无诊断隔离交替组中，桌面监控开启三轮 GPU 本地驻留约 19.89、20.14、19.89 MiB；关闭三轮于隐藏稳定采样均为 0。额外各跑两轮并隐藏 60 秒：关闭组各轮约 0；开启组为 22.21 与 22.71 MiB，长驻期间未继续增长。后台采样、隔离历史、测试目录清理均通过。诊断开关组额外检查每个被重建窗口均成功提交首次画面，并在下一窗口打开前记录合成释放事件。

`scripts/tray-rebuild.mjs --check-gpu-growth` 在强制合成模式下对每轮无诊断 GPU 本地占用设 8 MiB 增长上限；配合 `--hidden-seconds=60` 检查延迟回收。完整命令、样本及实验构建保存在本地 `archives.local/2026-12-14/p3-composed/`。结果覆盖本机和该尺寸，不是不同 Windows 驱动或显卡的普遍保证。

同一修复版在未设置 `ARGUS_GPUI_COMPOSED_PRESENT` 的默认交换链路径又做了四轮无诊断复测：桌面监控关闭组四轮均为 0 MiB，开启组四轮均为 16.89 MiB；四轮均通过 8 MiB 增长检查，客户区仍为 1750×1190、168 DPI。旧版的负向门禁也按同一脚本复跑：强制合成且关闭监控时 227.49 → 453.26 MiB，开启监控两轮 80.14 → 140.14 MiB，均按预期失败。

窗口诊断脚本现在按“关闭请求到下一次唤醒”划分生命周期，而不是只按 `shown` 事件推断；因此可处理 HWND 重用、首次提交早于探针观察、回退路径没有位图，以及进程退出时最后一个窗口未走暂停释放。新增的脚本单元测试覆盖这些边界和 8 MiB 阈值。诊断复测中的两轮新版隔离实例均退出 0、前台违规 0，合成释放事件各有 2 条。

Node 26.13.1 下，279 项非卸载脚本测试通过；针对性生命周期/GPU 门禁测试、文档链接检查、Rust 格式检查及 `cargo check --locked -p argus --bin argus` 通过。全量 Node 脚本测试 284 项中 280 项通过，另 4 项卸载冒烟测试在此主机缺少 PowerShell 7（`pwsh`）时回退到 Windows PowerShell 5.1，测试辅助程序均退出 101；无关的卸载实现保持不变。完整输出保存在本地归档。

同一批默认交换链 A/B 还暴露下一处待定位的常驻内存差异：托盘、任务栏和历史配置不变，桌面监控关闭/开启各四轮，窗口隐藏 10 秒后的私有提交中位数为 35.01/87.03 MiB，默认堆提交为 25.10/37.73 MiB，GPU 本地为 0/16.89 MiB；私有工作集仅为 8.49/10.46 MiB。此前按 HWND 记录的监控交换链约 559,944 字节、绘制缓冲约 148,224 字节、图集页约 262,144 字节，明显不足以单独解释本组约 52 MiB 私有提交差值；这些跨接口指标不可相加，不能把差额直接归因给桌面监控或驱动。组件归属补测及本次源码所有权追踪见下文，精确分配对象仍待对象级证据。

## 2026-12-14 极轻量后台 · 图形资源所有权源码追踪

依据提交 `dcb556b1` 及前述组件归属证据，本轮只检查桌面监控窗口和直接持有者的源码，没有重放归档结果、重复性能对照或运行窗口生命周期场景。

- `src-gpui/src/frontend/monitors.rs` 的 `open_desk_monitor` 通过 GPUI 打开独立窗口；`DeskMonitor` 保存该窗口的 HWND、读数、曲线及布局测量状态。停用时 `sync_desk_monitor` 调用 `window.remove_window()`，并清理有界的 DirectWrite 文本宽度缓存。
- `vendor/gpui-pre-windows/src/platform.rs` 的 `WindowsPlatformState::directx_devices` 持有平台级 `DirectXDevices`。创建窗口时 `generate_creation_info` 克隆这组 COM 接口；`attach_gpu` 在平台启动时创建设备，平台还管理 vsync 与设备故障恢复。因此设备、适配器、DXGI factory 和立即上下文具有跨窗口共享的生命周期。
- 每个 `WindowsWindowState` 都创建独立 `DirectXRenderer`。其窗口级资源包含 swap chain、render target/view、深度视图、图集、绘制缓冲、DirectComposition 对象及图表/滚动缓存；渲染器的 `devices` 字段则克隆平台共享的设备接口。GPUI `Window` 自己持有 `sprite_atlas` 的 `Arc` 克隆，生命周期也绑定该窗口。移除窗口后窗口对象和渲染器进入销毁路径，渲染器成员随结构体释放；主窗口及仍在工作的 vsync/其他窗口继续持有平台设备。
- `DirectXRenderer::drop` 只在 debug 构建报告 live objects，没有显式清理共享立即上下文。渲染器会把 render target 绑定到共享 context，并绑定 shader resource views；源码显示 resize 路径会解除 render target 绑定，但销毁路径没有同类解除步骤。因此共享立即上下文是一个可能继续持有最近绑定对象引用的具体所有者，当前证据不能确认它保留了哪些对象、多久或多少字节。对共享 context 调用 `ClearState` 会影响其他窗口，不能据此直接改动。
- 桌面监控渲染文件的线程本地 `WIDTH_CACHE` 上限为 512 项，关闭监控时显式清空。桌面 HWND 销毁时 hover 模块清掉该 HWND 对应的 spots、pointer 和 hovered 状态。没有发现桌面监控视图或图集通过全局资源缓存长期持有 GPU 对象。

该所有权链说明共享设备本身是平台级资源，不能在桌面监控窗口关闭时释放；单窗口渲染资源由窗口渲染器持有，但共享立即上下文可能延长部分绑定资源的引用期。现有提交、堆和 GPU 计数不能进一步指出约 52 MiB 差异对应的具体 COM 对象或分配。清空共享立即上下文可能影响同一设备上的其他窗口，源码与既有生命周期证据没有证明清理安全，也没有对象级实测依据。本轮不改运行逻辑，不运行新的场景诊断或性能测量。桌面监控相关分配的精确对象归属仍未解决，后续应先取得可区分共享 context 保留对象与单窗口资源的对象级证据，再判断是否存在安全释放点。

## 2026-12-14 极轻量后台 · 常驻提交归属补测与验证收尾

以发布程序 SHA-256 `29e5e200837edd69f4d3ba7073cde62455d00b5e2a71cd0b630ff7951d477b1b`，通过隔离窗口探针做 4 轮组间对照；各组都以探针观察到的 `windowGone` 为主窗口生命周期边界，计划隐藏 10 秒，并保持监控窗口自己的可见读数。此前所称“隐藏 10 秒”对应 `usage.extended.seconds=10`，实测 `atMs` 通常比对应 `windowGone` 晚约 10.0 秒；不是关闭命令之后的固定墙钟 10 秒，也不是首次 `shown` 起算。详细逐轮结果在 `archives.local/2026-12-14/p3-composed/attribution-*`。

| 组件组（4 轮） | 10 秒扩展采样私有提交中位数 | 私有工作集中位数 | 默认堆提交中位数 | GPU 本地中位数 |
| --- | ---: | ---: | ---: | ---: |
| 托盘（无桌面监控、无历史） | 34.06 MiB | 约 7.5 MiB | 约 24.1 MiB | 0 MiB |
| 托盘 + 历史 | 34.42 MiB | 约 8.1 MiB | 约 24.6 MiB | 0 MiB |
| 桌面监控（无历史） | 86.69 MiB | 约 9.6 MiB | 约 36.96 MiB | 17.39 MiB |
| 桌面监控 + 历史 | 86.97 MiB | 约 10.1 MiB | 约 37.3 MiB | 17.39 MiB |
| 无桌面 + 任务栏 + 历史 | 34.98 MiB | 约 8.5 MiB | 约 25.2 MiB | 0 MiB |
| 桌面 + 任务栏 + 历史 | 87.56 MiB | 约 10.2 MiB | 约 37.8 MiB | 17.39 MiB |

对照支持桌面监控与约 52.6 MiB 私有提交差值相关；仅开启桌面监控的组也能复现约 52.6 MiB 的私有提交差，且伴随约 12.7 MiB 默认堆提交和 17.39 MiB GPU 本地读数差。私有工作集差约 2 MiB。历史开关的单项差值在这些短样本中约 0.3–0.4 MiB，未支持将历史曲线留存视为主要来源。私有提交、默认堆和 GPU 计数有重叠且不等价，不能相加；采样也不能证明默认堆变化就是桌面监控的独占对象。诊断组的 `gpu-memory` 在 HWND 0 的共享设备创建时记录到瞬时增量，稳定期共享本地 GPU 读数仍约 17 MiB；不能据此将整段私有差分归为共享设备或驱动。当前没有一个可安全释放且已证实为闲置的单项分配，也没有证据支持关闭/降级用户启用的窗口、改变适配器选择、缩短历史或干预共享设备 Trim，故本轮不改运行逻辑，保留这些保护和回退行为，后续若追到具体所有者再实施。

将 `scripts/tests/verify.test.mjs` 恢复为 `762aa9b0` 的原始覆盖断言后，测试揭示实际有 `fixture-history`、`settings-unread-observation`、`tray-restore-view`、`tray-surface` 四个步骤没有任何来源映射。分别补入 fixture sampler、updater observation 和托盘/窗口源规则，并同步更新源→步骤预期；没有削弱覆盖。`node --test scripts/tests/verify.test.mjs` 15 项通过。全量脚本测试（Node 26.13.1）中其余 279 项通过；4 项卸载冒烟用例在本机缺少 PowerShell 7（`pwsh`）时退回 Windows PowerShell 5.1，卸载模拟辅助程序退出 101，按原样记录，未改卸载测试或逻辑。`cargo check --locked -p argus --bin argus` 通过；全仓 `cargo fmt --all -- --check` 仍报告多处已有格式差异，不做无关格式化；性能文档 lint 通过。

最终脚本 `tray-rebuild.mjs --check-device` 分开验证强制 DirectComposition 和默认交换链路径，各 2 轮，程序退出码均为 0。强制合成组 4 条 `gpu-composed-present`、2 条 `gpu-composed-release`，按两个暂停释放窗口分别先释放后重开且每个窗口首次成功提交；默认交换链组 4 条首次提交，不出现合成释放事件，符合路径边界。诊断样本不与性能组混算。所有结果归档在本地证据目录，不操作用户桌面或真机。

## 2026-12-13 极轻量后台 · 主窗口销毁后的桌面监控对照

基于 `047d307d` 的 release 构建 `3b3e0030208d058ce5f9e426171dbee61c7d3fda30552fb2acb0f7bae248feb1`。隔离探针 `WM_CLOSE` 后核对 `windowGone`，同进程重开，客户区 1750×1190、168 DPI。固定实时采样、1 秒托盘负载、替身任务栏内存与隔离历史，仅切换 CPU 桌面监控。14 个有效实例共 30 次恢复，前台违规 0，托盘写入、后台读数、历史增长和测试目录清理检查通过。

### 无诊断性能组

默认路径每轮新实例，关开、开关、关开三对。每轮后台 30 秒，连续 29–30 个观察样本。下表取主进程中位数，内存单位 MiB，各列不可相加。显示和布局从发出重开请求起算。

| 桌面监控 | 7.4 秒私有提交 | 30 秒私有提交 | 私有工作集 | 总工作集 | GPU 本地 / 非本地 | 显示 / 布局（ms） |
| --- | --- | --- | --- | --- | --- | --- |
| 关 | 46.66 | 34.52 | 8.43 | 15.88 | 0 / 0 | 152 / 218 |
| 开 | 81.61 | 81.77 | 10.99 | 21.36 | 16.89 / 0 | 92 / 156 |

关闭组 GPU 本地从约 900 ms 的 13.39 降至约 7.4 秒的 0。三对关闭组均占用更低且冷恢复更慢。差值包含桌面窗口、共享设备及其他进程分配，不能归给单项，也不能当作改代码节省的内存。

### 诊断组

将计时从帧状态记账移到合成位图、图表安装、图表更新、完整图表帧和遮罩的画面 `Commit()?` 之后。无变化的更新、初始化、资源释放与失败不记。交换链仍要求 `S_OK`。探针按窗口生命周期检查首次提交一次，记录 `gpu-first-present`。下列为每组两次重建主窗口的结果，排除启动和桌面 HWND，单位 ms。

| 路径 | 关闭 | 开启 |
| --- | --- | --- |
| 交换链 | 75.981、87.739 | 81.416、79.355 |
| 强制合成位图 | 95.266、94.560 | 81.527、85.507 |

关闭组每次唤醒新建设备，默认路径 59.248、50.763 ms，强制合成 42.563、43.169 ms。开启组仅启动创建设备，桌面 HWND 持续复用，默认路径三缓冲 462×101，Subpixel 页 256 KiB，结构缓冲 148224 字节，批次页 65536 字节。设备计时与渲染器创建至首次提交的计时各自独立，后者不代表上屏或完整冷恢复耗时。

### 强制合成路径的独立复核

诊断组强制 `ARGUS_GPUI_COMPOSED_PRESENT=1`，关组约 7.4 秒 GPU 本地 74.39 → 146.15 MiB，开组 79.89 → 139.89 MiB。追加无诊断同进程各 4 轮，每轮后台 10 秒，独立于上表。强制合成关组 74.39、146.15、218.94、290.70 MiB，开组 79.89、140.39、200.39、260.93 MiB。默认关组均 0，开组 16.89、17.39、17.39、17.39 MiB。共享设备重建并不保证旧合成资源全部回收。四轮不足以判定永久泄漏。后续可检查 `release_hidden_chart_layers` 清空 `comp.flat` 后 visual 的内容引用与提交时机，做延长驻留及单变量验证。未修改设备保护、适配器、回退或刷新。

原始数据、日志、运行参数、复算脚本及 SHA-256 保存在内层 `archives.local/2026-12-13/p3-tray-ab/`。`diag-1-off` 因退出时重复检查末窗销毁而误报，保留并剔除，修正后用 `diag-3-off` 重跑。发布构建、脚本语法、定向格式与测量文档检查通过。

## 2026-12-13 极轻量模式 · 首次成功呈现与桌面监控交替对照

在 `vendor/gpui-pre-windows/src/directx_renderer.rs` 的 renderer 创建入口保存单调时钟起点；`argus_renderer.rs` 只在 `Present1 == S_OK` 后首次记录 `gpu-first-present`，DirectComposition 路径则在 `Commit` 成功并返回后记录同一事件。事件包含 HWND、`swap-chain` / `direct-composition` 路径和微秒耗时，仅在 `ARGUS_GPUI_DIAGNOSTICS=1` 时输出。遮挡及其他失败状态不算呈现成功。既有 `first_frame`、布局回执和帧工作回调均未用作替代。

用最终 release 构建和隔离测试身份完成关闭/开启交替，主窗口 1240×800，桌面监控 CPU 单项，任务栏监控关闭，进程页曲线关闭，每阶段 6 秒，预热 3 秒。顺序分别为开/关/开/关/开与关/开/关/开/关，各运行两次；速度测量关闭诊断。无诊断阶段的主进程 CPU 为 61–92 ms/s（开启）与 64–77 ms/s（关闭），工作集/私有提交在相邻阶段有重叠，未呈现出稳定 CPU 差值或可重复的内存净回收量。样本短且系统背景负载波动，不能据此宣称开关性能相同或有优化收益。

诊断运行按 HWND 确认每次开启创建独立桌面监控窗口；交换链为 462×101、三缓冲（559,944 字节图面），各窗口绘制结构缓冲 148,224 字节、批次页 65,536 字节。每次启用新建的 256×256 Subpixel 图集页为 262,144 字节，关闭时在对应 HWND 上出现释放事件。最终构建中交换链首次成功呈现样本约 68–88 ms；设置 `ARGUS_GPUI_COMPOSED_PRESENT=1` 的独立轮次也实际记录 `direct-composition` 成功事件，约 66–76 ms。诊断会逐帧记录绘制资源，因此不使用诊断轮次判读 CPU。结果位于 `target/native-validation/desktop-toggle-{e,f,g,compose2}/result.json`，交替步骤位于同目录 `desktop-toggle-*.json`。

没有新证据支持进一步优化。保留现有功能、共享设备保护、适配器选择、故障回退和刷新行为；未操作用户桌面或真机。

## 2026-12-13 第三阶段 · 冷恢复驻留量与监控刷新

原始证据已归档至 [`archives.local/2026-12-13/p3-recovery/`](../archives.local/2026-12-13/p3-recovery/)，含汇总脚本、设备探针源码、CSV、关键日志及 18 组对应隔离运行 `result.json`/应用日志。速度对照关闭诊断。`--exe=本地构建路径`、`--hidden-seconds=180`、`--recovery-seconds=120` 可与 `--components`、`--memory` 配合。

接续时确认 `b57c67dc`，`67824522` 单独提交上轮四份交接。`8b708dbb` 增加[延长观察和设备工作集诊断](../docs/development/performance.md#主窗口重建)。`6fb27e9c` 借用任务栏配置，复用行数组，直接拼接带标记的数值。保持读数换序、曲线、刷新、窗口保护、原适配器和约 3 秒等待。未在前台强制清空工作集。

### 冷恢复后保持开窗

旧版 `f0c6505e` 与上轮最终版 `0ddefe9e` 均开托盘负载、任务栏内存和历史，未开桌面监控，刷新间隔 1 秒。按旧、新各 1 轮观察 60 秒，再按新、旧各 1 轮观察 120 秒。诊断关闭，隐藏约 7.4 秒后恢复。表中为主进程私有工作集，单位 MiB。时间从布局应答算起，实际探针时间见各组 `atMs`。

| 组别 | 应答后 | 1 秒 | 10 秒 | 30 秒 | 60 秒 | 120 秒 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| chain 旧 | 39.09 | 43.63 | 45.92 | 50.43 | 53.83 | — |
| device 新 | 61.03 | 62.13 | 65.34 | 69.93 | 72.40 | — |
| device-120 新 | 57.62 | 60.19 | 64.64 | 67.71 | 70.23 | 67.89 |
| chain-120 旧 | 39.93 | 44.10 | 46.88 | 50.13 | 54.65 | 56.19 |

两组 60 秒差额分别为 18.57、15.58 MiB，第二组 120 秒仍差 11.70 MiB。旧版工作集也在增加，不能把差值缩小全部理解为新版释放。首组 60 秒私有提交为 105.58 → 105.49 MiB，第二组 120 秒为 107.26 → 104.81 MiB。未测得完全回落时间。

另用诊断构建 `554ad417` 做 4 轮冷恢复，设备创建两端工作集增加 17.23–17.37 MiB，私有提交增加 22.07–22.28 MiB。本轮最终开发构建 `fe7908b1` 另 2 轮为 22.38–22.41、27.23–27.34 MiB。两组适配器均为 1002:15BF。设备重建期间出现与额外驻留同量级的增长，包含其他线程，无法拆分运行库和驱动。诊断组不用来比较恢复速度。

### 设备创建与重复隐藏

独立 `reuse.cpp` 只创建设备，不开窗口。每组剔除启动首轮，后 8 轮每次释放设备和上下文、等待 400 ms。开启调试层时，新建工厂并取适配器与复用两种路径的准备中位数为 0.598、0.005 ms，`D3D11CreateDevice` 为 47.778、44.061 ms。关闭调试层为 0.630、0.007 ms 和 45.084、45.175 ms。开启调试层重新枚举组有一次创建设备耗时 1184.713 ms。复用未显示稳定的创建收益，未缓存适配器或改动回退路径。

`0ddefe9e` 另做 12 轮连续冷恢复，81 个观察区间样本。显示和布局应答中位数 155.5、219.5 ms，应答范围 215–260 ms。每轮约 7.4 秒 GPU 本地用量均为 0，私有提交中位数 54.04 MiB。恢复后工作集 58.15–68.22 MiB，隐藏早期句柄 1651–1660，GDI 为 59，USER 为 36–38。未见逐轮等量累积。另单轮隐藏 180 秒，179 个连续样本，私有提交 37.91 MiB，工作集 9.08 MiB，布局应答 473 ms。隐藏早段与编译及独立诊断重叠，不作为安静环境的速度基准。

### 全组件交替对照（6fb27e9c）

`0ddefe9e` 与 `fe7908b1` 开启桌面 CPU 监控，关闭诊断。下表为各组中位数，内存单位 MiB。句柄取销毁约 0.9 秒，内存取约 7.4 秒。

| 顺序与轮数 | 句柄 | 私有提交 | 私有工作集 | 默认堆提交 | 布局应答 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| 不同目录旧新新旧，各 6 轮 | 1686 → 1821 | 82.25 → 87.77 | 10.81 → 11.05 | 41.60 → 41.86 | 163 → 169 |
| 同目录新旧旧新，各 4 轮 | 1683 → 1683 | 88.90 → 89.46 | 11.23 → 11.48 | 48.01 → 47.95 | 169 → 170.5 |

两组每版分别 39、26 个观察区间样本。运行目录、文件名、顺序和系统负载均可能影响结果，无法单独归因。刷新路径省去了配置复制和中间容器，未测得全组件常驻量下降。`final-desktop` 两轮只有启动时创建设备，桌面窗口 462×101，字形页 256 KiB，首条绘制记录的结构缓冲区与批次页为 148224 和 65536 字节。这些容量不能与进程私有提交直接相加。

### 冷恢复阶段追踪补测

构建 `fe7908b1` 按 `tray`、快捷键、任务栏、通知各重复一次，共 8 轮；打开 `ARGUS_GPUI_FRAME_TRACE=1` 与 `--check-device`。前四轮快速重开，后四轮等待设备释放后冷恢复。布局应答中位数分别为 165.5 ms 与 212.5 ms。冷恢复四轮记录到的设备创建为 46.2–52.6 ms，主窗口回调中的平台阶段为 24.5–27.7 ms、视图构造为 8.5–9.5 ms、开窗总阶段为 61.5–66.8 ms。设备创建与窗口打开阶段存在并行/重叠，不能把两项相加，也不能据此把完整设备耗时从布局应答中扣除。该组启用了追踪与设备诊断，只用于定位，不用于无诊断性能基准；样本数也不足以证明 47 ms 应答差额稳定。

原始记录与哈希保存在开发者本地归档目录中，不随仓库分发。下一步应在不改变图形设备所有权的前提下，细分主窗口创建与首次有效呈现之间的 UI 线程工作，并分别量桌面监控关闭/开启时 GPU 资源的创建、持有和释放；目前没有证据支持异步缓存设备或主动 Trim 仍被窗口使用的共享设备。

## 2026-12-13 第三阶段 · 无窗口时延迟释放共享设备

`b7449aa1` 在 Windows 极轻量后台沿用主窗口关闭后约 500 ms 的进程内存清理，再等 2.5 秒复核退出状态、后台状态、设置和全部 GPUI 窗口。满足条件时通过 `App::request_windowing` 停止帧时钟并释放共享设备。再次关闭会取消上一次等待。短时重开、桌面监控或隐藏浮窗仍持有窗口时保留设备。下次开窗沿用原适配器请求。`b57c67dc` 增加[隔离检查](../docs/development/performance.md#按窗口跟踪绘制资源)。

### 设备开销的归属

先用同一个开发版 `f0c6505e` 全组件运行，顺序为硬件、软件、软件、硬件。逐次由应用日志核对适配器。设备创建两端进程私有提交增加 31.75–33.51、2.11–3.86 MiB，扣除默认堆提交变化后分别为 23.32–25.05、1.68–2.63 MiB。首次加载、采样与其他线程都会影响读数。主窗口销毁约 7.4 秒后，两种渲染路径的私有提交分别为 82.83–83.41、54.03–54.70 MiB。软件渲染仅用于隔离对照。

另用不含应用和采样器的 `device.cpp` 进程，分别记录创建 DXGI 工厂、选择适配器、调用 `D3D11CreateDevice`、等待、`Flush` 和 `Trim`、释放上下文与设备。四次启动都能启用调试层。两次硬件首建设备时，默认堆之外的增量分别为 21.43、21.70 MiB，软件为 0.23、0.23 MiB。硬件首轮常规修剪后私有提交未降，释放设备及上下文后下降 24.59、21.19 MiB，其中默认堆之外下降 16.55、16.16 MiB。证据支持硬件设备生命周期对该差额有显著影响，无法拆清运行库与驱动，更不能将应用最初观察到的 28–29 MiB 全部归给驱动。

### 最终版无窗口交替对照

开发版 `f0c6505e` 与 `0ddefe9e` 按旧、新、新、旧各 3 轮，使用相同的托盘负载、任务栏内存、历史和 1 秒刷新配置，两版均未启用桌面监控。诊断关闭，每版各 6 轮、39 个观察区间样本，每轮检查托盘写入、任务栏读数与历史增长。以下为主进程中位数，内存单位 MiB。较晚采样时两对进程的私有提交分别为 78.11 → 54.22、78.17 → 53.89。

| 采样时点 | 私有提交 | 私有工作集 | 默认堆提交 | GPU 本地用量 |
| --- | ---: | ---: | ---: | ---: |
| 销毁约 0.9 秒 | 83.41 → 83.55 | 3.00 → 3.33 | 40.12 → 40.13 | 14.39 → 14.39 |
| 销毁约 7.4 秒 | 78.14 → 54.05 | 9.05 → 8.85 | 39.77 → 28.72 | 14.39 → 0 |
| 重建应答后 | 104.88 → 104.69 | 45.18 → 65.16 | 50.77 → 52.01 | 58.39 → 58.39 |

约 7.4 秒时私有提交下降 24.09 MiB。显示 101 → 154.5 ms，布局应答 157 → 219.5 ms。重建后的私有工作集增加约 20 MiB，尚未核对其回落时间。早期试验 `bfec7b11` 在约 500 ms 即释放设备，另做各 6 轮对照，7.4 秒私有提交 78.44 → 39.28 MiB，应答 163 → 232.5 ms。为保留快速重开的设备复用，最终采用约 3 秒等待。该时间为工程折中，未确定最优值。

另按新、旧各 1 轮连续隐藏约 60 秒，各 59 个连续观察样本。旧 → 新，15 秒私有提交 77.54 → 38.61 MiB，30 秒 77.75 → 38.40 MiB，60 秒 77.59 → 38.39 MiB。60 秒私有工作集 9.73 → 8.97 MiB，布局应答 170 → 219 ms。缺少同等时长的重复样本和小时级证据，不能把这个差值当成物理内存降幅或全组件收益。

### 保护与验证

开发构建、改动文件 Rust 格式和脚本语法检查通过。诊断下 8 轮快速交互、另 8 轮快慢交替分组均通过，托盘、快捷键、任务栏、通知各覆盖设备保留和重建，核对搜索、选择、导航和通知对话框。全组件两组共 3 轮均只在启动时创建设备。无桌面监控时硬件 3 轮、软件 2 轮均在重建时创建设备，软件日志三次均选中软件适配器。22 组隔离结果退出和前台违规均为 0。内层 `archives.local/2026-12-13/p3-device/` 保存分组日志、原始结果、独立探针、汇总与脚本。开发重建暂停已解除。未在发行构建、真实显卡重置、适配器恢复失败或小时级反复开关下验证。

## 2026-12-13 第三阶段 · 首帧尺寸与重建峰值

`ce5eee21` 增加共享设备和交换链诊断。`ff456d98` 将首帧前的多次尺寸变化合并到绘制时。全组件开发构建从启动到 3 次重建，调整次数由 11 降至 5，主窗口 1750×1190、桌面监控 462×101，跳过 5 次 2136×1241 和一次 462×210。`traceA` 与 `traceFinal` 调整合计分别为 12.904、12.341 ms。旧版 5 次大尺寸调整各耗时 0.961–1.574 ms，调用两端的 GPU 本地用量相同，不能将三缓冲原始容量 30.34 MiB 当成节省量。两次共享设备创建的私有提交增加 36.50、37.58 MiB，默认堆提交增加 8.69、8.50 MiB，差额 27.81、29.08 MiB，创建后 GPU 本地用量均为 6.13 MiB。进程同时有其他线程工作。

关闭诊断，按旧、新、新、旧各启动一个进程，每个进程重建 4 轮，每版各 52 个观察区间后台样本。下表为主进程中位数，内存在隐藏约 7.4 秒时读取，单位 MiB。每轮核对显示次数、监控状态、托盘及历史写入。

| 组别 / SHA-256 前缀 | 显示 / 布局应答 ms | 私有提交 | 默认堆提交 | 私有工作集 | GPU 本地 |
| --- | ---: | ---: | ---: | ---: | ---: |
| base1 / 70968321 | 110 / 172.5 | 96.53 | 54.64 | 11.84 | 18.15 |
| new1 / f0c6505e | 102 / 173.5 | 82.94 | 41.80 | 10.88 | 18.40 |
| new2 / f0c6505e | 101.5 / 165.5 | 82.61 | 41.93 | 11.04 | 17.90 |
| base2 / 70968321 | 110 / 172.5 | 82.60 | 41.86 | 11.00 | 17.90 |

每版合并 8 轮，显示 110 → 101.5 ms，布局应答 172.5 → 172 ms。首组默认堆多约 13 MiB，保留全部记录，暂不认定省内存或加快恢复。

### 高频采样与负载

另用 `peak.mjs` 启动隔离探针，在发送重建请求前取得首个样本，约 1.5 秒内取 CSV 第二列私有提交最大值。第三列是进程生命周期峰值。下表为逐轮观测值，增量相对各轮首样本。每版仅一个进程。

| 组别 | 私有提交峰值 MiB | 增量 MiB | 最大采样空档 ms |
| --- | --- | --- | --- |
| peakA / Dbgnsc | 109.87、108.78、109.10 | 27.84、26.43、26.23 | 2.24、2.53、13.27 |
| peakB / XHNy7z | 111.70、110.87、112.84 | 29.17、28.07、29.99 | 2.43、2.62、2.73 |

峰值中位数 109.10 → 111.70 MiB，未见下降。采样可能错过短暂分配。另有编译重叠的新版 `load / MsKeDJ`，4 轮布局应答 145、682、179、163 ms。第二轮 255 ms 显示，再过 427 ms 应答，按采样时钟估算整机接近满载，最大空档 284.939 ms，120.10 MiB 仅是下限。探针与采样器起点有首包传递误差。该组不并入速度或峰值对照。

### 连续隐藏与回归

旧构建 `c8fb2f5e` 的 `p3-chain-long` 连续隐藏 738.353 秒，24 段，738 个连续样本，桌面和任务栏读数有效。全组件、历史开启、间隔 1 秒。作业私有提交 88.54–89.25 MiB，后半程私有工作集 9.83–10.56 MiB，CPU 0.080%–0.128%。主进程私有提交 87.20–87.91 MiB，GDI 固定 63。同进程重显 1240×800，应答 277.65 ms。期间有并行编译，尚无小时级或新版等长结论。

开发构建、普通与分数缩放、最大化和最小化恢复、`restore_render_target`、8 轮交互通过。重新核对 17 张桌面监控 PNG，均与 `p3-pages-new` 字节相同。各组退出及前台违规均为 0。原始结果、截图、程序摘要、工具与 `checked.log`、`compared.log` 在内层 `archives.local/2026-12-13/p3-chain/`。归档的 `compare.mjs` 按日志首行读取原始绝对路径，清理 target 后复算应按目录名映射到归档副本。

## 2026-12-13 第三阶段 · 桌面监控图集优化与按窗口诊断

从 `c7a601eb` 的干净工作区继续。`b96b5103` 把每个窗口第一张亚像素字形纹理从 1024×1024 缩到 256×256，RGBA 原始容量从 4 MiB 降到 256 KiB。首个字形任一边超过 256 像素时直接走原路径。写满后另开常规页，已有字形不搬移。其他图集、采样间隔、历史写入以及组件开关保持原样。字形多的窗口可能额外保留这张 256 KiB 纹理，不能把小窗口收益推到所有场景。

### 全组件交替对照

开发构建按旧、新、新、旧运行，每组 6 轮 `--components --memory`，每个版本各 12 轮，均在观察区间内记录到 79 个后台样本。旧版 `f3f232dd` 对应 `tray-rebuild-u2G9ba`、`tray-rebuild-FHRWal`，优化版 `de8ecca6` 对应 `tray-rebuild-f4g90L`、`tray-rebuild-eeiniW`。均为 1750×1190，开启桌面 CPU、任务栏内存、模拟托盘负载和隔离历史，刷新周期 1 秒。最后一组用保留的旧程序副本和本地探针脚本副本。两者的脚本只在可执行文件选择、相对路径与诊断事件保留上有差异。速度对照未开诊断。每轮显示一次，后台读数有效、序号递增、托盘与历史写入增加。下表为主进程中位数，单位 MiB，各列不能相加。

| 采样点 | 私有提交 | 私有工作集 | 默认堆分配 | 默认堆提交 | GPU 本地用量 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 关闭前，旧 → 新 | 118.36 → 112.31 | 46.61 → 45.26 | 45.53 → 45.51 | 52.27 → 51.76 | 66.05 → 62.55 |
| 销毁约 0.9 秒，旧 → 新 | 108.52 → 103.28 | 6.00 → 1.08 | 38.29 → 38.28 | 42.71 → 42.35 | 21.47 → 18.55 |
| 隐藏约 7.4 秒，旧 → 新 | 91.57 → 87.89 | 11.21 → 11.12 | 38.21 → 38.16 | 42.01 → 41.94 | 21.39 → 17.89 |
| 恢复后，旧 → 新 | 119.08 → 113.36 | 46.98 → 46.29 | 45.75 → 45.80 | 53.82 → 53.20 | 65.61 → 62.33 |

较晚隐藏点私有提交减少约 3.68 MiB，GPU 本地用量减少 3.50 MiB，GPU 非本地均为 0。两对私有提交中位数分别为 91.38 → 87.90、92.20 → 87.68 MiB。私有工作集早期波动大，较晚差约 0.09 MiB。默认堆已提交与已分配的差约 3.8 MiB，包含管理和复用开销，不能当成可直接释放的字节。默认堆变化很小，尚不能区分其他堆与驱动分配。未更换分配器，未遍历或强制压缩其他堆。

显示中位数 100.5 → 91.5 ms，布局应答 170.5 → 169.5 ms。只有两对进程，分别为 171 → 163 和 163 → 170.5 ms，不能认定恢复加速。两个版本的隐藏句柄中位数均为 1798.5，GDI 均为 63。`desk-looks` 的深浅主题、全部读数与不同样式共 17 张窗口截图逐像素一致，见 `p3-pages-base` 与 `p3-pages-new`。

### 按窗口核对图形资源

最初诊断见 `tray-rebuild-mLqfRM`、`tray-rebuild-qCcoIm`。`e2f5ae84` 在 `ARGUS_GPUI_DIAGNOSTICS=1` 下按 HWND 关联图集、交换链与结构化缓冲区，使用 `node scripts/tray-rebuild.mjs 2 --components --memory` 复测。`tray-rebuild-viFIUZ` 的两轮销毁都记录到主窗口的彩色、单色与覆盖遮罩页释放，分别为 4、1、1 MiB。桌面监控一直使用同一个 HWND，仅创建一张 256×256 亚像素页。释放事件表示应用放下资源引用，驱动实际回收时间另看进程计数器。

桌面监控交换链从 2136×1241 调到 462×210，最后为 462×101、三缓冲，按 BGRA 原始像素约 0.53 MiB。渲染目标直接取交换链第 0 块，不重复计算。稳定绘制时九个结构化缓冲区共 148224 字节，批次常量页 65536 字节。未计临时贴图、驱动对齐、CPU 暂存或其他缓存。主窗口重建时也先出现 2136×1241 的内部缓冲尺寸，探针看到的首次显示尺寸仍为保存值。`DirectXRendererDevices::new` 复用平台设备和即时上下文，`trim_idle_device` 在仍有可呈现窗口时返回。保留共享设备保护和三缓冲，未对仍在刷新的监控强制 Trim。

带诊断能力的开发构建 `c8fb2f5e` 另在关闭诊断时通过 `tray-rebuild-uNFAfx` 的 8 轮交互与 `tray-rebuild-UsuF5t` 的 4 轮全组件重建。后者 26 个后台样本，较晚私有提交中位数 88.11 MiB，布局应答中位数 163.5 ms。上述测试均退出 0、前台违规 0。开发构建、10 项 `directx_atlas` 测试、脚本语法、补丁统计及文档检查通过。`directx_renderer.rs` 的 `create_swap_chain_for_composition` 换行与 rustfmt 有差异，和 `c7a601eb` 逐项对比一致，保留原样。其余改动 Rust 文件格式通过。

### 全组件连续隐藏复测

两轮均用 `perf-native.mjs`，进程页 1240×800，预热 3 秒，`--components --history --background-interval 1000 --no-capture`。每轮连续 10 段各测 28 秒，包含段间探针等待。`summaries` 为测试作业内进程合计，另从 `mark` 按主进程 PID 核对。与上述反复重建分开统计。

`p3-pages-idle` 使用 `de8ecca6`，销毁至重显 308.579 秒，308 个连续样本，序号 11–318，托盘写入 10 → 313。作业私有提交 81.53–81.89 MiB，私有工作集 8.53–11.18 MiB，CPU 0.094%–0.115%。本轮与编译、截图等检查有重叠，重显后测量段整机忙碌率 95.83%，布局应答 1420.58 ms。保留这次慢恢复，不能仅据此确定原因。

`p3-pages-quiet` 使用 `c8fb2f5e`，未并行启动编译或窗口测试。销毁至重显 307.334 秒，308 个连续样本，序号 11–318，托盘写入 10 → 317。作业私有提交 81.54–82.09 MiB，私有工作集从 8.23 增至 10.47 MiB，CPU 0.083%–0.143%，最忙 GPU 引擎 0.020%–0.025%。只看主进程，私有提交 80.14–80.75 MiB，私有工作集 7.34–9.53 MiB，GPU 本地用量 15.39–15.89 MiB，句柄 1775–1788，GDI 恒为 63。布局应答 287.20 ms，重显后测量段整机忙碌率 65.11%。整机忙碌率统计时段在应答之后，两轮均无同负载旧版长测，无法据此判断长时间隐藏后的恢复速度变化。

两轮每段均确认主窗口不存在，后台桌面、任务栏状态有效，均在同一进程直接重显 1240×800，退出码和前台违规均为 0，测试数据根无残余文件。长测开启历史，历史增量由重建对照逐轮核对。两轮私有提交波动都小于 0.6 MiB，但私有工作集末值均高于首段。未确认工作集何时趋稳，未做小时级、发行构建或完整工作区验证。后续可先核对临时大交换链对开窗的影响，再做更长的工作集和非默认堆归属观察。

原始证据位于 `target/native-validation/`，结果、诊断、截图和汇总脚本另存于内层 `archives.local/2026-12-13/p3-pages/`。开发自动重建暂停已解除。未推送、发布或修改真实系统设置。

## 2026-12-13 第三阶段 · 尺寸对照、全组件长测与内存定位

`6fa3044c` 保存常规客户区尺寸，按原尺寸重建并记录开窗耗时。`2f620b40` 补齐组件选择和进程指标。`9bf3eed4` 增加仅测试实例响应的默认堆查询和 `--memory` 分时采样。产品继续保留用户启用的全部组件。开发构建通过，开发自动重建暂停已解除。原始数据位于 `target/native-validation/`，本地另存于内层 `archives.local/2026-12-13/p3-1820/`，含整理前的交接文件与补丁。

### 核对旧样本

- `p3-size-ab` 按旧、新、新、旧运行。旧版 `482f7bd6` 的重建显示为 1750×1190，需再调到 1240×800。新版 `65dfaf9c` 直接显示 1240×800。两对 `restoreReply.ms` 分别为 230.83 → 160.87、198.17 → 167.06。中位数 214.50 → 163.96 ms，约缩短 24%。仅两对，包含探针等待和布局应答。首次隐藏私有提交中位数 76.57 → 76.75 MiB，第二次 84.17 → 84.28 MiB，未见节省。四次退出码和前台违规均为 0。
- `p3-size-trace` 只有程序副本，日志停在预热。补测 `tray-rebuild-ngyqQq` 使用 `ARGUS_GPUI_FRAME_TRACE=1` 和 4 轮 `--interactions --memory`。剔除首次启动，平台开窗 20.33–23.16 ms、视图构造 10.95–12.18 ms，含两者的开窗总耗时 58.45–69.69 ms。跟踪结果单列，不与布局应答合并。
- `tray-rebuild-A6NdfJ` 未记录程序哈希。100 轮交互，显示与应答中位数 110、172 ms，前后各 20 轮隐藏私有提交中位数 74.73、74.98 MiB。`p3-validation-*` 中托盘、桌面、任务栏、桌面加任务栏首次把归属标记误计为历史内容，结果为 0 轮，不能用子进程退出码判通过。排除标记后 `p3-recheck-*` 四组通过。加上历史、托盘加历史及全组件共 7 种配置，均为 `482f7bd6`。其中 `tray-rebuild-7m7Rcd` 全组件 12 轮隐藏私有提交中位数 109.32 MiB，布局应答中位数 166.5 ms。

### 新增连续重建

`tray-rebuild-dqm9DD`（`718b0cc7`）运行 `node scripts/tray-rebuild.mjs 48 --components`，持续约 397 秒。49 次显示均为 1750×1190，48 个观察区间共计 301 个后台样本，桌面与任务栏读数有效、模拟托盘写入增加、每轮隔离历史增长。显示和布局应答中位数为 102.5、157 ms，应答 P95 为 174 ms。主窗口销毁约 0.9 秒后，前后各 12 轮私有提交中位数 109.32、109.79 MiB，句柄中位数 1787.5、1778，GDI 对象恒为 63。进程累计私有提交峰值保持 131.77 MiB。

### 默认堆与 GPU 对照

开发构建 `f3f232dd`，A 组仅在隔离配置中启用托盘、任务栏和历史，B 组再启用桌面 CPU 监控。按 A、B、B、A 各 3 轮运行 `--memory`，依次对应 `tray-rebuild-` 下的 `raej0U`、`6CV9Wu`、`j13Dkx`、`xrvlq4`。以下为各组 6 轮中位数，单位 MiB。堆和 GPU 由不同接口采集，不能与私有提交相加。

| 组别及采样点 | 进程私有提交 | 私有工作集 | 默认堆已分配 | 默认堆已提交 | GPU 本地用量 |
| --- | ---: | ---: | ---: | ---: | ---: |
| A 销毁约 0.9 秒 | 88.79 | 2.09 | 36.62 | 40.21 | 14.39 |
| B 销毁约 0.9 秒 | 108.93 | 0.36 | 38.17 | 42.19 | 21.39 |
| A 隐藏约 7.4 秒 | 83.47 | 9.52 | 36.55 | 39.94 | 14.39 |
| B 隐藏约 7.4 秒 | 91.87 | 11.12 | 38.08 | 41.73 | 21.39 |

`tray-rebuild-A1NdAQ` 同一构建另做 20 轮全组件复测，131 个后台样本。关闭前、销毁约 0.9 秒、隐藏约 7.4 秒和应答后的私有提交中位数依次为 118.40、107.87、91.67、117.57 MiB。较晚隐藏点前后各 5 轮为 91.16、91.85 MiB，私有工作集全程该点中位数 11.45 MiB。累计峰值始终 129.48 MiB，包含启动，无法单独代表一次重建的峰值。新增测试全部退出码 0、前台违规 0，未见峰值逐轮抬高。未做小时级压力测试、完整工作区测试或发行构建。

### 全组件连续隐藏两分钟

`p3-idle-183840` 使用 `f3f232dd` 和 `perf-native.mjs`，开启 `--components --history --background-interval 1000 --no-capture`，场景见本地归档的 `p3-idle-183840/idle.json`。进程页客户区为 1240×800。主窗口从销毁到同一进程再次显示间隔 124.325 秒。连续 6 段均报告主窗口不存在，125 个后台样本序号从 11 增至 135，桌面、任务栏状态均有效，模拟托盘写入从 10 增至 134。恢复直接显示 1240×800，布局应答 149.99 ms。退出码和前台违规均为 0，隔离目录未留下用户数据文件。

六个时段末的私有提交依次为 84.88、84.71、84.70、84.95、84.77、84.91 MiB，私有工作集 7.29–8.77 MiB。分段 CPU 占整机 0.097%–0.124%，最忙 GPU 引擎 0.022%–0.024%。本组只关闭一次，窗口尺寸、页面和重复重建组不同，不能据此计算延长等待带来的节省。

### 判断与下一步

较晚采样时桌面监控组多出约 8.40 MiB 私有提交、1.79 MiB 默认堆提交和 7.00 MiB GPU 本地用量。早期私有提交差距约 20 MiB，不能全部算作常驻。两组 GPU 非本地用量均为 0。`frontend/monitors.rs` 的桌面监控保留独立 GPUI 窗口，`vendor/gpui-pre-windows/src/platform.rs` 的 `trim_idle_device` 会在仍有可呈现窗口时跳过共享设备 Trim。主窗口释放后 `app_pump.rs` 等待 500 ms 再触发进程回收。默认堆的变化不足以解释后续十几 MiB 的回落。暂不能确定驱动、其他堆或映射各占多少。

下一步按窗口记录 `directx_atlas.rs` 的图集页尺寸、格式、数量和交换链缓冲尺寸，核对较晚采样点与更长静置后的用量。保留共享设备的可见窗口保护和所有组件。当前无依据强制回收在用资源或更换分配器。

## 2026-12-13 极轻量后台第三阶段 · App 生命周期

`afddae40` 接入主窗口销毁、后台监控状态交接和按需重建；`772b5940` 补充连续恢复、组件保活和陈旧 HWND 防护；`afe1de3b` 补齐探针控制说明。关闭到托盘会等待设置与偏好保存，记录页面、搜索、筛选、选择和导航状态，再释放主窗口。后台采样、已启用的托盘/桌面/任务栏监控、历史记录、规则、通知和唤醒通道继续由现有宿主运行。

隔离验收：`tray-rebuild-h8g5pz` 的 20 轮交互检查退出码 0、前台违规 0，观察到主窗口 21 次销毁；页面、搜索、进程选择及通知状态恢复通过。`tray-rebuild-GyQIKn` 的实时组件检查退出码 0，桌面与任务栏读数、托盘写入和历史增量均持续。开发重建暂停已解除；本仓库中未发现暂停标记文件。

未启用桌面或任务栏独立监控的交替性能对照 `target/native-validation/p3-speed-ab` 使用 `nexus-ab-p3-cold/argus.exe` 与 `nexus-ab-p3-resume/argus.exe`。20 轮交互验收的窗口显示中位数从 527.5 ms 降至 121.5 ms，布局应答中位数从 592 ms 降至 183.5 ms。另一组重复恢复实测中位数为 123 ms 与 184 ms，与该对照处于同一范围。

交替对照隐藏阶段进程工作集约 9.9 MiB，私有提交仍约 74–84 MiB；交替对照中销毁重建版本比旧版高约 6.5 MiB（两组隐藏阶段中位数约 80.3 MiB 与 73.8 MiB）。桌面监控单组件隔离样本的私有提交更高，但仅两轮且是在重建后采集，尚不能归因到单一资源。现有回收会释放主窗口交换链、合并默认堆空闲块并裁剪工作集；不强制回收仍在使用的渲染/监控资源。后续优先增加隐藏阶段的分组件私有提交采样，定位保活组件和重建开销，再根据稳定证据优化；不得关闭用户启用的组件。

架构与性能文档已通过 `pnpm docs:lint` 并提交为 `8f5bdd10`。新源码构建：`. 'C:/Users/worlt/.config/dev-environment/Use-ArgusBuildEnvironment.ps1'; cargo build --locked --offline -p argus --bin argus` 通过。`node --check scripts/tray-rebuild.mjs`、4 轮 `--interactions` 与 2 轮全组件 `--components` 均退出码 0；测试根已清理，前台违规为 0。

4 轮窗口重建后，所有主窗口均恢复到 1750×1190 客户区。显示耗时为 104–139 ms，布局应答为 171–199 ms。全组件两轮显示耗时为 73–76 ms，布局应答为 138–155 ms；桌面与任务栏采样序号持续增长，托盘写入与历史文件分别增加，增量为 296 与 949 字节。

脚本在隐藏 900 ms 后采集组件对照。全组件的私有提交为 108.4 与 118.5 MiB，峰值为 131.9 MiB，私有工作集为 0.56–1.28 MiB；只开托盘、只开桌面监控、只开任务栏的探索性样本显示桌面监控组私有提交最高（约 107–117 MiB），但尚未达到可归因的重复测量标准。保持该原生监控窗口的可见读数是当前私有提交主要热点候选；未关闭或降级用户启用组件。

以上为早期开发构建的短测。分组件对照和连续重建以本页最新记录为准。

### 补充样本与统计口径

48 轮全组件连续重建 `target/native-validation/tray-rebuild-dqm9DD` 使用程序 SHA-256 `718b0cc790f9f1e1a5ff8488d35435efa8041d52541d65932b36f3e462d0baf5`。销毁约 0.9 秒时，私有提交范围为 107.60–118.78 MiB，中位数 109.51 MiB。布局应答范围 122–188 ms，中位数 157 ms。这组没有采集 7.4 秒读数。

`9bf3eed4` 增加 `--memory` 后，程序 SHA-256 为 `f3f232dd3a5a85cdf9161f7d0da28c684a8ec5d174fa1642652c186a3820beb7`。同步记录的 16 轮包含上表 A、B 各 6 轮，另有仅桌面监控 `tray-rebuild-gUKNLL` 两轮（89.18、89.50 MiB）与全组件 `tray-rebuild-Qq4aZN` 两轮（89.74、90.30 MiB）。16 轮混合中位数 89.62 MiB 不能代表全组件。独立 20 轮 `tray-rebuild-A1NdAQ` 的较晚采样点默认堆已分配、已提交和 GPU 本地用量中位数分别为 38.33、42.37、21.14 MiB。

全组件初始私有提交高于稳定阶段；GPU 本地用量在窗口销毁后下降，后台阶段仍保留监控窗口所需资源，主窗口重建后重新上升。稳定阶段约 90 MiB 的私有提交不能由默认堆统计单独解释。尚未精确拆分 Rust 全局分配器、GPUI/DirectX 共享设备与桌面监控窗口的归属；现有证据不支持继续裁剪工作集或释放仍服务于用户启用组件的资源。

本轮另完成 100 轮交互恢复、7 种实时组件组合和 12 轮全组件重建复核，测试均使用隔离身份。开发重建暂停脚本返回“当前没有暂停”。下一步优先按相同构建重复各组件矩阵并采集全局分配器/图形设备资源；只有能保持读数和交互且重复降低稳定私有提交时才采用改动。

## 2026-12-13 产品名核对

`e7bb6ca0` 修复托盘悬停卡片和快捷面板、CSV 建议文件名、Windows 重新启动显示名、安装建议目录、MCP 工具说明与错误、启动日志和开发启动器。九语界面通过 `{product}` 显示产品全名，关于页分开列出维护者和原始版权。`pnpm i18n` 会检查误用的原版名。保留上游来源、原版导入、原版专用路径、历史资料与兼容标识。未改动上游网站、发布渠道或签名配置。

开发构建通过。九语各 3,115 个键、29 项 Node 和 40 项 Rust 定向测试通过。`tray-flyouts` 和 `about-links` 在独立临时根、模拟数据下通过，前台违规均为 0，测试文件已清理。已复核托盘标题和窄窗口署名。`git diff --check` 通过，服务层两个文件原有的 rustfmt 差异保持不变。未运行安装器，也未实测管理员快捷方式。后续可在一次性环境核对这两处。

## 2026-12-13 极轻量后台第三阶段：控制器与交互快照（历史记录，后续已完成）

在 `ae93a591` 的消息宿主提交之后新增 Host 级 `MainWindowController`：Show 优先于待处理 Toggle，重复 Toggle 合并；设置保存路径为普通写盘和热键事务登记唯一回执，成功/失败都完成回执，Host 可查询是否已 settle 与本次失败数。v1 `InteractionSnapshot` 限制文本长度并拒绝未知版本。关闭到托盘事件在 UI 线程捕获当前页、搜索、选中进程、进程视图和导航展开状态；下一次创建 `Desktop` 时恢复这些字段。没有调用 `remove_window()`，关闭仍按现有方式隐藏。

**检查：** `window_controller::tests` 3 项通过（请求合并、回执一次性完成/失败计数、快照版本/长度和 JSON 往返）；主程序 `cargo check --locked --offline -p argus --bin argus` 通过；隔离窗口步骤 `tray-page`、`tray-reopen` 通过，前台违规为 0；活动身份默认值兼容的 `shell::hotkey::tests::settings_unread_register_no_hotkey` 通过。控制器定向测试 3 项、主程序 `cargo check --locked --offline -p argus --bin argus` 与 `cargo build --locked --offline -p argus --bin argus` 通过；本次改动 Rust 文件格式检查和 `git diff --check` 通过。

**未完成门槛：** Show/Toggle 可排队但 GPUI 无窗口时还没有独立 App 消息泵消费它们；偏好后台保存及纯 UI 定时器尚未迁移；保存失败只记录 Host 计数并沿既有事件通知界面，没有关闭门禁；快照隔离测试没有重建真实 Desktop；后台组件持续运行组合未重新验收。因而没有销毁主窗口，也不允许在本轮后续步骤尝试销毁。长测和真实耗电仍待观察。

## 2026-12-13 极轻量后台第三阶段：采样与消息宿主接缝（历史记录）

从 `004a9b42` 继续。依赖盘点与拆分顺序见 [第三阶段路线](ULTRA-LIGHTWEIGHT-PHASE-3.md)。采样 probe 已改读 shell 发布的原子可见状态，采样线程不再保存/查询 main HWND；托盘浮窗及桌面/任务栏监控仍按原组合覆盖采样需求，没有改变采样类别或频率。

随后复用了原有进程级单实例隐藏 HWND 作为无 GPUI/渲染资源的 shell 消息宿主，并将单实例接收器提前到 `frontend::run` 的窗口创建之前安装，只安装一次。托盘图标回调 HWND、托盘卡片计时器、Explorer 重启和系统主题广播、任务栏监控 action、全局 `RegisterHotKey` 都改由该宿主窗口处理/注册。任务栏监控线程现将输入 action 投递到该隐藏 HWND。主窗口仍保留 WM_CLOSE、可见性、焦点/Blur 等自身处理。安装失败时回退到 main，并避免在 fallback 窗口重复安装同一 subclass。

这是一条**窗口句柄/消息目标解耦**，不是后台独立线程：隐藏宿主仍与 GPUI 共用 UI 消息线程；GPUI 默认最后一个窗口关闭即退出，tray/hotkey 恢复时仍依赖 `get_window("main")`，通知/偏好回执和 250 ms UI tick 仍绑定 Desktop。因此尚不支持销毁 main HWND。Host 现有合并唤醒队列但无窗口时尚无消费者；通知消费、保存 flush 和真实交互状态重建仍未完成。不能据此宣称关闭到托盘销毁/重建已经完成。

### 采样 HWND 解耦短测

**检查：** `shell::sampling_state_tests` 2 项通过；`cargo check --locked -p argus --bin argus`、`cargo build --locked -p argus --bin argus` 通过；窗口探针步骤 `tray-page`、`tray-reopen` 均通过，测试实例前台违规为 0、退出成功并清理临时目录。短测使用开发构建、1240×800、预热 5 秒、每阶段 10 秒、无历史、带帧观测，按“进程页→隐藏→进程页→隐藏”测量。旧 EXE SHA-256 `15f006de…`（`004a9b42`），新 EXE `dd05731c…`（采样接缝构建）。

| 隐藏阶段读数 | 改动前两次 | 改动后两次 |
| --- | --- | --- |
| 私有提交 MiB | 75.13 / 75.61 | 73.88 / 74.77 |
| 私有工作集 MiB | 3.91 / 2.25 | 3.73 / 2.20 |
| 总工作集 MiB | 14.33 / 11.02 | 14.18 / 11.00 |
| 进程 CPU %（按 16 逻辑处理器归一化） | 0.0096 / 0 | 0 / 0.0097 |
| 最忙 GPU 引擎 % | 0 / 0 | 0 / 0 |

改动前系统忙碌度 5.9–9.1%，改动后 25.4–75.8%；两侧各只有两个短隐藏样本。约 1 MiB 私有提交差值不能归因于读取路径替换，不能宣称是内存优化；前台帧/恢复段负载不同，没有建立有效恢复速度 A/B。真实电耗、长时间历史写入和所有组件组合仍待后续。

### 消息宿主短测（本地隔离实例）

基线使用 `target/native-validation/p2-final/argus.exe`（`004a9b42`，SHA-256 `15f006de34a39240543015df0ff60b8e5751eb2860733b0ba82bc76011506fde`）；改动后使用本工作树开发构建 `target/debug/argus.exe`（SHA-256 `4b02f93115448aa341faaa7c47565c1eeabcad9d71239eeb8f310e366c718af8`）。同用 `perf-native.mjs`，`--hidden --test --identifier`、1240×800、100% UI 缩放、预热 5 秒、四段各 10 秒（进程页/隐藏重复两次）、无历史，带自有窗口 WGC 帧观测。每个 EXE 单次进程中各有两个隐藏样本，不是多轮独立 A/B。

| 隐藏阶段 | 基线两次 | 消息宿主改动后两次 |
| --- | --- | --- |
| 私有提交 MiB | 73.63 / 74.57 | 73.48 / 74.61 |
| 私有工作集 MiB | 3.89 / 2.16 | 3.85 / 2.23 |
| 总工作集 MiB | 14.39 / 10.93 | 14.29 / 11.08 |
| 进程 CPU % | 0.0096 / 0 | 0.0193 / 0 |
| 最忙 GPU 引擎 % | 0 / 0 | 0 / 0 |

系统忙碌度基线 4.9–6.8%，改动后 4.9–7.7%。隐藏数据相近；小幅波动不能归因给消息迁移，也没有证明内存下降。WGC 首帧时间戳到 `restoring` 请求分别为 14.19 ms 与 15.32 ms，各只有一个恢复样本，且两边都保留原窗口和 HWND；这里只说明没有观察到明显恢复回归，不能代表销毁/重建速度或统计结论。5 组隔离步骤 `tray-surface`、`tray-reopen`、`tray-page`、`tray-flyouts`、`taskbar-hover` 均通过；未操作真实系统托盘或真实窗口激活。

## 2026-12-13 极轻量后台第二阶段

以 ec479b76 为基线。极轻量开关开启且主窗口实际隐藏时，释放备用帧、布局引擎、当前绘制场景、图集纹理、DirectComposition 合成树和 DXGI 交换链。隐藏时只记录尺寸，恢复后按新尺寸重建并整帧重绘。恢复绘制失败最多追加三次自动重试。保留当前输入分发树、控件状态、共享图形设备、GPUI 窗口和原生 HWND。未改采样策略。普通最小化和关闭极轻量开关沿用原策略。

本机开发构建，perf-native 实时采样，1240×800 物理像素，预热 5 秒，每段 12 秒，后台间隔 5 秒，无监控条，不捕获画面。p2-before 与 p2-final 依次为进程页、隐藏、恢复、隐藏、恢复。下表单位 MiB。

| 指标 | ec479b76 | 第二阶段最终构建 |
| --- | --- | --- |
| 隐藏私有分配 | 84.01 / 84.18 | 73.83 / 74.09 |
| 隐藏工作集 | 14.47 / 14.22 | 14.18 / 14.15 |
| 恢复私有分配 | 94.05 / 92.38 | 89.40 / 88.10 |
| 恢复工作集 | 58.96 / 57.71 | 64.52 / 62.80 |

无历史时两次隐藏的私有分配平均减少 10.14 MiB（12.1%）。隐藏全机 CPU 两版均为一次 0%、一次约 0.008%。恢复后工作集两次均较高。开发版短测存在波动，未测真实电耗或发布版。补入有限重试前的 p2-after 隐藏为 74.88 / 75.36 MiB。开启历史的单轮 p2-history-before 与 p2-history-after 隐藏私有分配 81.73 → 73.42，工作集 22.88 → 22.39，全机 CPU 0.032% → 0.040%。后者及 p2-warp 软件绘制恢复测试、p2-live 和 p2-tray 使用补重试前的构建。

新增 tray-surface 隔离步骤。p2-final-ui 与 p2-shot-base 的进程筛选和组件页恢复截图 2/2 逐像素一致。tray-page 的页面、对话框和筛选检查通过。p2-live 在主窗口关闭后捕获替身任务栏两次，CPU 23% → 85%，下载 35 → 134 KB/s，恢复成功。以上 UI 探针前台违规 0。Windows 渲染单测验证连续两次释放后资源为空，隐藏期间调整尺寸，重绘后视口和目标视图有效。

最终构建 view_replay 8 项、渲染定向测试 1 项、ui-smoke 的交互、快照和常规 retained 检查通过，前台违规 0。额外要求独立图表图层时，基线和新版均在进程页报告 missing filled chart visuals，本机未验证这条路径。

未销毁主窗口。frontend.rs 的偏好保存回执、通知和定时任务都经 spawn_in / update_in 绑定窗口，shell 通过 get_window("main") 定位主句柄。销毁前需分离这些任务、托盘消息和唤醒入口。尚未注入显卡重建失败，未实测真实托盘激活、长期循环或全部组件组合。

## 2026-12-13 极轻量后台第一阶段

组件 → 托盘新增默认开启的极轻量开关，沿用关闭到托盘设置。关闭或静默启动时请求 EcoQoS，隐藏后清理图表和预览缓存并收缩工作集。GPUI 主窗口仍存在。未开启监控条时不自动打开。历史关闭时根据桌面和任务栏指标合并所需硬件类别，动态托盘图标仍取系统数据。无采样需求时采样线程阻塞等待控制消息，界面定时器仍在。历史开启时保留系统和硬件汇总。活动进程观察、有效进程规则或打开托盘浮窗时保留完整采样。

本机开发构建通过。argus-app 198 通过、10 忽略，核心采集切换测试 1 通过，module-cycles 11 通过，九语各 3114 键。tray-page 通过。实时测试 ultra-live-on 在测试配置明确启用 closeToTray 后，关闭主窗口的两张替身任务栏捕获 CPU 6% → 3%，下载 1 → 7 KB/s，恢复成功，前台违规 0。首次脚本默认 closeToTray=false，关闭直接退出。隔离测试目录无遗留文件。

perf-native 开发版，预热 5 秒，无桌面或任务栏监控，托盘间隔 5 秒。ultra-final 每段 12 秒，进程页、隐藏无历史、恢复的全机 CPU 分别 0.532%、读数 0%、0.518%，工作集 72.56、14.18、56.75 MiB，隐藏私有分配仍有 81.90 MiB。ultra-final-history 隐藏 32 秒约 0.030%、23.18 MiB。另在隔离实例退出后清理前统计历史目录，ultra-size-12 与 ultra-size-72 含相同预热流程，总量 20554 与 24921 字节，相差 4367 字节，粗略线性外推约 6.3 MB/天。短样本受启动、对齐和索引影响，未测整天、实际磁盘写入量或电池功耗。未实测真实桌面激活、长期规则和观察、主窗口销毁重建。

更新时间：2026-12-13。

## Task 1.20：完成普通权限并存与导入验收（2026-12-13）

完成 **Task 1.20**，汇总并补齐已激活 `Argus Nexus` 主树上的普通权限并存与导入验收矩阵（详见 [验收矩阵](ACCEPTANCE-1.20.md)）：

- 架构回归修复：验收中 `module-cycles.test.mjs` 检出 `src-gpui` 的 `app_command` 与 `commands` 之间由设置导入回复类型引入的模块依赖环；已将 5 个纯数据结构（`UnitPreviewOutcome`、`SettingsImportPreviewReply`、`UnitCommitOutcome`、`SettingsImportCommitReply`、`SettingsImportUndoReply`）移回 `src-gpui/src/app_command.rs` 并由 `src-gpui/src/commands/settings_import.rs` 重新导出，同时清理 `commands.rs` 的未使用导入警告。
- 本地验收矩阵与证据汇总：新增 `nexus/ACCEPTANCE-1.20.md`，对照 `nexus/COMPATIBILITY.md` 逐项汇总身份与目录隔离、单实例锁竞争、托盘与任务栏附属窗口、快捷键/自动化/诊断隔离、自定义历史写入归属、设置/偏好导入事务、历史快照复制与只读查看、更新闸门与公开入口、以及九语与隔离窗口运行的实际证据，明确列出留待 **Task 1.21**（可丢弃环境安装/特权/IFEO/PawnIO）与 **Task 1.22**（独立发布渠道与签名）的未覆盖范围。

实际检查：

- `node --test` 定向隔离与依赖环测试（`nexus-identity`、`dev-data`、`owned-test`、`g6-evidence`、`module-cycles`）：36 项全部通过（0 失败）。
- `node scripts/i18n.mjs`：9 种语言各 3,112 键全部通过。
- `ARGUS_LOCALE=en-US cargo test --locked --offline -p argus-app --lib`：197 项通过、0 项失败、10 项忽略（覆盖身份、自动化、设置导入事务 8 项、历史快照 4 项及快捷键等）。
- `ARGUS_LOCALE=en-US cargo test --locked --offline -p argus --lib` 关键定向回归：67 项全部通过（`settings_import` 1、`history_snapshots` 1、`history::state::tests` 12、`updater` 41、`update_signature` 6、`shell::taskbar::identity::tests` 3、`classic_bar_` 3）。
- 主树开发构建 `cargo build --locked --offline -p argus --bin argus` 通过（0 警告）；`target/debug/argus.exe` 实际 PE 属性为 `ProductName=Argus Nexus`、`FileDescription=Argus Nexus`、`CompanyName=Argus Nexus contributors`、`LegalCopyright=© 2026 Argus contributors`、`ProductVersion=0.8.0+1738.g6487dbe`。
- 隔离临时根运行 `ui-shots.mjs task-1-20-acceptance tools/window-probe/steps/about-links.json` 通过：使用 `dev.worlt.argusnexus.test.task-1-20-acceptance`，6 张捕获与 1 项上游卡片点击断言通过，前台违规 0，临时根与测试目录已清理。

限制与边界：未在开发机运行安装器、未自行提权或访问真实用户配置/历史目录/服务/管理员任务/系统 IFEO/PawnIO；更新渠道保持 `Unconfigured`，未推送或发布。下一步进入 **Task 1.21（在可丢弃环境验收安装与系统集成）**（需先确认可用的可丢弃 Windows 环境），或按用户指示安排其他功能方向。

## Task 1.19：在历史页查看导入快照（2026-12-12）

完成 **Task 1.19**，实现提交为 `a0b7f47c`（`feat(ui): view and manage read-only imported Argus history snapshots`）：

- 宿主只读快照命令：新增 `src-gpui/src/commands/history_snapshots.rs`，并在 `app_command.rs` 与 `commands/dispatch.rs` 接线 `ListHistorySnapshots`、`ImportHistorySnapshot`、`RemoveHistorySnapshot` 及 5 个只读查询命令（`SnapshotHistoryRange`、`SnapshotHistoryPoints`、`SnapshotHistoryChannels`、`SnapshotHistoryFrame`、`SnapshotHistoryTable`）；所有快照读取均校验 `valid_tx_id` 与 `.argus-nexus-owner.json` 的 `purpose == "imported-snapshot"` 后直接调用只读 `app_commands::history_*`，不触发目录认领、修复、保留清理或格式重建；移除仅删除 Nexus 副本，来源保持不变。
- 历史页来源区分与只读查看：新增 `src-gpui/src/frontend/pages/history/snapshots.rs` 并在 `history/mod.rs`、`navigator.rs`、`picker.rs`、`tip.rs` 与 `settings/results.rs` 接通数据来源切换条（“当前记录”与各导入快照）、“导入 Argus 历史快照”目录选择、“移除快照副本”、只读说明条与内联错误提示；切换来源时清空缓存并附带 `PendingCommand` 快照标识丢弃跨源过期回复，确保快照与当前记录不合并日期、不混入实时进程或事件、不恢复实时观察或自动开始记录，且快照时钟定格于快照末时间戳。
- 九语本地化：在 9 种语言的 `locales/*/history.json` 补齐 21 组 `history.snapshot.*` 文案（覆盖数据来源标签、操作按钮、只读提示、提示条及全部本地化错误）。

实际检查：

- `ARGUS_LOCALE=en-US cargo test --locked --offline -p argus --lib history_snapshots`：1 项新增宿主生命周期测试通过（覆盖导入、列表、只读 range/channels/frame 查询、移除 Nexus 副本且原来源文件完整保留、移除后查询拒绝）。
- `ARGUS_LOCALE=en-US cargo test --locked --offline -p argus --lib history::state::tests`：12 项历史状态回归测试全部通过。
- `node scripts/i18n.mjs`：9 种语言各 3,112 键全部通过。
- 全部 13 个新增/修改 Rust 文件 `rustfmt --edition 2024 --check` 与 `git diff --check` 通过。

限制与边界：仅在临时目录运行宿主单元测试与历史状态测试，未运行实机桌面窗口截图核对，未访问真实用户配置/历史目录、服务、PawnIO 或安装目录；更新渠道保持 `Unconfigured`，普通权限并存与端到端导入验收留待 **Task 1.20**。

## Task 1.18：复制并校验历史快照（2026-12-12）

完成 **Task 1.18**，实现提交为 `1e55846c`（`feat: implement read-only history snapshot copy, verification, and recovery`）：

- 新增独立模块 `crates/argus-app/src/history_import/`（`mod.rs`、`snapshot.rs`、`tests.rs`），不修改 `argus-core` 写入或恢复路径，不对来源调用 `recover` 或 `move_records`。
- 来源定位与安全校验：支持直接历史目录或子目录 `Argus History`（均要求已有 `.argus-history` 标记，不递归扫描），拒绝符号链接/重解析点与来源/目标重叠或父子包含；使用只读 `FILE_SHARE_READ` 锁定标记与日文件，拒绝活动迁移标记（`.argus-history-copy` / `.argus-history-publish` / `.merge-tmp`）、未实现只读的观察文件（`watch` / `*.watch`）以及 v1/v2 等不支持格式。
- 暂存复制、校验与发布：仅复制白名单内 `YYYY-MM-DD.{hist,proc,roll,idx}` 到 `<imports_root>/staging-<tx_id>/history/`，逐文件校验 `ARGH\x03`/`ARGH\x04` 头部、字节数与 SHA-256，复制后写入 `.argus-nexus-owner.json`（`purpose = "imported-snapshot"`，与 `active-history` 彻底隔离）并经 `argus_core::history::range` 只读校验可读范围，通过后原子重命名发布并登记至 `snapshots.json`。
- 中断恢复与管理：提供 `recover_interrupted_snapshots`（仅清理本产品 `imports_root` 下未完成的 `staging-*` 目录，保留已发布快照）、`list_snapshots` 与 `remove_snapshot`。

实际检查：

- `ARGUS_LOCALE=en-US cargo test --locked --offline -p argus-app --lib history_import`：4 项新增单元测试全部通过（覆盖 v3 快照复制/范围校验/归属写入/来源哈希不变、`Argus History` 子目录解析、v2/迁移/观察/父子重叠拒绝、以及中断 staging 恢复）。
- `rustfmt --edition 2024` 与 `git diff --check` 通过。

限制与边界：仅在临时目录使用虚构采样与文件测试，未访问真实用户历史目录、服务、PawnIO 或安装目录；更新渠道保持 `Unconfigured`，历史页快照查看与管理入口留待 **Task 1.19**。

## Task 1.17：接通设置导入预览与撤销界面（2026-12-12）

完成 **Task 1.17**，实现提交为 `fc5125a5`（`feat(ui): wire settings import preview, per-unit commit, and undo dialog`）：

- 宿主命令接线：新增 `src-gpui/src/commands/settings_import.rs`，接入 `PreviewSettingsImport`、`CommitSettingsImport`、`UndoSettingsImport` 及对应强类型回复与本地化错误映射；设置与偏好各自返回独立提交/失败状态，不以总成功掩盖部分失败，提交与撤销后同步刷新内存设置、主题、语言与偏好。
- 界面与入口：新增可叠放弹窗 `src-gpui/src/frontend/dialogs/settings_import.rs`（`ModalKind::SettingsImport`），在设置页“数据”分组与首次启动向导首页提供显式“导入设置”入口，跳过导入可正常使用；弹窗内显式说明历史记录默认不包含，支持浏览/输入来源目录、预览差异、默认导入未保存项、已保存冲突项逐项勾选覆盖、按类别展示排除项，以及按单元独立显示结果与条件撤销按钮；布局采用 `flex_wrap`、`min_w_0` 与焦点管理以适配键盘和窄窗口。
- 九语本地化：在 `locales/*/settings.json` 补齐 39 组 `settings.import.*` 文案，覆盖九种语言。

实际检查：

- `ARGUS_LOCALE=en-US cargo test --locked --offline -p argus --lib settings_import`：1 项新增宿主命令测试通过（覆盖只读预览、部分失败独立上报及条件撤销）。
- `node scripts/i18n.mjs`：9 种语言各 3,091 键全部通过。
- 新增文件 `rustfmt --edition 2024` 与 `git diff --check` 通过。

限制与边界：未运行实机桌面窗口截图核对，未访问真实用户配置、服务、PawnIO 或安装目录；更新渠道保持 `Unconfigured`，历史快照复制与查看留待 **Task 1.18—Task 1.19**。

## Task 1.16：设置导入的允许清单与事务（2026-12-12）

完成 **Task 1.16**，实现提交为 `0a42b672`（`feat: implement allowlisted settings and preferences import transactions`）。新增独立模块 `crates/argus-app/src/settings_import/`，仅在 `SettingsStore::with_write_lock` 与 `preferences::with_write_lock` 留出最小写锁协调接缝：

- 只读限长解析（4 MiB 上限），不调用会改写或生成 `.bad` 的 `SettingsStore::load`，来源文件全程不变。
- 精确执行 `nexus/COMPATIBILITY.md` 的设置 10 项允许清单（含类型/范围校验）与偏好已登记键允许清单，排除 `window`、`historyDir`、全部 `update*`、`seenVersion`、`onboarding`、`migrations`、写入/外部副作用、机器相关及未知键；并在内存副本上保留 0.5+ 偏好迁移语义（未修改来源，也不复制 `migrations` 计数）。
- 设置与偏好作为两个独立单元提交与撤销：默认仅填充目标未显式保存的允许项，冲突项需显式勾选；提交前加写锁并复核来源与目标 SHA-256 哈希，在 `<imports_root>/<tx_id>/` 保存备份与事务记录后原子替换；重复导入相同内容为无操作；中断恢复仅处理本产品 `imports` 目录；撤销时若目标已发生变化则拒绝覆盖并保留备份；日志仅记录单元、数量与事务 ID，不输出原始内容。

实际检查：

- `ARGUS_LOCALE=en-US cargo test --locked --offline -p argus-app --lib`：193 项通过（含 8 项新增 `settings_import::tests` 用例）、0 项失败、10 项忽略。
- `rustfmt --edition 2024 --check`（全部 7 个新增/修改 Rust 文件）与 `git diff --check` 通过。

限制与边界：仅在临时目录使用虚构 JSON 测试，未访问真实用户配置、服务、PawnIO 或安装目录；更新渠道保持 `Unconfigured`，界面入口与命令层接线留待 **Task 1.17**。

## Task 1.15：激活完整 Argus Nexus 产品身份（2026-12-12）

经用户明确指令推进 Task 1.15，实现提交为 `99cced5c`（`feat: activate Argus Nexus product identity`）。将 `resources/nexus-identity.json` 的 `activeIdentitySource` 从 `upstreamManifest` 切换为 `nexus`，同步主树活动身份测试断言，同时保留双身份 fixture、上游发布路由/文件名兼容测试及 `Distribution::Unconfigured` 更新门禁。

实际检查：

- Node 定向测试 25 项全部通过（`nexus-identity.test.mjs`、`dev-data.test.mjs`、`owned-test.test.mjs`、`g6-evidence.test.mjs`）。
- Rust 定向测试全部通过：`argus-app --lib` 185 项通过（10 项忽略）、`app_resource_metadata` 5 项、`updater` 41 项、`update_signature` 6 项、`shell::taskbar::identity::tests` 3 项、`classic_bar_` 3 项；修改的 Rust 文件 `rustfmt --edition 2024` 通过。
- 主树开发构建（`cargo build --locked --offline -p argus --bin argus`，1 分 45 秒）与带捕获的 `window-probe`（1 分 19 秒）成功；`target/debug/argus.exe` 实际 PE 属性为 `ProductName=Argus Nexus`、`FileDescription=Argus Nexus`、`CompanyName=Argus Nexus contributors`、`LegalCopyright=© 2026 Argus contributors`。
- 隔离测试根运行 `ui-shots.mjs task-1-15-about tools/window-probe/steps/about-links.json` 通过：使用测试身份 `dev.worlt.argusnexus.test.task-1-15-about`，6 张捕获与 1 项上游卡片点击断言通过，前台违规 0，临时测试根已清理。

限制与边界：更新渠道保持 `Unconfigured`，未生成签名密钥、未启用 live、未访问真实用户配置/服务/PawnIO、未运行安装器、未推送或发布。下一步可推进 **Task 1.16：实现设置导入的允许清单与事务**。

## G6 仿任务栏读数布局失败排查与复测（2026-12-12）

从干净主树 `4fa75692` 接续，排查此前 `classic_bar_fits_whole_readings_and_restores_after_translation_on_either_axis` 在 `classic_tests.rs:159` 失败的原因。主树 `upstreamManifest` 下直接复现同一失败，诊断确认为本机 `168 DPI`（175% 缩放）下测试夹具将仿任务栏高度/宽度固定为未缩放的 `48` 物理像素（约 27.4 DIP），低于 `Curves` 样式双行曲线块所需最小高度，导致布局退化为单行文本、`tiles = 0`，并非 Nexus 身份回归。

主树提交 `16b2b0a0` 将 `src-gpui/src/shell/taskbar/classic_tests.rs` 中全部 96-DPI 逻辑尺寸统一按窗口 DPI 缩放（96 DPI 下数值不变），并同步至 G6 独立实验树。主树 `rustfmt --check` 与 3 项 `classic_bar_` 测试通过；G6 独立树（`activeIdentitySource = nexus`）3 项 `classic_bar_` 测试与 3 项任务栏身份测试均通过。仅改测试代码，开发 EXE（`48ebd340…`）、发行 EXE（`04f4f49f…`）与探针（`6493b88a…`）未变更。主树保持 `upstreamManifest`、`Unconfigured`，Task 1.15 与最终激活未完成；真实 Explorer 附着、真实采样/维护、历史页查询与强制终止后的 abandoned mutex 仍保留为后续范围。

## G6 发行 settings unread 隔离只读观测（2026-12-12）

从干净主树 `2ed4f085` 接续，先归档 G6 独立实验树 28 份实验源码、原差异、状态和旧发行 EXE（`e9b78ff6…`）。源码未改，复用开发轮定向测试；正常 `scripts/build.mjs` 包含辅助程序，完整发行构建退出 0、耗时 560.126 秒。新发行 `04f4f49f…`，开发 `48ebd340…`、探针 `6493b88a…` 不变。

开启/关闭两轮共四项窗口检查通过，确认 `developmentBuild=false`。磁盘写入 `updateCheck=false, closeToTray=true, theme=light` 并启动独占锁定后，实际宿主 `settingsUnread=true`、`settingsStartFailureRecorded=true`、`historyRecordingAllowed=false`、`savedUpdateCheck=true`，`disabledReasonKey=app.settingsUnread` 优先于 `updater.channelUnconfigured` 且与 `status.error` 一致；前端模拟 `ready`/`error` 不改变宿主观测，关闭开关返回 `null`。退出/前台违规均 0，两轮诊断日志均记录 `read settings` 警告且无 panic，导出 `settings.json` 哈希（`615ec086…`）与启动前完全一致，无 `.bad`/`.partial`。6 份导出哈希、四哨兵、测试目录、本轮两个临时根及 PID 清理通过；7 份主树受保护文件、28 份实验源码与差异、上游历史及 Git 保护复核通过。档案为外层 `archives.local/2026-12-12/g6/settings-unread-release-2ed4f085/`，详见 [G6 实际记录](G6-VALIDATION-RESULTS.md)首节。

主树 `upstreamManifest`、`Unconfigured` 不变，Task 1.15 与最终激活未完成。开发/发行两轮 `settings unread` 隔离只读观测均已补齐；真实采样/维护、历史页查询、真实任务栏、仿宿主读数布局失败和强制终止后的 abandoned mutex 保持待办。未运行全量测试，未创建开发重建暂停文件。

## G6 开发 settings unread 隔离只读观测（2026-12-12）

从干净主树 `6ecff08d` 新增 `test_settings.rs`（`ARGUS_TEST_SETTINGS_READ_PATIENCE_MS` 覆盖，限模拟快照、完整测试身份和绝对临时根）、`updater/observation.rs` 的 `disabledReasonKey` / `settingsStartFailureRecorded` / `historyRecordingAllowed` 只读字段、`scripts/lib/settings-lock.mjs` 与 `ui-shots.mjs --hold-settings-lock`（真实 `FILE_SHARE_NONE` 独占锁，显示窗口后释放）及 `steps/settings-unread-observation.json`。不伪造 `unread` 标记。

主树 Node 定向测试 23 项、Rust 格式检查和 4 项定向测试通过。G6 独立实验树先归档原差异与旧开发 EXE（`4488d9de…`），仅同步本次接缝；Nexus 编译身份 4 项定向测试与开发构建通过（退出 0、91.096 秒）。新开发 `48ebd340…`，发行 `e9b78ff6…`、探针 `6493b88a…` 不变。

开启/关闭两轮共四项窗口检查通过，退出/前台违规均 0。磁盘写入 `updateCheck=false, closeToTray=true, theme=light` 且启动独占锁定后，实际宿主 `settingsUnread=true`、`settingsStartFailureRecorded=true`、`historyRecordingAllowed=false`、`savedUpdateCheck=true`，`disabledReasonKey=app.settingsUnread` 优先于 `updater.channelUnconfigured` 且与 `status.error` 一致；前端模拟 `ready`/`error` 不改变宿主观测，关闭开关返回 `null`。两轮诊断日志均记录 `read settings` 警告且无 panic，导出 `settings.json` 哈希（`615ec086…`）与启动前完全一致，无 `.bad`/`.partial`。6 份导出哈希、四哨兵、测试目录、本轮两个临时根及 PID 清理通过；7 份主树受保护文件、上游历史与 Git 保护复核通过。档案为外层 `archives.local/2026-12-12/g6/settings-unread-6ecff08d/`，详见 [G6 实际记录](G6-VALIDATION-RESULTS.md)首节。

主树 `upstreamManifest`、`Unconfigured` 不变，Task 1.15 与最终激活未完成。仅覆盖开发 fixture 下 `settings unread` 只读观测，建议下一步补发行构建同一观测；真实采样/维护、历史页查询、真实任务栏和既有布局失败保持待办。未运行全量测试，未创建开发重建暂停文件。

## G6 发行实际宿主更新门禁只读观测（2026-12-12）

从干净主树 `fa0ff5a3` 接续，先归档实验源码、差异和旧发行程序。24 份源码未改，复用开发轮定向测试；正常 build.mjs 包含辅助程序，完整发行构建退出 0、552.462 秒。新发行 `e9b78ff6…`，开发 `4488d9de…`、探针 `6493b88a…` 不变。

开启/关闭两轮四项窗口检查通过，确认 developmentBuild=false。保存自动检查 true 仍实际 disabled、渠道未配置、无 Ready/来源/minisign 公钥；前端模拟 ready/error 不改变宿主观测，关闭开关返回 null。退出/前台违规均 0，导出 10 份文件哈希、每轮四哨兵、测试身份目录、本轮两个临时根及 PID 清理通过。7 份受保护文件、24 份实验源码与差异、上游历史和 Git 保护复核通过。原始证据为外层 archives.local/2026-12-12/g6/update-observation-release-fa0ff5a3/，详见 [G6 实际记录](G6-VALIDATION-RESULTS.md)首节。

主树 upstreamManifest、Unconfigured 不变，Task 1.15 与最终激活未完成。仅补齐发行 fixture 下实际宿主只读入口，不计作网络调用计数、真实后端接线或完整命令矩阵；建议下一步准备 settings unread 隔离观测。真实采样/维护、历史页查询、真实任务栏和既有布局失败保持待办。未运行全量测试，未创建开发重建暂停文件。

## G6 实际宿主更新门禁只读观测（2026-12-12）

从干净主树 `331584e1` 增加完整测试身份限定的只读入口，直接读取实际宿主内存，与 fixture 的更新回答分开；显式开关、fixture、匹配身份及绝对临时根缺一即返回 null。门禁原因复用实际执行逻辑，观测不触发状态清理、事件、网络、缓存恢复或安装命令。

Nexus 独立树原差异、源码和旧开发 EXE 先归档，仅同步必要接缝。两项定向测试通过；最终开发构建退出 0，1 分 32 秒。开发 EXE 更新为 `4488d9de…`，发行 `5132ea38…`、capture 探针 `6493b88a…`、fixture 与契约未变。首次补丁预检查因既有注释位置差异拒绝，未部分应用；按最小接缝修正后继续。

开启/关闭两轮共四项窗口检查通过，退出/前台违规均 0。保存自动检查 true 时，实际宿主仍 disabled、渠道未配置、无 Ready、无 Nexus 来源和 minisign 公钥；前端模拟 ready/error 确实变化，宿主完整观测保持不变。关闭开关返回 null。导出设置保留 true，每轮四哨兵、测试目录、两个本轮临时根与 PID 清理通过。原始档案在外层 `archives.local/2026-12-12/g6/update-observation-331584e1/`，详情见 [G6 实际记录](G6-VALIDATION-RESULTS.md)首节。

主树保持 upstreamManifest、Unconfigured，Task 1.15/最终激活未完成。仅验证开发 fixture 下只读入口，不计作发行入口、更新页真实后端接线、网络计数或完整命令矩阵；建议下一步补发行同一观测。真实采样/维护、历史页查询、真实任务栏和既有仿宿主布局失败继续保留。

收尾：7 份受保护文件哈希/blob、上游 1,657 条历史、Git 保护和项目身份复核通过；24 份实验源码与导出档案哈希一致，原有不相关实验文件未变。Rust 格式、8 份文档及 1,401 份文件的 docs 引用、提交首行与差异检查通过。未运行全量测试；开发自动重建暂停已无残留。

## G6 发行窗口虚构历史写盘（2026-12-12）

从干净主树 3a6b805d 接续，在已有 Nexus 独立树复用开发轮入口、fixture、步骤和 capture 探针。实验差异及旧发行 EXE 先归档，源码保持不变；正常 build.mjs 构建辅助程序与完整发行主程序，退出 0、耗时 624.462 秒。新发行 EXE SHA-256 为 5132ea382d1554041159d909ecc031a4b87d117efc8ca71407e5695eba34e6c4，开发 d90a251e…、探针 6493b88a… 未变。

发行窗口四个虚构 sample 经 Sampler 和实际记录器写盘，窗口仍存活时关闭写入器并读回日文件范围 1767225600000—1767225605000、CPU 12.5 及完整 Nexus owner。一项窗口检查通过，退出/前台违规均 0；配置、owner、日文件及配套文件在清理前导出，四哨兵不变，测试身份目录、本轮临时根及 PID 清理通过。清理包装器的数组接收问题在删除前被校验拦住，修正后完成；上轮保留根未处理。

结果和证据索引见 [G6 实际记录](G6-VALIDATION-RESULTS.md)首节，原始资料在外层 archives.local/2026-12-12/g6/history-release-3a6b805d/。主树七份受保护文件、上游历史及 Git 保护保持原值，upstreamManifest、Unconfigured 不变。未运行全量测试；只新增发行 fixture 写盘证据，真实采集/维护、历史页查询、真实任务栏和既有布局失败仍待处理，Task 1.15 与最终切换未完成。建议下一步准备 fixture 下实际宿主更新门禁的只读观测。

收尾：10 份导出文件哈希、23 份实验源码哈希及原实验补丁复核通过；5 份交接文档结构/链接与 1,399 份文件的 docs 引用检查通过，提交首行及差异检查通过。本轮未创建开发重建暂停文件。

## G6 开发窗口虚构历史写盘（2026-12-12）

从干净主树 `ce7a807e` 接续，新增显式 fixture 历史入口：完整测试身份、模拟快照、两个记录开关及绝对临时根同时成立才启用，拒绝自定义历史目录及链接组件。窗口 `sample` 经 Sampler 控制通道进入实际 HistoryRecorder；独立 fixture worker 不启动真实采集、服务客户端、规则或保留期维护。检查先关闭写入器，再从磁盘读回，不能以内存帧冒充写盘。

已有 Nexus 实验树先归档差异和旧开发 EXE，仅同步本次必要接缝并重建开发程序；原探针 `6493b88a…`、fixture、实验契约与既有发行证据复用。最终开发窗口收取四个虚构样本，实际日文件范围为 `1767225600000` 至 `1767225605000`，CPU 读回 `12.5`；owner 的产品、完整测试 id、`active-history` 和布局版本 1 均匹配。退出 0、前台违规 0，清理前档案导出及四个哨兵哈希通过，自有测试目录清理且 PID 退出，主树七份受保护文件保持原值。原始证据在外层 `archives.local/2026-12-12/g6/history-ce7a807e/`，最终轮为 `v2/`。

仅证明开发构建的虚构窗口到实际记录器链路，不证明真实采样线程、保留期维护、历史页查询或发行构建的新入口；真实任务栏及既有读数布局失败保持未解决。主树 `upstreamManifest`、`Unconfigured`，Task 1.15 与最终切换未完成。建议下一步补发行构建同一虚构链路，按风险重建受影响产物。

收尾：8 份文档及 1,399 个文件的 docs 引用检查、修改 Rust 文件格式检查、提交首行和差异检查通过。两个测试身份目录已删除；自动审批策略阻止剩余临时根的递归删除，故仅含虚构哨兵的根保留，清单为归档 `scratch-remaining.json`。开发重建暂停已解除。

## G6 替身任务栏附着检查（2026-12-12）

在已有 Nexus 独立实验树运行 `cargo test --locked -p argus --lib` 的三项 classic taskbar 定向测试，测试创建进程内的仿任务栏宿主，不访问 Explorer 或真实任务栏。两项通过：任务栏按钮带宽变化时附属窗口重新适配，以及托盘位置变化时附属窗口跟随并在分离后恢复。另一项在“完整读数数量”布局断言失败，不能计作通过。该结果支持仿宿主下的附着、跟随和恢复路径，不证明真实任务栏兼容，也未启动完整 Nexus 窗口。

测试使用固定 Argus Rust/MSVC 环境。实验树已有未提交的 Nexus 身份与 G6 测试改动，未覆盖或改写这些改动；主树活动身份仍为 `upstreamManifest`，更新渠道仍为 `Unconfigured`。真实 Explorer 附着、完整窗口历史写盘、更新其他状态和强制终止后的 abandoned mutex 仍待处理。

## G6 同时首锁与退出后接管（2026-12-12）

从干净主树 `7545acb9` 接续，复用 `competition-6275fdd5` 的开发/发行 EXE、fixture、Nexus 实验契约与最新哈希。探针新增 `initial-race` 和 `owner-takeover` 模式，保留顺序竞争入口。实验树差异和旧探针先归档，在既有 Nexus 独立树仅重建探针，最终探针 SHA-256 为 `6493b88ad95167f11560b8ab129c153abd21429db34907715ced0da32174780d`。

开发/发行各完成一轮同时抢首锁和一轮退出后接管。四轮八个进程退出码均为 0，前台违规均为 0，桌面未切换。首锁轮记录唯一获锁者和退出 0 的转交者，接管轮记录首实例自然退出 0 及后续实例建立新接收窗口。四轮档案均在清理前导出，哨兵哈希保持一致，测试目录和临时根精确清理，PID 均已退出。原始证据见 [G6 实际记录](G6-VALIDATION-RESULTS.md)末节和外层 `archives.local/2026-12-12/g6/competition-7545acb9/`。

本轮没有测试强制终止后的 abandoned mutex、直接 WM_COPYDATA 负载/回复、不同工作区编译或正式身份。主树仍为 `upstreamManifest`、`Unconfigured`。没有运行完整工作区测试，也没有创建开发重建暂停文件。

## G6 发行与跨路径竞争（2026-12-12）

从干净主树 6275fdd5 接续，复核 competition-65f1e895 及最新产物哈希。开发 EXE 继续用托盘 v2 的 b64d31a5…，发行 EXE 继续用 1a27b071…；fixture、实验契约与旧探针 18c56b72… 均匹配已有证据。只给 competition 增加可选 SECOND_EXE，先归档实验差异和旧探针，再仅重建 capture 探针，退出 0、27.71 秒，新哈希 f1c67b55…；未重建主程序或重跑已通过定向测试。

发行同路径、开发跨路径、发行跨路径三轮均通过。同 id 第二进程实际退出 0，隐藏首实例变可见且接收 HWND 不变；异 id 同时存活并建立独立接收 HWND。九个进程退出均 0、前台违规均 0，桌面未切换。六份档案在精确清理前导出，每轮四个虚构哨兵哈希保持一致，六个 id 的配置/本地目录均已清理，PID 均已退出。跨路径仅使用等哈希 EXE 副本，不代表不同工作区构建。

详情见 [G6 实际记录](G6-VALIDATION-RESULTS.md)末节；原始档案在外层 archives.local/2026-12-12/g6/competition-6275fdd5/。7 份受保护文件哈希/blob、上游标签、1,657 条历史、祖先关系、只读远端及项目身份复核通过。主树仍为 upstreamManifest、Unconfigured，Task 1.15 与最终切换未完成。下一步补同时抢首锁和退出后接管；其他 G6 缺项及真实资源边界保持原范围。

收尾检查：探针模块 rustfmt、差异及提交首行检查通过；8 份文档结构/链接、3 份开发文档排版及 1,396 份文件的 docs 引用检查通过。没有运行完整工作区测试；未创建开发重建暂停文件。

## G6 独立桌面锁竞争（2026-12-12）

从干净主树 65f1e895 接续，核对完整提交及托盘 v2 开发 EXE 新哈希 b64d31a50fe6222102e5c76af478197c7cb614164004e97b84e0613ca9fc420d。新增探针 competition 命令，仅接受两个不同的完整活动测试身份、虚构 fixture、显式绝对临时根和全新目录。在新建独立桌面运行，不调用 SwitchDesktop；进程挂起创建后先加入受限 job，再恢复，监视线程留在输入桌面，阶段超时及失败回收保持有效。

实验树差异先归档，仅同步探针源码并重建 capture 探针，复用开发主程序、fixture、实验契约及发行证据。最终构建退出 0，用时 15.34 秒；一轮中间构建因路径字符串转义错误退出 101，修正后构建成功，相关日志保留。未重跑既有身份、托盘与更新定向测试。

实际开发构建竞争通过：A 所有者 PID 23072，隐藏主窗 HWND 919512，接收窗 HWND 16124694；同 id 第二进程 PID 8572 退出 0，A 主窗实际变为可见且接收 HWND 不变。异 id 的 B PID 24192 建立独立主窗 HWND 12126666、接收窗 HWND 17107578，保持隐藏。三个退出码均 0、前台违规 0，未切换桌面。证据为实际启动转交及窗口变化，不是仅查到 -sic 窗口，也未直接截获 WM_COPYDATA 负载或回复值。

两份自有档案清理前导出，四个虚构哨兵哈希未变，A/B 的精确 APPDATA/LOCALAPPDATA 目录已清理，三个 PID 均退出。主树 7 份受保护文件哈希/blob、上游标签与 1,657 条历史、只读远端及项目身份复核通过。档案在外层 archives.local/2026-12-12/g6/competition-65f1e895/，input.json 记录新探针哈希；旧 capture 探针保留为 probe-before.exe。主树 upstreamManifest、Unconfigured，未激活，Task 1.15 未完成。

仅覆盖一个开发 EXE、同路径的顺序竞争和两个测试 id。发行版、跨路径、同时抢首锁及原持有者退出后接管尚未验证；真实任务栏、窗口历史写盘、更新其他状态和真实原版保护仍保留原边界。建议下一步补发行/跨路径竞争，再推进其他 G6 缺项。

新增 Rust 模块格式检查通过，8 份修改文档结构/链接及三份开发文档排版检查通过，docs 引用覆盖 1,396 个文件；提交首行及差异检查通过。没有运行完整工作区测试。

## G6 托盘 GUID 只读观测（2026-12-12）

从干净主树 9a8a691a 接续，新增完整测试身份限定的托盘观测：记录实际 Shell_NotifyIconW 通知结构及返回值，inspectLayout.trayObservation 只读输出完整 id、运行副本 EXE、PID/HWND、GUID 和调用结果。测试模式默认不创建托盘；仅显式 ARGUS_TEST_TRAY_OBSERVE=1 且通过完整身份校验时创建自有测试托盘。延时注入标记 simulated，不计为实际注册成功，正式实例不建立记录。

先归档实验树原差异，沿用其 Nexus 契约和实验断言，仅同步观测源码并重建开发主程序。最终受影响构建退出 0（1 分 09 秒）；复用原 capture 探针、fixture、实验契约与既有发行证据，哈希一致。首轮因测试模式跳过托盘创建，3 个字段断言失败，应用退出 0、前台违规 0、目录已清理；失败证据保留，不计通过。

显式开关后的 v2 开发测试运行两项观测通过：实际 NIM_ADD 与 NIM_SETVERSION 返回成功且非模拟，GUID 为 B9D4997A-4106-84A8-A653-30DAF16CC246，两次读取一致；记录的 PID/HWND 与探针 started/shown 对应。退出 0、前台违规 0，失败/未空闲列表与 stderr 为空；清理前导出、四个虚构哨兵哈希及精确清理通过，自有 PID 已退出。原始档案在外层 archives.local/2026-12-12/g6/tray-9a8a691a/，成功轮为 v2/。本轮没有截图或托盘点击，不读取 Explorer 私有数据。

仅证明一个 Nexus 开发构建、一个完整测试 id 和运行副本的实际注册；发行版新增入口、其他身份/路径组合、Explorer 重启/删除确认、点击行为及锁竞争仍无本轮运行证据。主树保持 upstreamManifest、Unconfigured，实验激活差异未合回，Task 1.15 与最终激活未完成。下一步独立桌面锁竞争编排，详见 [剩余观测入口](G6-REMAINING-OBSERVATIONS.md)。

收尾核对：7 份主树受保护文件的 SHA-256 与 Git blob、上游标签/历史、只读远端及项目身份保持一致；三个开发文档与五个内部状态文档检查通过，docs 引用覆盖 1,395 个文件。提交首行及差异检查通过，开发重建暂停已解除。没有运行完整工作区测试或扩大真实配置/系统资源访问。

## G6 更新页补充观测（2026-12-12）

从干净主树 58acf0a6 接续，核对并复用原独立树开发/发行 EXE、capture 探针及定向测试证据；产物、fixture 和实验契约 SHA-256 与上轮一致，未重编。新增两轮 disabled 更新页 fixture 运行：18 项页面检查、16 张窗口捕获通过，退出 0、前台违规 0，stderr、失败和未空闲列表为空。已核对自动检查、渠道/线路/代理禁用、两种渠道和三种线路、自定义代理表单隐藏，以及本地更新说明实际打开/关闭。

首轮无图标按钮的测试锚点不存在，2 个对话框断言失败；保留失败证据后改用窗口内逻辑坐标输入，并用可打开的本地说明检查输入有效性。两种成功 profile 的档案导出、虚构哨兵与精确清理通过，PID 均退出；首轮也已正常退出和清理。新原始证据在外层 archives.local/2026-12-12/g6/observations-58acf0a6/，成功轮为 v2/；没有覆盖上轮归档。

fixture 的 disabled 状态和提示不代表真实宿主门禁回答；更新控件其他状态、托盘运行 GUID、锁竞争/转交、真实任务栏附着和完整窗口历史写盘继续待办，见 [剩余观测入口](G6-REMAINING-OBSERVATIONS.md) 和 [结果记录](G6-VALIDATION-RESULTS.md)。主树 7 份受保护文件、上游历史和 Git 保护约束复核保持一致；upstreamManifest、Unconfigured、Task 1.15 未完成状态均不变。没有读取真实配置/安装/系统资源、运行安装器或扩大访问范围。

## G6 独立树执行接续（2026-12-12）

从主树 f54ab1ac 接管现有 detached 实验树，起点 bcc19ba4。主树仅有未提交的 G6 结果记录；独立树的 Nexus 契约和实验活动断言保持在本地。已读取原构建 stdout/stderr 与退出记录后继续，开发构建退出 0；发行构建缺少可靠的完成退出记录，探针日志称完成但预期 EXE 缺失，因此只对缺失证据补取正常构建结果，不重跑已通过的定向测试。

Nexus 编译身份下 Rust 47 次用例执行、去重 45 项和 Node 16 项通过，详细范围、构建/窗口运行结果与未覆盖项见 [G6 验证记录](G6-VALIDATION-RESULTS.md)。原始日志、实验补丁和自有档案导出保存在外层 archives.local/2026-12-12/g6/execution-bcc19ba4/。主树 upstreamManifest、Unconfigured 及受保护配置保持原约束；Task 1.15 和最终切换仍未完成。

以上执行轮最终结果：完整发行正常入口退出 0，本树 capture 探针退出 0，开发产物复用原退出 0 的构建。发行/开发两轮最小窗口矩阵均通过，4 项页面断言、4 张自有窗口捕获，前台违规 0；实际 PE 产品属性、主窗标题及完整测试 id 单实例窗口已核对，自有目录清理完成、虚构哨兵哈希未变。7 份主树受保护文件的哈希和 Git blob、上游历史及只读远端保护最终复核通过。托盘运行 GUID、锁竞争/转交、更新页完整控件、完整窗口历史写盘和真实原版对照仍未覆盖，详见 G6 实际记录；本节以下准备轮文字保留为历史。

## G6 实验断言与隔离证据入口准备（2026-12-12）

从干净 main、方案提交 91793570 接续，核对标签对象、解引用提交、1,657 条上游历史、祖先关系、upstream 推送保护和项目级 Git 身份，均符合记录。活动契约与受保护配置保持不变。

新增 scripts/g6-assertion-patch.mjs，只生成不应用六个文件的实验活动断言补丁，覆盖配置、身份、历史 owner、任务栏、PE 与 Node 元数据；双身份 fixture、上游兼容用例和 Unconfigured 断言保留。补丁不包含契约修改，源码锚点不符即停止。当前未激活断言保持原样。

新增默认忽略的 g6_history_evidence 独立集成测试：要求绝对、已存在的空临时根，拒绝链接/reparse 组件，用虚构采样调用真实 HistoryRecorder 并读回日文件；按实际编译身份检查 owner，保留文件供导出。g6-profile-evidence.mjs 与 profile-evidence.mjs 在精确清理前复制自有档案及 SHA-256。ui-shots 可选 --profile-evidence/--sentinels 接入同步导出；要求 fixture、绝对临时根且无步骤 env 覆盖，拒绝链接、硬链接、越界/重叠输出及哨兵变化，失败保留目录并记录失败。

实际检查：项目 Node 定向测试 23 项通过（G6 5 项、已有清理 3 项、ui-shots 15 项），覆盖补丁 git apply --check、导出字节/哈希、精确清理、失败保留、路径和链接拒绝。固定 Rust/MSVC 下，ARGUS_LOCALE=en-US cargo test --locked --offline -p argus-app --test g6_history_evidence -- --ignored --exact g6_synthetic_history_writer_evidence 在当前 upstreamManifest 下 1 项通过；rustfmt 和 ui-shots 语法检查通过。虚构历史已在清理前导出到外层 archives.local/2026-12-12/g6/preparation/，实际测试 id 目录已精确清理，临时根顶层范围报告保留；实验补丁与 README 一并归档。

6 份文档结构和链接检查通过，docs 引用覆盖 1,392 个文件；提交首行及差异检查通过。开发自动重建暂停已解除。

没有创建工作树、应用实验补丁、切换契约、构建或启动 Nexus。Nexus owner 编译分支、本树探针、开发/完整发行 EXE、完整窗口写盘与运行矩阵仍未执行；本轮仅证明准备入口和上游编译身份的虚构写入器可用。未访问真实配置、安装、服务、PawnIO、任务、IFEO 或卸载项。活动身份仍为 upstreamManifest、渠道仍为 Unconfigured，Task 1.15 未完成。下一步按当轮范围补独立树编译身份、本树探针及构建/运行证据。

## 本轮 G6 方案准备（2026-12-12）

从干净 `main`、`4b76a32483eebc8d81845f71d052585fe5f63975` 接续，确认 G5 提交 `5ba65e24` 的作者与提交身份正确；`v0.8.0` 标签对象、解引用提交和 1,657 条上游历史与 UPSTREAM.json 一致，基线仍为 HEAD 祖先。仅有带推送保护的 upstream、无 origin，项目级 Git 身份保持指定维护者。

新增 [G6 独立检出验证方案](G6-VALIDATION-PLAN.md)，核对仓库工作树管理、构建、原生启动、ui-shots、探针校验与选择、测试根清理、G5 活动断言及历史归属入口。方案明确主工作区契约不变，后续实验差异仅限独立树；本树探针必须重编，不能回退使用主树上游探针。fixture 不能替代配置默认值与实际历史写盘证据，清理前必须导出 owner、设置和哨兵检查结果。

本轮只改方案、任务与交接文档；没有创建工作树、修改产品源码或契约、编译或启动 Nexus，也没有访问真实用户配置、活动安装目录、真实服务、PawnIO 或其他系统资源。G6 仅方案准备完成，构建/运行证据仍待办；活动身份保持 `upstreamManifest`，渠道保持 `Unconfigured`，Task 1.15 与最终切换仍未完成。

实际检查：6 份修改/新增文档的结构与链接检查通过，指向 docs/ 的引用检查覆盖 1,387 个文件；提交首行检查与 `git diff --check` 通过。仅增加文档检查证据，没有重跑 G5 或其他代码测试。

## 项目概况

阶段 0、Task 1.0—Task 1.14 已完成。原版构建证据见 [BASELINE.md](BASELINE.md)，字段依据见 [IDENTITY-INVENTORY.md](IDENTITY-INVENTORY.md)，兼容设计见 [COMPATIBILITY.md](COMPATIBILITY.md)，更新闸门证据见 [UPDATE-GATE.md](UPDATE-GATE.md)。更新仍固定禁用，Nexus 公开链接目前也均未配置。服务、目录、授权、自动化、诊断、IFEO、安装目标、已有副本维护、卸载和数据清理均已具备隔离支持。这些支持尚未激活，活动身份仍来自上游清单，下一项为 Task 1.15。

## 已完成

- 从 Argus 上游获取真实 Git 历史，而不是把 ZIP 快照伪装成初始提交。
- 以 `v0.8.0` 为基线建立本地 `main`，保留 1,657 条上游提交。
- 核对基线提交为 `ce337336127e43fd410759c22668ac285636fa7d`。
- 设置项目级后续提交身份为 `worlt <2516930419@qq.com>`。
- 添加上游来源、许可证、维护者和后续身份隔离说明。
- 添加开发流程、阶段提示词、会话交接、长期计划和任务清单。
- 更新协作流程与阶段提示词，明确用户可随时提出目标、由代理完成技术拆分；相关工作合并成包，每包按主要风险做一次必要检查，通过即收尾。
- 更新根 README 及八份译文的来源说明，区分 Nexus 与上游下载、官网和签名信息。
- 为分发、网站、签名与定时工作流添加默认关闭的 Nexus 开关。
- 完成文档、配置和相关脚本检查，详细范围见 [VERIFICATION.md](VERIFICATION.md)。
- 用指定维护者身份保存本地提交，并在外层 `archives.local/` 保存 Git bundle 与恢复记录。
- 保留原始 `Argus-0.8.0` 目录作为外层对照资料。
- 按批准方案补齐固定 Rust `1.100.1-x86_64-pc-windows-msvc`，复用已有 MSVC/SDK；本机环境说明已保存进程级加载方法，持久环境变量保持原样。
- 成功构建主程序、任务管理器启动器/恢复程序与窗口探针；实际构建版本为 `0.8.0+1661.g60b9abb`。
- 两轮隔离测试共保留 53 张窗口截图，前台抢占、被拒绝测试控制与 panic 均为零；自建测试进程和配置已清理。
- 核对原有 Argus 配置、已安装程序、服务注册、卸载项、任务管理器入口和快捷方式保持原样；原始证据保存在内层本地归档。
- 完成 Task 1.1：逐项记录产品名、包名、应用与服务标识、安装和数据路径、更新与签名、网站及反馈入口，标明直接调整、兼容、待定或保留。
- 查明产品名与安装注册的耦合、标识与数据及通信的关联、服务身份的独立硬编码、安装维护钩子的原版标识条件，以及更新源和公钥不会随改名自动隔离。
- Task 1.1 同步任务、阶段计划和交接入口，仅形成盘点与设计输入；其提交为 `0854ef1d`。
- Task 1.1 六份文档的结构与链接检查通过，指向 docs/ 的引用检查覆盖 1,363 个文件；复核 54 组字段和 118 处带行号的定位，提交首行检查通过。
- 完成 Task 1.2：选定正式标识 `dev.worlt.argusnexus`、工作区与测试派生规则，以及独立服务、安装、受保护根、任务、自动化和日志命名。
- 选择设置/偏好显式复制导入、允许清单、分文件备份与有条件撤销；历史独立只读快照，不共享 historyDir、不调用会删除来源的移动路径。
- 明确未配置渠道时自动/手动检查、下载、pending 恢复、安装与公开下载入口全部禁用；将来必须是真实 Nexus 源、自有签名和产品/架构/渠道/版本绑定。
- 明确原版授权与系统项不认领，IFEO 他方占用拒绝覆盖；保留传感器并发限制，原版旧目录及 PawnIO 不清理。
- 明确独立安装、升级子事务恢复、原位降级拒绝、卸载默认保留数据及显式清理范围；安装/管理员路径留到可丢弃环境验证。
- 拆分 Task 1.3—Task 1.21 的本地实施与验收，另列发布条件里程碑 Task 1.22；身份切换前先完成更新、测试保护、服务授权与安装维护前置条件。
- Task 1.2 结果提交为 `8de79591`，仅涉及兼容设计和任务记录。
- 完成 Task 1.3，实现提交 `80ef2e9f`：统一 Unconfigured 能力覆盖初始化、自动/手动检查、渠道设置、传输、下载、回调、缓存恢复与安装；保存的 true、伪造 Ready 和旧任务不能绕过。
- 禁用时不请求更新网络、不启动安装器或创建重启标记，原有设置、缓存与旧标记保持原样；签名、版本、安装前复验和反链接检查保留。
- 更新卡片显示九语禁用原因，自动检查、通道、线路和代理控件停用，通知及本地更新说明偏好仍可用。
- 58 项相关 Rust 测试、开发构建、格式和九语检查通过；两轮隔离窗口检查保留 5 张有效截图，布局与控件断言通过，测试实例和配置已清理。
- Task 1.4 实现提交 `b99c2360`：添加独立公开链接配置与 HTTPS 校验，官网、下载、Release、仓库、Issue、社区和指南入口没有配置时在界面和命令层均禁用。
- Nexus 链接配置当前全为空；上游 Argus 仓库、QQ 群和 Telegram 频道保留并明确标注。未配置公开地址，也未修改 Argus 更新源、公钥、签名或版本验证。
- Task 1.5 已完成，实现提交 `6ea18588`。共享身份契约定义未激活的正式、开发和测试身份及路径、服务、安装和受保护根规则，Rust 与 Node 共用该配置，活动身份来源仍是上游清单。
- 上游源码接缝仅涉及 `crates/argus-app/src/config.rs` 和 `src-gpui/src/lib.rs`。保留原版清单、内部包名、上游历史、更新闸门及签名/版本校验。
- Task 1.5 的 Rust 格式检查、argus-app 单元测试（169 项通过、10 项忽略）、主程序 `cargo check`，三份 Node 文件的 `node --check`，以及身份、开发数据和测试目录相关 Node 测试（11 项）通过。路径测试使用虚构根目录，没有访问真实用户配置或活动安装目录。资源配置 Biome 检查通过并检查 1 个文件；Biome 忽略 `scripts/`，定向脚本检查显示 0 个文件并退出 1，因此没有脚本 lint 通过结果。
- Task 1.5.1 已完成，实现提交 `8a865441`。独立历史 owner 记录产品标识、完整实例 id、用途和布局版本。Nexus 活跃身份下，目录初始化、切换、移动、日记录、观察文件和保留清理共用归属核验；原版模式不读取 Nexus owner 元数据，保留既有 marker 与历史写入行为。
- Nexus 自定义历史使用独立的 `Argus Nexus History` 子目录或明确选定的空目录。拒绝原版 marker、无法核验的已有归属、其他实例和较新布局，拒绝父子目录、Windows 重解析点路径别名和硬链接日文件；格式标记及 ARGH v3/v4 未改。
- `AGENTS.md` 已加入上游更新协作规则，要求保留历史和文件来源、控制修改接缝、按功能拆分提交，并在合并上游后复核接缝和回归边界。

- Task 1.6 已完成，实现提交 `9138c492`。Node 开发身份使用与 Rust 一致的工作区哈希，启动器只接受当前工作区开发身份或当前活动产品的测试身份；测试启动不会触发开发历史格式清理。
- 测试身份从共享身份契约动态派生。开发数据清理限制在本工作区的精确身份、默认历史路径与非链接目录；未知自定义历史、无效设置、链接路径、其他产品和其他工作区均拒绝清理。测试清理校验当前产品测试前缀、两个数据根及精确目录，不清理其他标签或 Argus 正式标识。
- Task 1.7 已完成，实现提交 `3f1dd881`：共享原生启动校验在维护模式分发前验证完整活动产品测试身份，原生测试根、构建查询、探针与时钟钩子使用一致规则。探针传入完整 id，C++ 钩子逐项解析并核对参数。
- 测试模式在开发与发行构建中均拒绝服务、管理员授权、IFEO、登录启动、快捷键、传感器安装、外壳启动与真实进程操作；跳过安装状态/登录启动查询、管理员路由、规则执行及自动化。旧历史移动和设置读取失败测试继续在临时树中覆盖普通模式。
- Task 1.8 已完成，实现提交 `27d0a54e`：服务、管道和受保护根按 Nexus 正式/工作区身份派生，Argus 原命名保持不变；Nexus 旧路径兼容目录位于自身根内。原版服务活跃或查询失败时传感器拒绝 PawnIO 访问。活动身份仍未切换。

## 当前工作区

本地 `main` 在 `v0.8.0` 完整历史之后追加 Nexus 准备、原版基线、盘点、兼容设计及更新闸门提交。提交明细以 `git log v0.8.0..HEAD` 为准，准备阶段备份所含提交与校验结果见外层 `archives.local/README.txt`。Task 1.0 构建源码提交为 `60b9abbc`，完整证据位于内层 `archives.local/2026-12-10/task-1.0/`。Task 1.1 盘点依据提交为 `7c37ead8`、结果提交 `0854ef1d`；Task 1.2 以 `0854ef1d` 源码复核，结果提交 `8de79591`。

Task 1.3 开始时 `main` 干净且 HEAD 为 `8de79591`，项目级 Git 身份正确，仅有带推送保护的 upstream、无 origin；上游标签、基线提交和历史与 UPSTREAM.json 一致。Task 1.3 结果提交为 `80ef2e9f`，交接提交为 `379c1081`。Task 1.4 从该交接继续，保留已有未提交实现并完成提交 `b99c2360`。本地仍未创建 `origin`，没有操作远端。

当前运行时仍使用原版身份，Task 1.5 的 Nexus 身份配置及 Task 1.5.1 的 owner 适配未激活，未安装或发布 Nexus。Task 1.5.1 只做了主程序 `cargo check`，没有启动程序或生成安装包。

Task 1.6 的 Node 脚本已按活动身份准备，但当前活动来源仍是上游清单。没有启动原生应用或运行启动/重建测试。

Task 1.7 从 `e55ba0b1` 接续；保留已开始的实现并完成收尾。当前仍只有带推送保护的 `upstream`，无 `origin`，`v0.8.0` 与 `UPSTREAM.json` 一致。主程序开发构建和窗口探针已重建，使用临时根完成最小模拟窗口启动；没有激活 Nexus 正式身份或运行安装器。

Task 1.8 实现提交 `27d0a54e` 已保存，嵌套旧兼容路径修复提交为 `6d89ec96`。活动身份仍是 `upstreamManifest`，更新仍为 Unconfigured。没有操作真实服务、PawnIO、用户配置或活动安装目录。后续授权、自动化、安装激活和导入任务按 `tasks/plan.md` 的工作包顺序推进。

Task 1.12 安装身份与目标目录约束的实现提交为 `b59e05ad`。Task 1.13 安装后维护已有 Nexus 副本的实现提交为 `f0855aff`。卸载与数据清理工作包已完成，详见下方 Task 1.14 检查记录。活动身份仍是 `upstreamManifest`，更新闸门仍为 `Unconfigured`。

## Task 1.3 验证记录

固定 Rust `1.100.1-x86_64-pc-windows-msvc`，复用现有 MSVC/SDK 与项目 Node；Rust 测试使用英文环境和独立测试根。核实 minimal 工具链缺少 rustfmt 后仅补装同版本组件，本机环境说明已同步，默认工具链和持久 PATH 未变。实际检查如下：

- `cargo test --locked -p argus --lib update`：53 项通过，包含闸门注入及既有签名、版本、状态机和反链接测试。
- `cargo test --locked -p argus-app --lib config::`：4 项通过；设置读取失败相关测试另有 1 项通过。
- `cargo fmt -p argus -p argus-app --check` 和 `cargo build --locked -p argus --bin argus`：通过，开发构建约 177 秒。
- `corepack pnpm i18n`：九语各 3,035 键通过；九份语言 JSON 的 Biome 检查通过。
- 最终 live 与 fixture 两轮更新卡片检查通过：中文深浅色、英文及窄窗口共 5 张截图，2 项布局和 4 项禁用控件断言通过；退出码均为 0，前台抢占、拒绝控制、残留配置均为 0，stderr 为空。
- 注入测试的清单请求、下载、安装启动和重启标记消费次数均为 0；已有缓存、设置及标记字节保持不变，底层传输在创建客户端前拒绝。
- 两份行为文档的 `docs:lint` 通过，覆盖 1,365 个文件的 docs 引用；8 份交接资料的结构和链接检查通过，docs 引用覆盖增至 1,366 个文件。内部资料无适用 AutoCorrect 文件，跳过不记作排版检查通过。
- Git 差异和提交首行检查通过；活动清单、公钥、版本、依赖/锁文件、安装器及发布工作流无修改。

初次测试编译的同名冲突已修正；初轮窄窗口定位偏移已调整步骤并重跑，未把失败或偏离画面的轮次写成最终通过。详细命令、有效轮次及限制见 [UPDATE-GATE.md](UPDATE-GATE.md)，原始日志在内层 `archives.local/2026-12-10/task-1.3/`。本轮未运行安装器或系统集成，未生成密钥或操作远端；已有相关验证不因后续只改交接文档而重跑。

## Task 1.4 验证

- `cargo test --locked -p argus-app --lib`：163 项通过、10 项忽略。注入外壳测试覆盖缺失地址调用为零、显式 HTTPS 地址及上游参考入口。
- `cargo test --locked -p argus --lib updater`：35 项通过，覆盖更新闸门、签名覆盖、版本比较和缓存安装器校验；Task 1.4 未改动这些校验路径。
- `cargo build --locked -p argus --bin argus`、`cargo fmt --all --check`、`corepack pnpm lint`、`corepack pnpm i18n`、`node scripts/notices.mjs --check` 与网站本地化聚焦测试通过。九种语言各 3,040 个键。
- `about-links`、`ai-access`、`portable-notice` 三个相关隔离窗口步骤通过。没有实际打开浏览器或发送消息。
- 完整工作区测试另有 2 项失败，分别是启动项删除错误分类断言和经典任务栏布局断言；4 个卸载 smoke 子测试收到临时卸载程序退出码 101；`hardware-acceleration` 与 `star-reminder` 两个无关窗口步骤以 `record` 探针参数错误退出。单独重跑后这两项窗口步骤仍失败，相关代码与步骤文件未修改。
- 自动验证器调用的裸 `pnpm` 不在当前进程 PATH 中，固定 Rust 工具链未安装 Clippy。通过 `corepack pnpm` 手动完成可用的 lint、翻译、脚本及本地化测试；未安装 Clippy。

Rust 全工作区验证结果不能写成全绿。Task 1.4 直接相关的 Rust 测试、开发构建、资源检查和三项界面步骤通过。

## Task 1.5.1 验证

- `cargo test --locked -p argus-core --lib history`：95 项通过、4 项忽略。涵盖 owner/布局、实例边界、并发认领、父子目录、Windows 重解析点别名、硬链接、原版目录拒绝和移动/保留路径回归。
- `cargo test --locked -p argus-app --lib`：171 项通过、10 项忽略，包含活动身份仍为上游时不启用 Nexus owner 的测试。
- `cargo check --locked -p argus --bin argus`、`cargo fmt -p argus-core -p argus-app -p argus --check`、`git diff --check` 和 Conventional Commit 检查通过。
- 检查仅使用测试创建的临时目录；没有访问真实用户配置、活动安装目录、注册表、服务或设备。未运行完整工作区测试、主程序或安装器。
- `resources/app.json`、更新闸门、更新签名和版本校验、锁文件与安装器未修改。完整 Nexus 身份仍未激活。

## Task 1.6 验证

- 使用 Corepack 提供的 Node `26.13.1` 执行 `scripts/tests/dev-data.test.mjs`、`scripts/tests/owned-test.test.mjs` 和 `scripts/tests/nexus-identity.test.mjs`：14 项通过，0 项失败。覆盖 Rust 同款工作区哈希、其他工作区标识拒绝、不同测试标签隔离、自定义历史保留及原版同名哨兵保留。
- 对 17 个受影响 Node 脚本及测试文件逐一运行 `corepack pnpm exec node --check`，均通过；`git diff --check` 和 `corepack pnpm commitlint --message "fix: protect development and test data cleanup"` 通过。
- 测试仅使用身份资源、虚构路径和系统临时目录，没有读取或写入真实用户配置、活动安装目录或设备。没有运行应用启动、开发重建、Rust 构建或完整测试套件。
- 为避免清除未知位置，开发历史设置指向非默认目录时 Node 数据清理会拒绝运行，目录与其中的数据保持原样。运行时身份仍为上游 Argus，Task 1.5/1.5.1 的 Nexus 运行时适配仍未激活。

## Task 1.7 验证

沿用固定 Rust `1.100.1-x86_64-pc-windows-msvc`、现有 MSVC/SDK 和项目 Node `26.13.1`，Rust 使用 `ARGUS_LOCALE=en-US`；Cargo 构建与测试命令均使用 `--locked --offline`。

- `cargo test -p argus-app --lib nexus_test::tests`：3 项通过，覆盖当前/错误产品、正式/开发 id、缺失/重复/畸形参数、维护模式和只读构建查询。
- `cargo test -p argus --lib commands::dispatch::tests`：2 项通过，覆盖后台与主线程分发前拒绝系统操作，保留本地控制和退出。
- `cargo test -p argus --lib native_runtime::tests`：1 项通过，使用虚构根核对两个数据目录；正式、开发与他方测试 id 不跟随测试根。
- `cargo test -p argus --lib isolated_test_identity_never_checks_installed_image_state`：1 项通过；安装状态查询闭包在测试身份下没有执行。
- `settings_unread_at_start_hold_back_what_they_decide` 与 `history_settings_move_clear_and_reset_through_sampler_and_dispatch`：各 1 项通过。收尾审查发现新拦截会影响原有历史测试，已用显式普通模式在临时树保留原行为覆盖，实际隔离启动仍启用拦截。上述聚焦 Rust 共 9 项通过。
- 身份、开发数据、精确测试目录三组 Node 测试共 14 项通过。辅助编译启动脚本 `leak-build.test.mjs` 另有 1 项通过，`build-leak-tools.mjs` 的语法检查通过。
- `cargo fmt -p argus-app -p argus -p argus-window-probe --check`、`node scripts/notices.mjs --check` 通过。锁文件仅新增探针对既有工作区 `argus-app` 的依赖，没有增删第三方包。
- `cargo build -p argus --bin argus` 最终开发构建通过。`cargo build --release -p argus-window-probe --features capture` 最终正常入口构建通过；新增 `build.rs` 复用项目运行库配置，解决共享身份依赖带入空 `msvcrt.lib` 后的链接缺失，未改变全局工具链或 `RUSTFLAGS`。前期曾用临时链接参数构建，最终证据采用无临时参数的正常入口。
- `node scripts/build-leak-tools.mjs` 通过，先执行 10 组 C++ 参数解析 fixture，再构建时钟钩子与两个辅助程序。覆盖参数子串伪装、错误/重复 id、缺少测试开关和维护模式。
- 最终 `ui-shots task17-final-native-identity tools/window-probe/steps/about-links.json` 使用临时测试根和模拟快照，通过 6 张窗口捕获及命令检查；退出码 0，前台违规、拒绝控制与未空闲步骤均为 0，stderr 为空。测试配置及空临时根已清理，最终窗口证据归档于内层忽略目录 `archives.local/2026-12-11/task-1.7/`。
- 错误产品 id 与缺少测试开关的两组探针调用，使用不存在的虚构程序路径，在创建子进程前拒绝；主程序带测试标识与 `--argus-service` 的组合也在维护分发前拒绝。
- 13 份行为与交接文档的 `docs:lint` 通过，docs 引用覆盖 1,377 个文件；`git diff --check` 与两个提交首行的 Conventional Commit 检查通过。开发重建暂停已解除。

只访问测试创建的临时数据和项目构建产物，没有读取真实用户配置或活动安装目录，没有操作服务、任务计划、IFEO、安装器或驱动。活动来源仍为 `upstreamManifest`，更新仍固定 Unconfigured，签名与版本校验保留。未重建或运行发行主程序，未实测时钟注入；安装、管理员、驱动、完整工作区和跨系统检查未在本任务重跑，既有失败记录继续保留。

## Task 1.8 检查记录

初始收尾的 SCM 冲突模拟用例 4 项、嵌套工作区祖先保护用例 1 项和主程序 `cargo check --locked -p argus --bin argus` 通过。后续复核发现旧兼容路径仍用安装根的直接父目录定位 Program Files，嵌套开发根会取错位置；提交 `6d89ec96` 按受保护根组件数回溯，定向虚构路径用例 1 项通过。

检查只用模拟 SCM 回调和虚构路径，没有连接真实服务或 PawnIO，也没有访问真实用户配置及活动安装目录。没有运行完整测试套件、安装器、窗口截图或管理员验收。并发访问 PawnIO 的系统验收仍留在 Task 1.21；未通过前继续失败关闭。

## Task 1.9 检查记录

实现提交 `ec87c0e9` 将 Nexus 管理员任务、交接对象、grant、启动记录、撤销和兼容清理绑定完整实例 id 与 SID。缺少或不匹配归属的记录不参与授权、刷新或清理；撤销移除精确 Nexus 任务并保留受损记录。Argus 原任务与交接名称及无归属字段旧 grant 读取行为保留。

- 5 项定向测试通过，覆盖 grant 身份拒绝、受损记录保留、任务名称归属、生成的任务 XML 及正式/开发工作区交接命名。
- `git diff --check` 与实现提交首行 Conventional Commit 检查通过。
- 测试仅用虚构 id、SID、映像路径和系统临时目录；没有注册任务、连接真实服务、访问用户配置或活动安装目录，也没有操作 PawnIO。

未进行 Task Scheduler 注册、管理员启动或可丢弃环境验收。活动来源仍为 `upstreamManifest`，Nexus 身份未启用；更新仍固定为 `Unconfigured`。真实注册与安装验收留到 Task 1.21。

## Task 1.10 检查记录

实现提交 `64023fde` 为 MCP 产品身份、客户端配置、自动化管道、任务管理器诊断目录和安装失败日志增加实例隔离。完整实例 id 与会话、SID 共同区分管道。原有默认关闭、同用户/会话/完整性校验与命令参数保留。MCP 客户端配置继续提供当前程序的显式路径。主日志和 setup 报告沿用已有实例路径，反馈文案指向实际日志文件。

- 运行 `cargo test --locked --offline -p argus-app --lib automation::` 后，39 项通过。
- 运行 `cargo test --locked --offline -p argus-service --lib user_pipe::tests` 后，4 项通过。
- 主程序 `cargo check --locked --offline -p argus --bin argus`、九语本地化与资源检查、Node 身份测试、改动文件格式检查及 `git diff --check` 通过。
- 完整包格式检查发现 `argus-service`、`src-gpui` 等未修改文件已有格式差异；未格式化无关文件。

检查使用固定身份与虚构路径。未访问真实用户配置、活动安装目录、服务或 PawnIO。活动身份仍为 `upstreamManifest`，更新仍为 `Unconfigured`。未进行安装器、服务或 IFEO 实际操作。

## Task 1.11 检查记录

检查提交 `7d01d668` 为共享任务管理器 IFEO 归属边界补充回归覆盖。IFEO 预期值由实例受保护目录派生，恢复记录校验精确命令并验证 owner SID 格式。现有 `Prepared`、`Active`、`Restoring`、`Restored` 状态机继续保留，外部修改会阻止恢复覆盖。未完成恢复时，清理检查保留 launcher 和恢复工具。

- 运行 `cargo test --locked --offline -p argus-service --lib taskmgr::` 后，47 项通过、8 项忽略、0 项失败。
- `rustfmt --edition 2024 --check` 对三个改动 Rust 文件通过。`git diff --check` 也通过。
- 新增用例用虚构 Argus/Nexus 受保护路径检查双向拒绝覆盖、拒绝恢复和恢复文件清理阻断。注册表适配器测试只使用临时 HKCU 子项。

未读取或写入系统 IFEO，没有执行管理员恢复、真实服务、安装器或 PawnIO 操作。生产 IFEO 注册、恢复和卸载验收仍待 Task 1.21 的可丢弃环境。活动身份仍为 `upstreamManifest`，更新保持 `Unconfigured`。

## Task 1.12 检查记录

本工作包为安装目录增加独立的目标策略。路径比较按完整 Windows 路径组件进行，拒绝另一产品安装目录、两种产品的受保护根、当前产品和 Nexus 身份的数据根、父子目录重叠、`..` 非规范路径及重解析点别名；Windows 上根据文件属性识别所有重解析点，Argus2 这类边界同名目录不会被误判。安装器目录预览和复制辅助模式均在写入前调用同一拒绝检查。

Node 打包入口通过身份契约派生产品名、publisher、安装目录、卸载键、厂商注册根/产品键和产物前缀。NSIS 模板使用派生卸载键和厂商注册键写入安装位置记录、恢复位置及卸载信息，默认安装目录也由派生安装目录生成。当前 activeIdentitySource 为 upstreamManifest 时，安装元数据仍为 Argus；临时契约切换到 nexus 的测试确认会使用 Argus Nexus 元数据，未改变仓库中的活动契约。

- cargo test --locked --offline -p argus-app --lib installer_policy::tests：3 项通过。
- cargo test --locked --offline -p argus-app --lib installer::native::tests：8 项通过、1 项忽略、0 项失败；忽略项是已有的子进程夹具。
- rustfmt --edition 2024 --check 对本次两个 Rust 文件通过；git diff --check 通过。
- corepack pnpm exec node --test scripts/tests/nexus-identity.test.mjs scripts/tests/bundle.test.mjs：11 项通过；三个相关 Node 文件语法检查通过。

没有运行安装器、打包安装产物、注册卸载项、创建快捷方式、访问真实用户配置或活动安装目录，没有连接服务、操作 PawnIO、管理员任务、IFEO 或驱动。活动身份仍为 upstreamManifest，更新闸门仍固定 Unconfigured。

## Task 1.13 检查记录

实现提交 `f0855aff` 让安装器按活动产品身份运行 Nexus 专属维护钩子。只有正式 Nexus 身份才刷新管理员副本和服务；管理员副本继续按已有授权归属检查，服务不存在时不代为安装。子事务失败会显示九语待修复提示，并保留已有事务恢复行为；Argus 和开发身份不进入该维护路径。

- Node 身份、打包模板与安装文案定向测试 15 项通过。
- `argus-service` 身份测试 8 项、管理员事务测试 7 项、服务事务测试 26 项通过，另有 1 项既有用例忽略；Nexus 归属检查和主程序中断复制测试各 1 项通过。
- `rustfmt --edition 2024 --check` 对改动的 `admin/commit.rs` 通过，`git diff --check` 通过。`identity.rs` 整文件格式检查显示既有格式差异，本次只整理新增代码，没有格式化无关内容。
- NSIS 模板未编译，因为环境中未找到 `makensis.exe`；未运行安装器。

检查使用固定身份、虚构路径与临时数据。没有访问真实用户配置、活动安装目录、真实服务或 PawnIO，没有操作管理员任务、IFEO 或驱动。活动身份仍为 `upstreamManifest`，更新闸门仍为 `Unconfigured`。完整安装和已有副本维护验收留到 Task 1.21 的可丢弃环境。

## Task 1.14 检查记录

实现提交 `695b8da2` 为正式 Nexus 卸载增加账户与资源归属清理。卸载先运行管理员准备助手，普通用户会经系统 UAC 启动提升子进程；取消或失败会阻止删除安装文件。准备流程只撤销当前 SID 的 Nexus 管理任务和管理员运行入口，按 IFEO 恢复记录归属恢复任务管理器；发现其他有效账户、任务、运行时或服务引用时保留共享服务与必要文件。Run 项只按完整启动命令与 Nexus 安装器路径精确删除，Nexus 卸载模板不会通用删除同名 Argus 启动项、卸载注册或快捷方式。

数据默认保留。用户明确勾选后，清理 helper 只处理当前身份下的正式 Nexus Roaming/Local 数据根，拒绝非正式身份和不安全根，逐层固定目录句柄且不沿重解析点跟随。设置里配置的根内自定义历史被保留，外部历史根本不会被打开；无法解码的目录名和非空残留会以失败返回，避免报告清理成功。安装器提示明确包括导入快照和备份，九种语言均已补齐。

- `cargo test --locked --offline -p argus-service --lib cleanup::tests`：8 项通过，覆盖临时数据根、外部 junction 目标、自定义历史保留及路径比较。
- `cargo test --locked --offline -p argus-service --lib nexus_uninstall`：2 项通过，覆盖仅删除当前 SID 运行时与按 IFEO journal owner 决策恢复/保留。
- `cargo test --locked --offline -p argus-service --lib uninstall_matches_only_current_nexus_launcher_commands`：1 项通过；`cargo test --locked --offline -p argus-app --lib nexus_test::tests`：3 项通过，测试启动身份拒绝卸载维护与清理 helper。
- Node 打包与安装文案定向测试 8 项通过；九语资源检查各 3,052 个键通过；`pnpm docs:lint` 与 `git diff --check` 通过。
- 整文件 Rust 格式检查显示多个已有格式差异，未对大文件做无关格式化。NSIS 未编译，当前环境没有 `makensis.exe`。

测试使用虚构身份和临时目录，没有运行安装器、触碰真实用户配置、活动安装目录、服务、IFEO、管理员任务或 PawnIO。更新仍为 `Unconfigured`，活动身份仍为 `upstreamManifest`。卸载、UAC、服务和系统集成的实际行为留到 Task 1.21 的可丢弃环境验收。

## Task 1.15 身份激活准备核对

Task 1.15 的身份接线已有前置支持。本次核对确认 `resources/nexus-identity.json` 仍将 `activeIdentitySource` 设为 `upstreamManifest`；应用配置、历史 owner、安装元数据和脚本均按该来源保持上游行为。静态检查发现更新签名原先直接读取 Argus manifest 公钥。实现提交 `1f024784` 已将签名信任配置按活动身份分流：上游身份继续读取原密钥，Nexus 身份使用空信任集，且不会读取上游 updater 配置。初始化和再次启用检查也改用同一信任集判断公钥是否为空。

Node 身份与安装派生定向测试 8 项通过，`argus-app` Rust 身份定向测试 5 项通过，原生宿主签名测试 6 项通过，`Unconfigured` 更新门禁回归测试 1 项通过。Nexus 安装元数据测试只在临时目录中使用模拟契约。

用户本次要求活动身份继续保持 `upstreamManifest`，因此最终切换未执行，Task 1.15 仍未完成。更新闸门继续保持 `Unconfigured`。Nexus 身份自身的独立根构建与启动仍待最终切换前验证。本次没有访问真实用户配置、活动安装目录、服务或 PawnIO，也没有运行安装器。

2026-12-11 补充完成独立临时测试根的构建与启动核对。`cargo build --locked -p argus --bin argus` 通过；随后构建发布版主程序和带 capture 的窗口探针也通过。使用仓库虚构 fixture、测试标识 `dev.argus.taskmanager.test.fixture-startup-20261211b` 和 `target/task-1-15-fixture-root-20261211b`，由窗口探针直接启动发布版主程序，约 155 ms 创建隐藏窗口，退出码为 0，前台违规为 0，stderr 为空。临时根内只生成该测试身份的 `APPDATA`、`LOCALAPPDATA`、设置、历史占位和诊断文件。

2026-12-11 首次运行现有 `scripts/test-dev-startup.mjs` 时，探针报告子进程退出码为 1、没有创建窗口、前台违规为 0。源码核对发现应用要求测试身份同时带 `--test` 或 `--fixture`；启动包装器传了测试标识但漏传 `--test`，因此应用在窗口创建前拒绝启动。包装器现已补上传入 `--test`，并在失败时同时保留 stderr 和 stdout，避免丢失探针的 JSON 退出报告。使用 `ARGUS_TEST_DATA_ROOT` 指向仓库 `target/startup-isolated-investigation` 后重跑，visible 与 hidden 两种启动均通过，前台违规均为 0。脚本清理了随机测试身份目录。此验证覆盖当前 upstreamManifest 下的隔离启动包装器，不代表 Nexus 身份已激活。

硬编码交叉路径复核覆盖 `crates/argus-app/src`、`crates/argus-service/src`、`src-gpui/src`、`scripts`、`packaging` 和 `resources`。运行时身份、数据根、服务/管道、受保护根、安装元数据和测试根均从活动身份或 `resources/nexus-identity.json` 派生。发现的 Argus 路径均落在上游活动身份兼容分支、Nexus 对 Argus 服务和旧目录的冲突保护、测试断言或虚构 fixture 中，没有发现当前活动路径将 Nexus 资源交叉写入 Argus 的入口。`src-gpui/src/updater.rs` 仍保留上游 Argus 产物名和路由常量，当前由 `Unconfigured` 门禁和空 Nexus 信任集阻断，独立 Nexus 更新源启用前仍需另行替换或绑定。

本次没有访问真实用户配置、活动安装目录、服务或 PawnIO，没有运行安装器、写入系统项、切换活动身份、推送或发布。活动身份仍为 `upstreamManifest`，更新闸门仍为 `Unconfigured`。

2026-12-12 补充更新产物与路由的身份绑定，实现提交 `ce4d2603`。`updater.rs` 的 GitHub 仓库、官方清单/下载镜像、来源标签和 `Argus_<version>_<arch>-setup.exe` 前缀统一由 `ReleaseProduct` 选择；只有 `UpstreamManifest` 返回原有元数据。Nexus 身份没有发布配置时不生成候选来源、清单地址、安装包地址或缓存文件名；即使直接构造来源对象并提供上游地址，也会拒绝路由。上游身份继续使用原仓库、镜像、代理顺序、文件名和 URL 校验。清单字段 `argus` 与现有签名协议属于兼容项，保持原样。此项完成了上文所述常量的身份绑定准备，不构成 Nexus 独立更新源已实现或启用。

本轮 `ARGUS_LOCALE=en-US cargo test --locked -p argus --lib update` 58 项通过、0 失败；使用仓库 `target/task-1-15-updater-identity-test-root` 作为独立测试根。新增用例覆盖 Nexus 身份下三种线路、stable/beta、x64/ARM64、直接构造来源及上游/外部产物地址的拒绝，上游既有路由、文件名、签名、缓存和 Unconfigured 门禁回归继续通过。`updater.rs` rustfmt 检查、提交信息检查及 `git diff --check` 通过。未重跑完整工作区、应用构建或界面启动；本次不改变界面和启动参数。开发脚本的自动重建暂停已解除。

本轮只修改仓库源码并进行隔离验证；活动身份保持 `upstreamManifest`，渠道保持 `Unconfigured`。Task 1.15 的最终身份切换仍未执行；独立源、产品/架构/渠道签名绑定、缓存归属和真实发布验收仍属后续工作。

2026-12-12 后续完成激活前缺口盘点，依据 HEAD `38168df0`，详见 [ACTIVATION-GAPS.md](ACTIVATION-GAPS.md)。确认仍有六组缺口：Nexus 默认快捷键关闭、九语普通品牌及服务/安装提示、主程序 PE 产品属性、任务栏附属窗口类与标题、活动身份测试的双分支准备，以及 Nexus 身份自己的隔离构建/运行证据。已有主窗口正式标题、数据/服务归属与安装元数据接线不能替代这些缺项；Task 1.15 不能表述为仅差活动开关。

本轮仅改盘点与交接资料。源码、配置和 Git 基线已静态核对；58 项更新测试沿用 `ce4d2603` 的结果，没有重跑代码测试、构建或窗口启动。未读取真实用户配置、活动安装目录或系统资源。活动身份保持 `upstreamManifest`，渠道保持 `Unconfigured`；独立更新源与完整签名/缓存归属仍归 Task 1.22，安装及特权实测仍归 Task 1.21。

盘点与交接的 5 份文档结构及链接检查通过，指向 docs/ 的引用覆盖 1,381 个文件；提交首行检查和 `git diff --check` 通过。该结果只证明文档检查与本轮差异核对，不增加产品运行或激活证据。

2026-12-12 完成 Task 1.15 的 G1 快捷键默认值准备。`Settings::default` 按活动身份选择 `hotkey_enabled`：upstreamManifest 保持开启，Nexus 默认关闭；组合键与显式值保留，未增加迁移。设置仍只持久化与活动身份默认值不同的项目，因此 Nexus 用户显式开启时会保存 true。

定向检查 `ARGUS_LOCALE=en-US cargo test --locked -p argus-app --lib hotkey` 通过，5 项通过、0 失败；覆盖两种身份的默认分支、当前 upstreamManifest 缺字段读取、Nexus 默认值下显式开启值的持久化表示，以及当前活动身份下 false/true 写盘后读取。`cargo fmt --check -p argus-app` 和 `git diff --check` 通过。此轮没有切换活动身份、构建或启动产品；Nexus 实际配置读取和启动证据仍待 G6，不构成 Task 1.15 激活验收。活动身份仍为 `upstreamManifest`，渠道仍为 `Unconfigured`。

## 已知限制

- 还没有配置真实的 Nexus GitHub 远端地址。
- 尚未进行远端写入认证，当前本地开发不依赖 GitHub 登录。
- 产品名、应用标识、安装目录、服务名和数据目录已有隔离支持，安装注册与目标目录约束已完成，但活动身份尚未切换；更新签名与官网也尚未独立配置。
- 本地兼容设计、应用内更新闸门和公开入口隔离已完成；完整身份、导入与自有信任链仍待后续任务。真实公开网址、社区、自有密钥与 Windows 代码签名条件仍未建立。
- 历史快照首轮只接受当前读取器支持的 v3/v4，不承诺转换已不支持的 v1/v2；不会为导入删除现有旧设置兼容逻辑。
- 原版与 Nexus 内核传感器并发尚无证据，方案默认拒绝冲突时的 Nexus 内核采样；不能宣称驱动层完全并存。
- 没有确认可丢弃 Windows 测试环境可用，不能据设计或已有普通权限证据声称安装/管理员验收通过。
- 完整 Rust 工作区测试有两项未通过；四个卸载 smoke 子测试及两个无关录制型 UI 步骤也未通过，详情见上方 Task 1.4 验证。尚未完成安装/升级/卸载实机、管理员与驱动路径或跨系统验收。

## 协作流程更新

2026-12-11 按用户反馈压缩 `AGENTS.md`、[WORKFLOW.md](WORKFLOW.md)、[PROMPTS.md](PROMPTS.md)、[REQUEST-TEMPLATE.md](REQUEST-TEMPLATE.md)、[tasks/plan.md](../tasks/plan.md)、[tasks/todo.md](../tasks/todo.md) 和本交接文件：相关任务合并为工作包；每个工作包选一个主要风险检查，通过即停止；保留安全门槛和已完成任务的历史检查记录。

## 建议下一步

G6 编译/构建/最小窗口矩阵及本轮 disabled 更新页观测已有证据，详见 [实际记录](G6-VALIDATION-RESULTS.md)。下一步按 [剩余观测入口](G6-REMAINING-OBSERVATIONS.md) 优先准备托盘 GUID 的只读测试观测，再补独立桌面的锁竞争编排；更新页其他状态和完整窗口历史写盘继续待办。复用仍有效的产物，不重复构建；主树保持 upstreamManifest、Unconfigured，最终切换继续待办。真实原版对照和完整并存归 Task 1.20，系统级验收归 Task 1.21。

## Task 1.15 G2 普通品牌与提示准备（2026-12-12）

实现提交 `c22db9d8`，从干净 main、`f9790a29` 继续。九语共 126 份文案文件的普通产品名改用 `{product}`，共享翻译入口按编译时活动身份契约解析产品名，覆盖开发标题、欢迎页、设置、托盘、版本提示、服务显示名/说明和操作错误；安装文案沿用已有 NSIS `${PRODUCTNAME}` 展开。保留上游来源、社区、Star、许可及第三方名称，不修改协议、文件名、版本或身份契约。占位符仅展开模板，不再次处理错误或路径参数中的同名字样。译文可按语言习惯省略产品名，其他占位符仍严格检查。

Nexus 分支将欢迎页与设置页的更新来源说明映射到已有渠道未配置提示，避免承诺拥有上游发布来源；上游分支仍显示原说明。Nexus 的 PawnIO 暂存路径错误映射到现有通用安全提示，上游固定路径原文保留。共享入口直接服务于现有开发标题、SCM 文案调用，未新增系统操作。

`ARGUS_LOCALE=en-US cargo test --locked -p argus-core --lib i18n`：8 项通过，覆盖九语原生文案解析、产品变量展开、参数不被二次替换、Nexus 更新文案/安全提示分流及既有翻译规则。`node --test scripts/tests/installer-locales.test.mjs`：4 项通过，覆盖全部安装语言的产品变量生成。`pnpm i18n`：九语各 3,052 个键通过。Rust 格式及差异检查通过。开发自动重建暂停已解除。

未构建或启动完整产品，未验证 Nexus 实际窗口、SCM 注册或 NSIS 安装；这些结果不计作 G6 或系统级验收。没有访问真实用户配置、活动安装目录、服务或 PawnIO，没有运行安装器、切换身份、推送或发布。活动身份保持 `upstreamManifest`，渠道保持 `Unconfigured`；G3—G6 与最终切换仍待完成。

## Task 1.15 G3 PE 产品属性准备（2026-12-12）

实现提交 `9e84fb74`，从干净 main、交接提交 `e3d3ba76` 继续。`build-support/app-resource.rs` 接入独立元数据选择模块：ProductName 与 FileDescription 使用活动产品名，CompanyName 使用活动 publisher；upstreamManifest 继续取上游清单，Nexus 分支取共享身份契约。LegalCopyright 始终保留上游原文，数值和字符串版本号、图标、manifest 及资源编译方式均保留。身份契约已加入 `cargo:rerun-if-changed`，未知来源或 schema 拒绝构建。

`ARGUS_LOCALE=en-US cargo test --locked --offline -p argus --test app_resource_metadata` 通过，5 项通过、0 失败，约 2 分 26 秒。覆盖上游字段保留、Nexus 字段选择及版权保留、当前未激活断言、未知来源和 schema 拒绝。编译同时成功执行当前上游身份的资源生成与编译；已核对生成 app.rc 的产品名、描述、publisher、版权与既有版本派生值，并确认 Cargo 构建依赖记录包含身份契约。Rust 文件经过 rustfmt；差异和提交首行检查通过。构建说明文档检查通过，docs 引用覆盖 1,384 个文件。开发自动重建暂停已解除。

没有修改活动契约、上游清单、版本、依赖或更新配置。测试只在内存里选择 Nexus 分支；未构建 Nexus 完整 EXE，未启动应用或读取其 Windows 文件属性，也未通过修改契约时间戳实测增量重建。Nexus EXE 与实际运行验收仍归 G6，Task 1.15 未完成；G4—G6 继续待办。未访问真实用户配置、活动安装目录、服务或 PawnIO，未运行安装器、推送或发布。活动身份保持 `upstreamManifest`，渠道保持 `Unconfigured`。

## Task 1.15 G4 任务栏附属窗口身份准备（2026-12-12）

实现提交 `ac6ec50e`，从干净 main、交接提交 `9649236a` 继续，G3 实现 `9e84fb74` 已核对。新增宿主模块 `shell/taskbar/identity.rs`，按活动身份选择监控与控制类名：上游名称保留，Nexus 使用兼容策略规定的 `ArgusNexusTaskbarMonitor` 与 `ArgusNexusTaskbarMonitorControl`。注册、创建和注销共用选择，两个附属窗口标题取 `config::product_name()`。经典任务栏 fixture 同步使用选择器，并将共享类注册测试串行化、销毁后注销，避免与生命周期测试争用。Windows 系统类名、测试替身 `ArgusTestTaskbar` 及其标题保留。

源码核对：产品窗口通过各自保存的 HWND 控制与销毁，监控只附着到本次选定的宿主；未发现两个产品类名用于全局查找。窗口探针的 `Search` 先核对目标 PID，任务栏相关截图查找的是独立测试替身，不需要修改步骤或探针。未据同名推断存在跨产品控制冲突。

`ARGUS_LOCALE=en-US cargo test --locked --offline -p argus --lib shell::taskbar::identity::tests` 最终通过，3 项通过、0 失败。覆盖双身份类名、当前未激活断言，以及两种名称各两轮注册、创建、标题核对、父子关系、当前进程归属、父窗销毁连带子窗销毁和类注销。生命周期使用消息窗口父级与不可见子窗口，不显示窗口或接入 Explorer。初次编译发现经典测试旧常量引用和测试 Win32 包装签名问题，修正后通过；补齐 fixture 类注销后最终复核亦通过（约 38 秒）。使用仓库 target 下的独立测试根，未写入用户配置。

Rust 格式、差异、提交首行及宿主文档检查通过；docs 引用覆盖 1,385 个文件。未运行经典任务栏布局测试、完整工作区测试、完整产品启动或截图检查，本轮证据不代替 Nexus 编译身份下的完整生命周期与界面验收。开发自动重建暂停已解除。未访问真实用户配置、活动安装目录、服务或 PawnIO，未运行安装器、推送或发布。活动身份保持 `upstreamManifest`，渠道保持 `Unconfigured`；Task 1.15 仍未完成，下一工作包为 G5，G6 和最终切换继续待办。

## Task 1.15 G5 双身份测试准备（2026-12-12）

测试实现提交 `5ba65e24`，从干净 main、交接提交 `80aab4a9` 继续，G4 实现 `ac6ec50e` 已核对。上游标签对象、解引用提交、只读远端保护与项目级维护者身份符合 UPSTREAM.json；原历史未修改。仅增加测试及共享 JSON fixture，未修改产品逻辑、活动契约、上游清单、版本、依赖或渠道配置。

Rust 与 Node 共用两种产品、9 种标识形态、4 种运行模式的矩阵，每侧验证 72 个同产品结果与 72 个跨产品拒绝结果，覆盖正式、开发、测试、非法哈希、空标签、下划线、空分段和路径分隔符。Rust 另验证当前活动 config 包装器与测试标识入口，保留原未激活断言。Node 在各自独立临时目录写入两种契约 fixture，通过实际 activeIdentity、installerMetadata、developmentIdentifier、testIdentifier 和 isActiveTestIdentifier 入口验证元数据、安装注册字符串、标识生成及拒绝边界；finally 清理临时目录，不操作注册表或安装程序。

固定 Rust `1.100.1-x86_64-pc-windows-msvc` 与项目 Node 环境核实后执行：`ARGUS_LOCALE=en-US cargo test --locked --offline -p argus-app --lib identity` 为 16 项通过；补充 `config::tests` 为 6 项通过，其中 1 项与前者重复，共 21 项不同用例，0 失败，涵盖新增配置包装器检查、原有上游活动身份及 Unconfigured 断言。`corepack pnpm exec node --test scripts/tests/nexus-identity.test.mjs` 为 11 项通过、0 失败。两份 Rust 文件经 rustfmt，差异与测试提交首行检查通过。开发自动重建暂停已解除。

活动身份保持 `upstreamManifest`，渠道保持 `Unconfigured`。Rust Nexus 分支仅在纯函数矩阵中覆盖；临时 Node 契约不改变当前仓库，也不证明 Nexus 编译身份、完整 EXE、配置读写或实际窗口启动通过。未访问真实用户配置、活动安装目录、真实服务或 PawnIO，未运行安装器、推送或发布。G5 准备完成，Task 1.15 未完成；下一步 G6 独立检出验证方案与构建/运行证据，最终身份切换仍须等待允许。

## 2026-12-18 应用身份与旧版联系入口清理

- 关于页移除原版 QQ 群、Telegram 频道及其命令入口，保留上游仓库来源链接与许可证/版权声明。
- 删除 9 种语言中已不再使用的原版联系人文案，更新诊断日志说明以避免在界面展示 `argus.log` 文件名。
- 开发热更新进程副本使用 `ArgusNexus.exe`，常规构建额外输出同名可运行副本，兼容原 `argus.exe` 构建目标。
- 更新设置与现有开关逻辑未修改。安装版主程序已迁移为 `ArgusNexus.exe`，旧 `argus.exe` 作为兼容入口由新版刷新，实机 runner 结果见本节上方的安装迁移验收记录。
- 验证通过：Cargo check、i18n 9 语言检查、Node 脚本语法检查、开发运行目录测试 2 项、`git diff --check`。全仓格式检查受既有未提交 Rust 格式差异影响，未执行自动修复。

本机发布配置 `corepack pnpm exec node scripts/build.mjs` 构建成功，生成 `target/release/ArgusNexus.exe`。该文件与 `target/release/argus.exe` 内容相同（SHA-256 `76804668740DECF5FAB1357224933982FE563404F5249AE9262D9F16E45E4031`），PE 资源的 ProductName 与 FileDescription 均为 Argus Nexus，ProductVersion 为 `0.8.0+1856.g4f0b542`。未启动程序或安装器。

## 2026-12-18 全量检查补充修复

- 修复启动项删除测试对管理员令牌和缺失机器 Run 键的错误假设。现在同时接受 Windows 合法的 `NotFound` 与 `AccessDenied` 结果，并在实际拒绝发生时继续校验诊断日志。
- 修复计划任务分类。当前用户登录触发器优先保持为 `userTask`，避免 COM 主体字段解析差异把自己的任务误归到 `otherTask`。实际创建、枚举、启用、停用和删除的定向测试通过。
- 调整 Program Files 缺失组件测试，使它验证实际安全边界。受保护父路径可被固定时检查 pin，当前运行器拒绝固定时检查暴露父路径，避免把运行器 ACL 状态写成产品逻辑失败。
- `cargo clippy --workspace --all-targets -- -D warnings` 通过。低资源串行 `cargo test --workspace --all-targets -j 1 -- --test-threads=1` 通过。之前并行运行曾因页面文件不足触发 `windows` 元数据映射错误。
- `pnpm test` 291/291 通过。未执行全仓自动格式化，`cargo fmt --all -- --check` 仍包含大量既有格式差异，避免覆盖工作区其他改动。

## 2026-12-19 特权服务复发后的复核

- 最新已知异常为 2026-12-19 15:55:19 的 SCM 7031。Windows 按已配置的 60 秒恢复动作于 15:56:19 重启服务。
- 本次复核时 `ArgusNexusPrivileged` 为 Running。受保护服务文件为 1859，SHA-256 与工作区 Release 一致。5/30/60 秒恢复动作和非崩溃失败恢复均已由 SCM 查询确认。
- 自动恢复有效，但偶发退出的根因未知。没有证据证明旧版 Argus 或 PawnIO 导致此次退出。旧 `ArgusPrivileged` 当前停止。删除旧版安装或 PawnIO 不是已证实的修复办法。
- 后续若再复发，需采集退出时刻的 Nexus 服务诊断与 Windows 应用程序/WER 事件。当前服务在运行，不需要用户手动操作。
- 补查 15:50–16:05 Windows Application/WER 后，未发现 `argus-service.exe` 的崩溃报告或转储。已有 WER 记录是前一日隔离 UI 测试的 `argus.exe`，与服务无关。当前会话没有管理员令牌，不能附加 LocalSystem 服务或配置系统级崩溃转储；因此崩溃根因尚不能从现存证据还原。

## 2026-12-19 特权服务恢复策略已更新到本机

- 服务源码现在采用 5/30/60/120/300 秒五次重启，随后停止重试；失败计数在连续运行一小时后清零。此前仅三次重启且 24 小时才清零，已有失败计数达到第三次。
- 新策略已通过 Argus Nexus 管理员维护模式应用到本机服务。已安装服务版本 `0.8.0+1859.ge2c2ac9`，与当前 Release 哈希相同：`FEBB3AAA17BFF0B38DD436DF8B624419822826571D7BB82D43639DE71A6C8A71`。SCM 查询确认新恢复延迟与非崩溃恢复开启；服务当前 Running。
- 已为 `argus-service.exe` 配置 Windows 小型崩溃转储，最多 2 个，存于 `%LOCALAPPDATA%\Argus Nexus\service-crash-dumps`，ACL 限制为 SYSTEM、Administrators 与当前账户。转储可能含进程内存敏感信息，排障后需清理转储和 HKLM LocalDumps 配置。
- 服务历史异常退出根因仍未知。没有人为终止服务验证，避免人为中断传感器服务。后续若再发生异常，自动恢复会按递增间隔执行，转储用于进一步定位。未运行安装包、未卸载旧 Argus/PawnIO、未提交或推送。

## 2026-12-20 发布前跨平台检查修复

- 在 macOS 目标 Clippy 预检中发现并修复 3 处跨平台问题。后台策略字段在非 Windows 目标保留为接口数据，两个导入模块的符号链接判断改为同时适配 Windows 重解析点和其他系统的符号链接。
- 本机已完成发布前检查。前端格式、文档、九语翻译、292 项 Node 测试、Rust 格式、workspace Clippy、workspace 测试、第三方声明、发布版本核对和差异检查均通过。
- 本机没有可用的 `aarch64-apple-darwin` Rust target。macOS 目标检查仍交由 GitHub Actions 做最终交叉目标验证。

## 2026-12-26 0.8.7 本地测试包（已构建，未推送）

- 已从 `v0.8.6` 本地准备 `v0.8.7`，当前本地标签指向提交 `98193306`。标签和提交均未推送，GitHub Release 未创建。
- 已移除 Nexus 安装包对旧 `argus.exe` 的安装复制。新版安装目录的主程序为 `ArgusNexus.exe`，升级时仍会关闭并删除旧版遗留的 `argus.exe`，卸载时也会清理它。
- x64 测试安装包：`target/release/bundle/nsis/Argus Nexus_0.8.7_x64-setup.exe`，11,567,506 字节，SHA-256 `29cfebef81e188cb2b2f0fcc2140cf74a183d129d02a4a22b344ff68a71d556b`。
- 主程序：`target/release/ArgusNexus.exe`，40,570,368 字节，文件版本和产品版本均为 `0.8.7`，SHA-256 `f35ef4ee61529239ca7be315f393a3b9d72ff56df411892f7026b500c7c5ee23`。
- 验证通过：与安装身份和打包流程相关的 Node 测试 19/19、`corepack pnpm docs:lint`（111 个 Markdown 文件、1,800 个 `docs/` 引用）、`git diff --check`。生成的 NSIS 脚本确认 `MAINBINARYNAME` 为 `ArgusNexus`、`LEGACYBINARYNAME` 为空，并只把主程序作为安装目录入口处理。
- NSIS 仍有已有的 `SkipIfPassive` 未引用警告，退出码为 0。安装器未在开发机运行，因此没有本机安装、升级或卸载实测证据。
- 初次构建曾发现打包脚本仍把内部构建文件 `argus.exe` 注入为兼容入口，该包已废弃。已修正脚本、补充测试并重建，以上哈希只对应修正版包。
- 真实管理员隔离环境的 NTFS 快速扫描、特权授权回收和外部功耗仍未验证，原有性能限制继续保留。

## 2026-12-26 磁盘分析扫描反馈与错误 13（进行中）

- 空间分析正在扫描时，按工作线程确认的文件数逐步显现 48 个彩色小块；这只表达扫描推进，不代表实际目录体积。最终准确空间树图逻辑不变。
- 快速扫描错误 13 有专门提示，并说明刷新保存授权或选择普通扫描。没有放松 NTFS 数据解析和边界检查。
- 验证：应用 `cargo check`、定向 Clippy、`disk-space` 隔离 UI 步骤、Node 测试 300/300 和 `git diff --check` 通过。`scanning-progress.png` 已目视确认色块进度、3,840 个文件和扫描提示同时显示。
- UI 步骤仍使用隔离模拟数据，没有把它当作真实扫描证据。错误 13 具体来自 NTFS 布局校验或授权读取的哪一支仍未证明。当前机器只有 `C:` NTFS 卷，普通权限无法挂载临时 VHDX 测试卷，因此没有运行真实管理员授权扫描，也没有扫描 `C:` 或个人磁盘，未修改解析器的安全验证规则。
- 本轮 UI 验证与文档更新已由 `d5e176d8` 本地提交，未推送。
- 全仓格式检查仍报告既有 `crates/argus-app/src/config.rs` 差异。本次只对受影响的前端 Rust 文件执行格式化，没有整理无关文件。
- 为真实复现准备了测试专用诊断：测试构建在布局校验拒绝数据时打印 `layout.rs` 行号，在 Windows API 返回 13 时打印调用阶段，正式构建不输出这些信息。`space::tests::lab_fast_volume` 已登记为 `NTFS fast volume` 实机测试组。
- 新增手动工作流 `.github/workflows/space-fast-volume.yml`，在一次性 Windows runner 上创建并格式化独立 NTFS VHDX，核对测试盘符对应这块虚拟盘，只将该盘符传给测试，结束时卸载并删除虚拟盘。VHDX 文件位于 runner 临时目录，扫描目标是新挂载的虚拟盘，不是 runner 的 C:。
- 本地验证：对应 Node 测试 7/7、全量 Node 测试 300/300、`cargo check --locked --offline -p argus-core`、`space::layout::tests::layout_and_truncation` 和目标 Rust 文件格式检查通过。工作流 YAML 和其中 PowerShell 步骤均通过本机解析。
- 真实 `lab_fast_volume` 尚未运行。工作流改动尚未推送，按用户要求不推送；没有扫描 C: 或个人磁盘。后续需用户明确允许推送后，在 GitHub Actions 手动运行该工作流。

## 2026-12-27 完整磁盘扫描开关（本地测试版已生成）

- 完整扫描开关默认关闭。普通和快速扫描均传递该选项，关闭时保留默认内存保护，开启时允许继续超过预算。开启状态会显示内存耗尽风险提醒。
- 修复自动化测试无法点击新按钮的问题。Debug 和 Release 隔离 UI 均确认按钮可切换，风险提醒随开关出现与消失。只使用模拟数据，未启动真实磁盘扫描。
- 空间扫描单测 3/3、严格 Clippy、目标文件 Rust 格式、i18n 9×3,178、Node 测试 300/300、隔离 UI Debug/Release 与 `git diff --check` 通过。
- 测试安装包为 `target/release/bundle/nsis/Argus Nexus_0.8.7+1958.gaffa908_x64-setup.exe`，11,587,725 字节，SHA-256 `A50D4CD6EF54F2148FCA431C9BE3C781597B09898DFD997D2032AFAFBD577D79`。未运行安装器。构建保留 NSIS `SkipIfPassive` 未引用警告。
- 未扫描 C: 或个人磁盘，未推送，尚未提交。真实 NTFS `lab_fast_volume` 与错误 13 根因记录不受本轮改动影响。完整扫描模式会放弃预算上限，内存耗尽时程序仍可能被 Windows 结束。

## 2026-12-26 NTFS 快速扫描错误 13 修复与隔离实测（完成）

- 管理员隔离 runner 上的 NTFS VHDX 首次复现错误 13，诊断日志确认 `STREAM_LAYOUT_ENTRY.Version` 为 1，而解析器只接受 2。Windows SDK 当前结构定义为版本 2，但版本 1 实测字段与本解析路径兼容。
- 解析器现在接受版本 1 和 2，仍拒绝其他版本；resident stream 的 AllocationSize 也按 Windows 返回值计入，和普通目录枚举一致。布局单测覆盖版本 1、2、未知版本、resident 与无簇流。
- 本机验证通过：`rustfmt --check crates/argus-core/src/space/layout.rs`、`cargo test --locked --offline -p argus-core --lib space::layout::tests::layout_and_truncation -- --exact`、`cargo check --locked --offline -p argus-core`、`git diff --check`。
- GitHub Actions 运行 `51953882624` 在管理员 Windows runner 的独立 NTFS VHDX 上通过，`space::tests::lab_fast_volume` 1/1。普通与快速扫描对照通过，VHDX 卸载和删除步骤成功。测试事实为 elevated=true、splitToken=false、secondVolume=true。
- 提交 `45720415`、`2ad82549` 已推送到 `worlt/argus-nexus` 的 `origin/main`。`Ray-lea/Argus` 上游 main 仍为 `c5319986`，未推送任何提交。未扫描本机 C: 或个人磁盘。
- 本次只覆盖快速扫描与普通扫描的隔离卷对照。特权服务安装、授权撤销和异常回收仍需后续专门测试，外部功耗测量仍未完成。

## 2026-12-27 扫描中空间预览横向铺满（已完成）

- 扫描中的空间分析预览改为按可用宽度计算，色块从左到右铺满预览区域，修复原先只显示左侧窄列、右侧空白的问题。
- 数据行仍位于上方，扫描中与完成态保持相同的“上方数据、下方分块”结构。
- 验证通过：`cargo build --locked -p argus --bin argus`、`cargo check --locked --offline -p argus --bin argus`、目标 Rust 文件格式检查、`corepack pnpm exec node scripts/ui-steps.mjs disk-space` 和 `git diff --check`。扫描中截图已目视确认横向铺满。
- 本地提交为 `9707ffe5`，未推送。界面步骤使用隔离模拟数据，没有扫描本机 C: 或个人磁盘。
- 全仓 `cargo fmt --all -- --check` 仍会报告与本次无关的既有格式差异，本次仅检查受影响文件，未改动无关文件。

## 2026-12-27 扫描预览与文件夹选择修复（已完成）

- 扫描中的空间树图现在会绘制布局算法合并出的“其余内容”块，真实扫描时不再只在左侧出现色块、右侧留下大片空白。
- 文件夹选择改用带主窗口父级的异步 Windows 选择器，选择过程中页面显示状态和取消按钮，避免原先后台选择器等待时页面空白或弹窗被遮住。
- 验证通过：目标 Rust 文件格式检查、`cargo check --locked --offline -p argus --bin argus`、空间布局单测 2/2、扫描任务单测 3/3、`corepack pnpm exec node scripts/ui-steps.mjs disk-space` 和 `git diff --check`。
- 本轮代码尚未生成新的安装包。隔离 UI 测试不打开真实文件夹选择器，因此真实 Windows 选择器仍需安装测试包后确认。

## 2026-12-27 修复版测试安装包（已生成）

- 已生成 x64 测试安装包 `target/release/bundle/nsis/Argus Nexus_0.8.7+1963.g681a43a_x64-setup.exe`。
- 文件大小 11,587,675 字节，SHA-256 为 `D76C86A2D571BB76478BD825F3266C1EBD1005D2B0A3E8FBB6B9AB2CEAE7C4A5`。
- 安装包包含扫描预览右侧空白修复和文件夹选择器修复。未在开发机运行安装器，等待用户安装测试。
- 打包仅保留已有 NSIS `SkipIfPassive` 未引用警告，构建退出码为 0。
