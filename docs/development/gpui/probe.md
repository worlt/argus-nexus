# 探针命令与相关测试

本页列出窗口探针接受的命令，以及检查界面平台路径、生成界面相关素材的测试与工具。
虚构历史写盘仍使用 `app` 转发 `sample` 与 `inspectLayout`，启用条件见[测试控制](test-controls.md#数据与命令)。
实际宿主更新门禁使用布局报告的 `updateGateObservation` 只读观测，启用条件及示例步骤见[布局检查的字段](test-controls.md#布局检查的字段)。

在 4K 图表实验中，可设置 `ARGUS_GPUI_CHART_DECISIONS=1`，对照原生 `mark` 与相邻的图层准入和分配事件。字段见[帧跟踪记录](../performance/frame-trace.md#前景与表面回收)。

## 探针命令

`run` 仅接受带 `--test` 或 `--fixture` 和当前活动产品完整测试标识的启动参数。探针会在创建子进程前校验参数；时钟钩子再逐个解析参数，并核对探针传入的标识。默认超时为 10 分钟。指定 `--stop-after` 时，探针在实例退出期限后再等 30 秒，两者合计最长 3 小时，可用于同一进程的两小时内存对照。

步骤的 `probe` 向探针发送一行命令，写法见[步骤的键](verification.md#步骤的键)。除 `app`、`mark`、`observe`、`commit-limit` 和 `clock` 外，命令在主窗口出现后才生效。`app {"inspectLayout":"标签"}` 的 `ui-layout.trayObservation` 可只读核对本进程实际托盘通知的 GUID 与结果，字段见[布局检查的字段](test-controls.md#布局检查的字段)，无需操作通知区。

实时测试实例只开放设置导入弹窗中只读的 `import-preview` 单击；实时 `formValues` 只接受 `importSource`。导入提交、撤销及其他单击仍须在 fixture 模式下验证，不能由实时测试控制触发。

### 窗口命令

| 命令 | 作用 |
| --- | --- |
| `app <JSON>` | 向测试实例的标准输入转发一行测试控制 JSON |
| `size <宽> <高>` | 把客户区调整为该逻辑尺寸，输出 `resized`。按窗口的 DPI 换算为物理像素并向上取整，100% 缩放下与物理尺寸相同 |
| `size <宽> <高> px` | 把客户区调整为该物理尺寸，输出 `resized`。用于须固定画面像素数的测量，如 `perf-native.mjs` 及其场景 |
| `move <dx> <dy>` | 移动窗口，每个方向不超过 32 像素 |
| `hide` | 隐藏窗口 |
| `show` | 输出 `restoring` 并在最底层显示，不激活窗口。探针发现原窗口失效时输出 `windowGone`，此后 `show` 会请求原进程重建，找到新窗口后输出 `shown` |
| `close` | 发送关闭按钮的 `WM_CLOSE` |
| `minimize` | 不激活其他窗口地最小化 |
| `begin-move`、`end-move` | 发送 `WM_ENTERSIZEMOVE`、`WM_EXITSIZEMOVE`，模拟拖动窗口的开始与结束 |
| `preview-active`、`preview-inactive` | 在 Mica 背景窗口上发送 `WM_NCACTIVATE` 切换边框外观而不转移输入焦点，输出同名事件 |
| `mark <标记>` | 立即记录一次资源样本（进程、GPU、线程与捕获统计），输出 `mark` |
| `watch`、`unwatch` | 开始、停止观察窗口的呈现帧，其统计随 `sample` 与 `mark` 输出 |
| `stall-ui <毫秒>` | 把界面线程挂起这段时间（最长 10 秒），输出 `ui-stall` |
| `observe <进程 ID,…>` | 替换额外观测的进程 |
| `commit-limit <MiB>` | 设置测试作业的提交上限（128 MiB 至 2 GiB） |
| `clock` | 安装时钟钩子，见[环境变量](../environment.md#窗口探针) |

`size` 以逻辑像素为单位，与步骤文件的 `window`、`ui-shots.mjs` 的 `--width`、`--height` 和界面布局一致，同一步骤文件在任何显示缩放下得到相同的布局。`resized` 的 `width`、`height` 是调整后客户区的物理像素，`dpi` 是窗口的 DPI，`qpc100ns` 是调整生效的时刻。`shown` 同样带 `dpi`。

旧探针按物理像素理解 `size`，不在 `started` 中给出 `logicalSize`。`ui-shots.mjs`、`perf-native.mjs` 等脚本遇到这样的探针时要求重新构建。工作树没有自己的探针时，脚本借用主检出的探针（`scripts/lib/window-probe.mjs`），它是旧探针时同样需要重新构建。

`record` 与 `stop` 由脚本自己发送，步骤的 `probe` 不接受。录制命令为 `record [--from-first-frame] <目录> <毫秒> [左 上 宽 高]`。开始下一段录制时，上一段在后台写出。

截图与图像类的 `capture`、`capture-flyout`、`capture-window`、`capture-preview`、`compare`、`crop`、`sheet`、`frame-contrast`、`track-chart` 可作为子命令单独运行。进程检查类的 `inspect`、`startup` 与 `latency` 同样可作为子命令单独运行。

录制默认从捕获会话开始计时。使用 `--from-first-frame` 时，探针收到并保存首帧后输出 `recording-ready`，携带目录与首帧的 `qpc100ns`，从该帧开始计算录制时长。启动捕获会话后等待首帧的上限为 5 秒。

### startup subcommand I/O

`startup EXE [ARGS…]` starts on an inactive Desktop. The probe relays line-delimited stdin and child stdout/stderr.

With `ARGUS_GPUI_CONTEXT_DROP_SNAPSHOT`, the child reports read-only owner sets.

It compares dropping-renderer bindings with live renderers in the same device registry.

### startup result

Check `startup-result` for exit code and foreground violations. Forwarded input is not app acknowledgement.

## 独立桌面竞争

`competition EXE FIXTURE ROOT ID_A ID_B [SECOND_EXE] [MODE]` 在新建且不切换的 Windows 桌面验证单实例竞争。要求两个不同的完整活动产品测试标识、绝对路径、全新测试目录，以及与 ROOT 相同的 `ARGUS_TEST_DATA_ROOT`。

默认 `sequential` 模式从 EXE 隐藏启动首实例，同标识第二实例请求显示首实例；不同标识实例保持隐藏并建立独立接收窗口。可选 SECOND_EXE 指定后续实例的程序路径，省略时沿用 EXE；该路径同样须为存在且无重解析点的绝对文件路径。

`initial-race` 模式先挂起创建两个同标识进程，再连续恢复两个主线程，不等待任一进程先完成初始化，随后记录唯一获锁者和退出的转交者。`owner-takeover` 模式等待首实例自然退出，再启动同标识后续实例，记录它重新建立接收窗口的结果。两种模式都使用虚构 fixture 和独立临时数据根。

进程启动输出 `competition-started`，首实例就绪输出 `competition-owner`。转交与异标识就绪分别输出 `competition-handover`、`competition-independent`，最终输出 `competition-result`。事件记录 PID、HWND、可见性、退出码与前台违规。转交证据为实际发送进程成功退出及接收窗口由隐藏变为可见，不直接记录消息负载。

该命令只使用虚构 fixture。`sequential` 模式的实例在 30 秒后正常退出，两个新增模式使用较短的测试生命周期。阶段等待有超时限制，所有子进程在恢复执行前加入限额且关闭即终止的作业，失败时回收自有进程。外层编排负责总超时、清理前档案导出与精确目录清理；失败保留目录。

## 相关测试与工具

以下测试与工具检查界面的平台路径，或生成界面相关的素材：

| 测试或工具 | 作用 |
| --- | --- |
| `cargo test -p argus --test touch_input` | 检查触点标识复用、捕获丢失、多指接触、点按、双击、滑动取消、消息重入与长按菜单 |
| [`touch-input.json`](../../../tools/window-probe/steps/touch-input.json) | 用隔离窗口复核进程树、重新排序后的长按目标、菜单、图表、150% 界面缩放下的页面滚动及滚动条拖动与取消 |
| `cargo test -p argus --test image_atlas_edges` | 在始终隐藏的窗口中读取 GPU 绘制结果，检查放大、缩小、半透明及单纹素图片的四条边 |
| `cargo test -p argus --test display_reentry` | 检查显示器回调在窗口更新期间重入、连续通知合并、原生嵌套消息循环及窗口关闭后的延迟处理 |
| `cargo run -p argus --example display_reentry` | 在自身隐藏窗口的初始化回调内发送 `WM_DISPLAYCHANGE`，检查真实 Windows 消息路径 |
| `tools/window-probe/steps/backdrop-fallback.json` | 模拟 Windows 11 21H2 的背景能力判定，核对深浅主题的实色回退 |
| `pnpm test:startup` | 在独立 Windows 桌面运行开发脚本，检查默认启动和 `--hidden` 的窗口可见性 |
| `pnpm test:hold` | 以隐藏的隔离实例运行开发脚本，检查暂停期间的文件变更不触发重建、解除后只重建一次，以及此后的变更立即重建 |
| `node scripts/readme-previews.mjs` | 生成 README 的四张预览图 |
| `node scripts/guide-shots.mjs` | 生成使用指南的深浅主题截图 |

`image_atlas_edges` 在测试图块周围放置高对比度颜色，验证线性采样保持在图块边界内，防止放大的图像边缘混入相邻图标。`display_reentry` 示例保持窗口隐藏，不更改显示器设置。

`backdrop-fallback.json` 自带 `ARGUS_TEST_BACKDROP_BUILD=22000`，开发构建的隔离测试也可自行设置这一变量。变量仅对同时带有 `--test` 和独立测试标识的开发实例生效，保留原有合成渲染路径；`inspectLayout` 输出 `systemBackdrop` 与 `backgroundAlpha`。

`pnpm test:hold` 在 `vendor/` 下短暂写入一个不参与构建的标记文件。

README 的预览图为 1600×1000 像素的无损 PNG。隔离实例使用 125% 界面缩放直接绘制文字和图标，按捕获边框校准客户区尺寸，导出过程保留原生像素。预览展示名称、PID、CPU、内存、磁盘读写、网络和 GPU 列，并检查各列在硬件详情面板旁完整显示，无需横向滚动。
