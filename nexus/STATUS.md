# Argus Nexus 当前状态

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
