# G6 独立树验证记录

## 仿任务栏读数布局失败排查与复测（2026-12-12，接续 4fa75692）

从干净主树 `4fa75692` 排查此前 `classic_bar_fits_whole_readings_and_restores_after_translation_on_either_axis` 在 `classic_tests.rs:159` 失败的原因。主树 `upstreamManifest` 下先直接复现同一失败；诊断输出确认当前窗口 DPI 为 `168`（`scale = 1.75`），而 `classic_tests.rs` 的仿任务栏高度/宽度固定为未缩放的 `48` 物理像素（约 27.4 DIP），低于 `TaskbarStyle::Curves` 绘制双行曲线块所需的最小高度，导致布局退化为单行文本、`tiles = 0`（实际窗口位置与按钮收缩逻辑均正常，并非 Nexus 身份问题）。

已在主树提交 `16b2b0a0` 将 `src-gpui/src/shell/taskbar/classic_tests.rs` 中全部 96-DPI 逻辑像素尺寸统一按 `GetDpiForWindow(host)` 缩放（96 DPI 下数值完全不变，高 DPI 下保持同比例），随后同步该测试文件到 G6 独立实验树（不改动生产代码，无需重建开发/发行 EXE 或探针）。

实际检查：主树 `upstreamManifest` 下 `rustfmt --check` 与全部 3 项 `classic_bar_` 定向测试通过；G6 独立实验树（`activeIdentitySource = nexus`）下全部 3 项 `classic_bar_` 测试与 3 项 `shell::taskbar::identity::tests`（含 `g6_taskbar_active_classes_match_nexus`）通过，退出码均 0。开发 EXE（`48ebd340…`）、发行 EXE（`04f4f49f…`）与探针（`6493b88a…`）未变更。测试仅使用进程内仿任务栏窗口，不访问真实 Explorer/任务栏；真实 Explorer 附着仍待可丢弃环境或实机交互范围，主树保持 `upstreamManifest`、`Unconfigured`，Task 1.15 与最终激活未完成。

## 发行窗口 settings unread 隔离只读观测（2026-12-12，接续 2ed4f085）

从干净主树 `2ed4f085` 接续，复用开发轮的 `settings unread` 观测入口、独占锁辅助、步骤、Nexus 实验契约与 capture 探针。构建前先归档 G6 独立实验树全部 28 份实验源码、原差异、状态和旧发行 EXE（`e9b78ff6…`）；未修改源码或重跑已有定向测试。正常 `scripts/build.mjs` 包含辅助程序，完整发行构建退出 0、耗时 560.126 秒，未使用 `--quick`、跳过辅助程序或生成安装包。

新发行 EXE SHA-256 为 `04f4f49f32b5900c3b4e4143c7ea3a295d404a1730de30a6e7c9338166755616`（39,534,592 字节）；开发 `48ebd340…`、探针 `6493b88a…`、fixture 与契约保持原值。旧发行 `e9b78ff6…` 已归档，仅代表此前更新门禁观测范围。

开启/关闭两轮共四项窗口检查通过，实际观测 `developmentBuild=false`。开启轮磁盘写入 `updateCheck=false, closeToTray=true, theme=light` 并真实独占锁定：实际宿主 `settingsUnread=true`、`settingsStartFailureRecorded=true`、`historyRecordingAllowed=false`、`savedUpdateCheck=true`（回退默认值）；`distributionDisabledKey=updater.channelUnconfigured` 而 `disabledReasonKey=app.settingsUnread`、`disabledReason` 等于 `status.error` 且含 `Argus Nexus`，证明发行构建下 `settingsUnread` 同样优先于渠道未配置；`gateEnabled=false`、`hasReady=false`、`generation=0`、`nextCheck=0`、`minisignKeyPresent=false`、`releaseProductConfigured=false`、`candidateSourceCount=0`、`pid` 与探针启动事件（PID 23804）一致。前端模拟 `ready`/`error` 切换不改变宿主观测；关闭开关轮（PID 8136）返回 `null`。

两轮应用及包装器退出码均 0、前台违规均 0，失败、未空闲与 stderr 为空。两轮导出诊断日志均含 `read settings` 与未读取警告、无 panic；导出 `settings.json` 的 SHA-256（`615ec086…`）与启动前写入字节完全一致，无 `settings.json.bad` 或 `settings.json.partial`。导出 6 份文件哈希、每轮四哨兵、测试身份目录、本轮两个临时根及 PID 清理通过（汇总脚本初版按不存在的 `exited.focusViolations` 断言导致关闭轮未启动，修正为统计 `foreground` 事件后直接汇总已通过的开启轮并补跑关闭轮通过，不重跑开启轮）。7 份主树受保护文件、28 份实验源码与原实验差异、上游标签与 1,657 条历史、只读远端和项目 Git 身份复核通过。

原始证据为外层 `archives.local/2026-12-12/g6/settings-unread-release-2ed4f085/`，`artifacts-before.json`、`build.exit.json`、`build-artifact.json`、`source-before.json`、`enabled/`、`disabled/`、`combined-summary.json` 与 `final-audit.json` 记录归档、构建、观测、导出与清理。主树 `upstreamManifest`、`Unconfigured`，Task 1.15 与最终激活未完成。仅补齐发行 fixture 下 `settings unread` 宿主只读观测，不代替真实采样/维护、历史页查询、真实任务栏附着、仿宿主读数布局修复或更新控件完整状态机。

## 开发窗口 settings unread 隔离只读观测（2026-12-12，接续 6ecff08d）

从干净主树 `6ecff08d` 接续，新增 `src-gpui/src/test_settings.rs`（显式 `ARGUS_TEST_SETTINGS_READ_PATIENCE_MS` 覆盖启动等待，仅在模拟快照、完整测试身份及绝对临时根下生效）、`updater::observation` 的 `disabledReasonKey` / `settingsStartFailureRecorded` / `historyRecordingAllowed` 只读字段、`scripts/lib/settings-lock.mjs`（Windows `FILE_SHARE_NONE` 独占锁辅助）与 `ui-shots.mjs --hold-settings-lock`，以及 `tools/window-probe/steps/settings-unread-observation.json`。不伪造 `SettingsStore::unread`，启动时真实独占打开测试 `settings.json`，窗口显示后释放锁以核对运行期与退出刷新均不覆写原文件。

主树 Node 定向测试 23 项（含独占锁加锁/拒绝读取/释放保留）、Rust 格式检查与 4 项定向测试通过。同步前先归档 G6 独立实验树原差异、状态和旧开发 EXE（`4488d9de…`），仅同步本次观测接缝，保留实验契约与活动断言。Nexus 编译身份下 4 项定向测试通过，开发构建退出 0、耗时 91.096 秒；新开发 EXE SHA-256 为 `48ebd340b8143931095512d9ecaa06b454e97754bcd84f8ebdda343174a593c4`，发行 `e9b78ff6…` 与探针 `6493b88a…` 未变。

开启/关闭两轮共四项窗口检查通过。开启轮磁盘写入 `updateCheck=false, closeToTray=true, theme=light` 并独占锁定：实际宿主 `settingsUnread=true`、`settingsStartFailureRecorded=true`、`historyRecordingAllowed=false`、`savedUpdateCheck=true`（回退默认值）；`distributionDisabledKey=updater.channelUnconfigured` 而 `disabledReasonKey=app.settingsUnread`、`disabledReason` 等于 `status.error` 且含 `Argus Nexus`，证明 `settingsUnread` 优先于渠道未配置；`gateEnabled=false`、`hasReady=false`、`generation=0`、`nextCheck=0`、`minisignKeyPresent=false`、`releaseProductConfigured=false`、`candidateSourceCount=0`、`developmentBuild=true`、`pid` 与探针一致。前端模拟 `ready`/`error` 切换不改变宿主观测；关闭开关轮返回 `null`。

两轮应用及包装器退出码均 0、前台违规均 0，失败、未空闲与 stderr 为空。两轮导出诊断日志均含 `read settings` 与未读取警告、无 panic；导出 `settings.json` 的 SHA-256（`615ec086…`）与启动前写入字节完全一致，无 `settings.json.bad` 或 `settings.json.partial`。导出 6 份文件哈希、每轮四哨兵、测试身份目录、本轮两个临时根及 PID 清理通过（关闭轮初版临时步骤文件因 PowerShell UTF-8 BOM 在启动前解析失败，改无 BOM JSON 后重跑通过）。7 份主树受保护文件、上游标签与 1,657 条历史、只读远端和项目 Git 身份复核通过。

原始证据为外层 `archives.local/2026-12-12/g6/settings-unread-6ecff08d/`，`artifacts-before.json`、`build-debug.json`、`enabled/`、`disabled/`、`combined-summary.json` 与 `final-audit.json` 记录构建、观测、导出与清理。主树 `upstreamManifest`、`Unconfigured`，Task 1.15 与最终激活未完成。仅验证开发 fixture 下 `settings unread` 宿主只读观测，不代替发行构建同一入口、真实网络/命令副作用或更新控件完整状态机；建议下一步补发行构建的 `settings unread` 同一只读观测。

## 发行窗口实际宿主更新门禁只读观测（2026-12-12，接续 fa0ff5a3）

从干净主树 `fa0ff5a3` 接续，复用开发轮的只读入口、步骤、Nexus 实验契约和 capture 探针。24 份实验源码与上轮 source-tested.json 哈希一致，构建前归档全部源码、实验差异及旧发行 EXE；未修改源码或重跑已有定向测试。正常 scripts/build.mjs 包含辅助程序，完整发行构建退出 0，总耗时 552.462 秒，未使用 quick、跳过辅助程序或生成安装器。

新发行 EXE SHA-256 为 `e9b78ff6e6b92abd86fae2f50fb7e46cb357adced399a41f7cda09e58e0f3ac7`；开发 `4488d9de…`、探针 `6493b88a…`、fixture 与契约保持原值。旧发行 `5132ea38…` 已备份，仅代表此前历史写盘及更早范围。

开启/关闭两轮共四项窗口检查通过，实际观测的 developmentBuild=false。保存 updateCheck=true 时，宿主仍 disabled、渠道原因键为 updater.channelUnconfigured、gateEnabled=false、无 Ready，generation/nextCheck 均为 0，无版本/检查时间且接收字节为 0；Nexus minisign 公钥不存在、发布产品未配置、候选来源数 0。前端 fixture 的 ready/error 回答切换后，完整宿主观测保持不变；观测关闭轮返回 null。PID 与探针启动事件一致，没有执行检查、下载或安装命令。

两轮应用及包装器退出码均 0、前台违规均 0，失败、未空闲与 stderr 为空。清理前导出自有档案，10 份导出文件哈希通过，开启轮设置保留 updateCheck=true；每轮四个虚构哨兵未变，两个测试身份目录、本轮两个临时根已精确删除，PID 均退出。旧轮保留根未处理。7 份主树受保护文件哈希/blob、24 份实验源码及原实验差异、上游标签与 1,657 条历史、只读远端和项目 Git 身份复核通过。

原始证据为外层 archives.local/2026-12-12/g6/update-observation-release-fa0ff5a3/，build.exit.json、build-artifact.json、source-before.json、enabled/、disabled/、scratch-cleanup.json 与 final-audit.json 分别记录构建、输入、观测、导出和清理。主树 upstreamManifest、Unconfigured，Task 1.15 与最终激活未完成。仅补齐发行 fixture 下实际宿主只读观测，不证明网络调用计数、更新页真实后端接线或完整命令矩阵。建议下一步准备 settings unread 的隔离只读观测；真实采样/维护、历史页查询、真实任务栏与既有仿宿主布局失败仍待处理。

## 开发窗口实际宿主更新门禁只读观测（2026-12-12，接续 331584e1）

从干净主树 `331584e1` 接续，新增 `updater/observation.rs` 与 `inspectLayout.updateGateObservation`。实际执行门禁和观测共用无副作用的原因判断；观测直接读取宿主已有内存，不调用会撤销 offer、发布事件的 `status` / `require_enabled`，不执行检查、下载、缓存恢复或安装命令。仅显式 `ARGUS_TEST_UPDATE_OBSERVE=1`、fixture、宿主与窗口一致的完整活动测试身份及绝对临时根同时成立才返回数据，否则为 null。

先核对旧开发、完整发行、capture 探针、fixture 与实验契约哈希，归档实验树全部已有差异、23 份源码及旧开发 EXE。首次实验补丁预检查因 report.rs 的既有注释位置不同而拒绝，未应用任何部分；随后单独应用 updater 补丁并在原注释旁加入观测，不覆盖实验身份和活动断言。两项 Nexus 编译身份定向测试通过，覆盖入口条件拒绝，以及虚构 Ready/代次/等待条件在重复读取后不变、禁用原因与实际执行门禁一致。

开发主程序构建通过，补上前端模拟状态的对照字段后最终重建退出 0（1 分 32 秒）。开发 EXE SHA-256 为 `4488d9dee2df5e416023c7ec44fbe6cbe50f25bf93b7dd43c2130540d32ce994`；发行 `5132ea38…`、探针 `6493b88a…`、fixture 与实验契约保持原值，未重建发行或探针。

两轮经本树 ui-shots 隐藏启动，均使用新的完整测试标识和绝对临时根。开启轮保存 `updateCheck=true`，三次只读观测均为实际宿主 disabled、`updater.channelUnconfigured`、gateEnabled=false、无 Ready、generation=0、nextCheck=0，状态无版本/检查时间/接收字节。Nexus minisign 公钥不存在、发布产品未配置、候选来源数 0；禁用原因与宿主状态 error 相同，PID 与探针启动事件一致。前端模拟状态确实切换为 ready、error，而完整宿主观测保持相同；没有点击模拟安装入口。关闭开关轮的一项检查得到 null。

共四项窗口检查通过，两轮退出码与前台违规均为 0，stderr、失败与未空闲列表为空。自有档案在清理前导出，开启轮导出的设置仍保存 updateCheck=true；每轮四个虚构哨兵不变，自有测试目录、本轮两个临时根和 PID 均已清理。上轮保留的历史哨兵根未处理。档案为外层 `archives.local/2026-12-12/g6/update-observation-331584e1/`，开启/关闭轮分别为 `enabled/`、`disabled/`，实际输入和最终产物哈希见各轮 input.json。

只证明开发 fixture 窗口可读取实际宿主门禁及当前内存状态，不是宿主回答到更新页的完整接线，也不提供网络调用计数或全部命令副作用证据；已有门禁注入测试仍按原范围保留。发行新观测入口、settings unread 场景和更新控件完整状态机尚未实测。主树 `upstreamManifest`、`Unconfigured` 不变，最终激活继续待办。建议下一步补发行构建的同一只读观测，再按需要补 unread 条件。

## 发行窗口虚构历史写盘（2026-12-12，接续 3a6b805d）

从干净主树 3a6b805d 接续，复用既有 Nexus 独立树及开发轮的虚构历史入口。先保存实验差异、未跟踪源码和旧发行 EXE，逐一核对开发 EXE、capture 探针、契约、fixture 与步骤哈希；没有修改主树或实验树源码。使用固定 Rust 1.100.1 MSVC 和项目 Node 26.13.1，经正常 build.mjs 入口构建辅助程序与完整发行主程序，退出 0，总耗时 624.462 秒；未使用 quick 或跳过辅助程序。

新发行 EXE SHA-256 为 5132ea382d1554041159d909ecc031a4b87d117efc8ca71407e5695eba34e6c4。开发 EXE 保持 d90a251e…，capture 探针保持 6493b88a…，本轮未重建它们。实际 PE 产品名与描述为 Argus Nexus，publisher 为 Argus Nexus contributors，版权仍为 © 2026 Argus contributors，版本为 0.8.0+1712.gbcc19ba；版本中的旧检出号不代表未提交实验源码的完整状态，须结合归档补丁与源码哈希判断。旧发行 1a27b071… 已保留，只代表旧轮范围。

本轮使用完整测试标识 dev.worlt.argusnexus.test.g6-history-release-3a6b805d、全新绝对临时根、虚构 desktop fixture 及双历史开关，经本树 ui-shots 和显式 capture 探针隐藏启动。四个 sample 经窗口 Sampler 通道调用实际记录器；窗口存活时关闭写入器后从磁盘读回范围 1767225600000—1767225605000，首帧 CPU 为 12.5。owner 的 productId 为 dev.worlt.argusnexus、instanceId 为上述完整测试标识、purpose 为 active-history、layoutVersion 为 1，导出 owner 与读回值一致。

一项窗口检查通过，应用及包装器退出 0，前台违规 0；失败、未空闲和 stderr 均为空。清理前导出配置、归属文件、2026-01-01.hist 及 idx/measure/proc/roll 配套文件，保存并复核 SHA-256；四个虚构哨兵保持一致。测试身份的 APPDATA/LOCALAPPDATA 目录已精确清理，PID 已退出。本轮剩余哨兵逐文件核验后删除，随后仅删除空目录，临时根已移除。

清理包装器初次因 PowerShell 5.1 将 JSON 数组套成一层对象数组而在数量校验处停止，当时未删除哨兵；修正数组接收后原检查通过，没有重跑窗口验证。上轮开发测试保留的两个临时根未处理，不将本轮清理结果扩展到它们。

本地证据为外层 archives.local/2026-12-12/g6/history-release-3a6b805d/：build.exit.json 和 build-artifact.json 记录构建，source-before.json 与实验补丁记录来源，run/input.json、run/summary.json、run/profile/ 和 scratch-cleanup.json 记录运行、导出与清理。实验源码、主树七份受保护文件及 Git 历史保护均保持原值。

仅补齐完整发行构建的虚构窗口到记录器写盘链路，不覆盖真实 Collector、历史维护/移动/恢复、历史页真实后端查询、正式身份或完整并存。真实任务栏和仿宿主读数布局失败仍未解决。主树 upstreamManifest、Unconfigured，Task 1.15 与最终切换继续未完成；建议下一步准备 fixture 下实际宿主更新门禁的只读观测。

## 开发窗口虚构历史写盘（2026-12-12）

从主树 `ce7a807e` 接续，独立 Nexus 树新增显式虚构历史模式，使用 `tools/window-probe/steps/fixture-history.json`。仅接收 fixture `sample`，经窗口持有的 Sampler 通道调用实际 HistoryRecorder，不创建 Collector、服务客户端、规则或维护线程；不启用 live。完整测试身份、双记录开关、绝对临时根及默认历史位置为启动前提，链接组件被拒绝。

独立树旧差异及开发 EXE 已先归档；开发重建退出 0，原本树 capture 探针 `6493b88ad95167f11560b8ab129c153abd21429db34907715ced0da32174780d` 未重建。初版成功后，收紧历史目录链接检查并避免普通 fixture 复制样本，重建后 v2 再验证。两轮证据均保留；包装器首轮 BOM 解析错误发生在启动前，修正后执行。

四个虚构样本时间为 `1767225600000/1000/5000/6000`（后三项为同一基准的毫秒偏移）。窗口存活时检查会关闭当前写入器，再调用实际磁盘读取 API；日文件范围 `1767225600000` 至 `1767225605000`，首帧 CPU 为 `12.5`。owner 产品为 `dev.worlt.argusnexus`，完整 id 为 `dev.worlt.argusnexus.test.g6-history-debug-ce7a807e-v2`，用途 `active-history`，布局版本 1。导出的 owner 与窗口读回值一致，实际日文件和配套文件在清理前导出并保存 SHA-256。

应用退出 0、前台违规 0、页面断言通过，无失败、未空闲或 stderr；四个虚构哨兵不变，自有 APPDATA/LOCALAPPDATA 目录精确清理，PID 已退出。主树七份受保护文件哈希及 blob 保持不变。证据在外层 `archives.local/2026-12-12/g6/history-ce7a807e/v2/`；`input.json` 记录最终 EXE、探针、fixture、契约与步骤哈希。主树保持 `upstreamManifest`、`Unconfigured`。

范围仅为开发构建的 fixture 窗口到真实记录器写盘；未执行发行新版入口、真实 Collector 线程、维护/移动/恢复或历史页的真实后端查询，不覆盖完整并存和原版真实资源保护。旧发行 EXE 的证据仅按旧范围复用。真实任务栏未验收，仿宿主读数布局失败未修复。下一步可补发行同一链路；最终激活继续待办。

测试身份目录精确清理已完成。剩余两个临时根各含四个虚构哨兵；自动审批策略拒绝递归删除，保留且记录于归档 `scratch-remaining.json`，不声明临时根已删除。文档检查、Rust 格式和差异检查通过，未运行全量测试。

## 替身任务栏附着定向检查（2026-12-12）

在已有独立 Nexus 实验树运行三项 `argus` 库内 classic taskbar 测试。测试使用测试进程创建的仿任务栏窗口，不访问 Explorer、真实任务栏或用户系统设置。

`classic_bar_remembers_the_minimum_and_refits_when_the_shell_changes_the_band` 与 `classic_bar_follows_the_tray_and_restores_within_the_strip` 通过，覆盖附属窗口附着、尺寸调整、跟随托盘区域变化及分离后的宿主布局恢复。`classic_bar_fits_whole_readings_and_restores_after_translation_on_either_axis` 在 `classic_tests.rs:159` 的可显示读数数量断言失败；窗口位置断言先通过，但本轮未查明该布局结果与预期不符的原因，因此该项不计通过。

测试命令为 `cargo test --locked -p argus --lib <测试名>`，使用项目固定 Rust 1.100.1 MSVC 工具链。未运行完整工作区测试，未启动完整应用窗口。证据仅说明 Nexus 实验编译配置下的仿宿主路径行为，真实 Explorer/任务栏仍未验证。实验树中原有未提交改动保持不变，主树活动身份仍为 `upstreamManifest`、更新渠道仍为 `Unconfigured`。

最新补充：2026-12-12 从 6275fdd5 补发行同路径及开发/发行跨路径的独立桌面竞争，详见末节；仅重建探针，开发/发行 EXE 复用已有哈希。

日期：2026-12-12。执行依据为 [G6 方案](G6-VALIDATION-PLAN.md)，起点为准备入口提交 bcc19ba4fe3655c492ef1b0fe2db0abdb330de4e。仅在独立树编译 Nexus 身份，主工作区不激活。

后续补充按末尾各节记录；较早的缺项和产物哈希只描述当轮产物，不能替代源码变化后的记录。

## 实验与证据范围

独立树为 target/worktrees/g6-nexus-20261212-bcc19ba4，detached 检出完整历史，没有 seed 主树产物。主树及上游 v0.8.0 的标签对象、解引用提交、1,657 条历史、祖先关系、只读远端保护及项目级提交身份均已核对。主树契约和受保护配置的 Git blob、SHA-256 在执行前归档。

独立树将 activeIdentitySource 改为 nexus，活动断言补丁保存在外层 archives.local/2026-12-12/g6/execution-bcc19ba4/。没有修改版本、上游清单、更新源、公钥、签名检查或发布门禁；没有继承 CARGO_TARGET_DIR、ARGUS_BUILD_ASSETS 或 RUSTFLAGS。Cargo 产物位于独立树自己的 target。固定 Rust/MSVC 与项目 Node 按既有环境说明加载，没有升级或重装工具。

执行中补齐原生成器遗漏的快捷键默认断言，并为 Nexus 实际编译分支增加嵌入信任集为空、活动更新路由与文件名为空的实验断言；更新初始化用本轮产品的测试标识。生成器补充提交为 f54ab1ac，只生成差异，主树产品测试仍保留上游活动期望，双身份 fixture 与上游兼容测试未删。完整补丁及各版差异均归档。

## 实际检查

下列 Rust 检查共执行 47 次用例，去重后为 45 个不同用例，均通过；重复项为配置构建身份与历史活动 owner 各 1 项。两组 Node 检查合计 16 项通过。没有运行完整工作区测试。

| 检查 | 结果与范围 |
| --- | --- |
| 主树 G6 入口回归 | Node 5 项通过，含完整补丁 git apply --check、只生成不应用及导出/清理边界 |
| Nexus Node 身份 | 11 项通过，覆盖实际活动契约、安装元数据、标识与跨产品拒绝 |
| Nexus Rust 身份 | identity 14 项、config 6 项通过；其中 1 项重复，不将两者当作 20 个不同用例 |
| Nexus 快捷键 | 5 项通过；缺字段默认为 false，显式 true/false 保存后读取保持一致，没有注册全局热键 |
| Nexus 历史 owner | 2 项通过，包含完整测试身份与 Argus 身份拒绝 |
| 虚构历史真实写入器 | 1 项通过；日文件可读，owner 的 productId、instanceId、purpose 与 layoutVersion 符合预期；清理前已导出并精确清理 |
| 品牌与文案 | Nexus 编译身份下 i18n 8 项通过，覆盖九语产品变量、参数不被二次替换、渠道未配置文案及既有翻译规则 |
| 任务栏 | 3 项通过，覆盖 Nexus 活动类名与两种产品名称的隐藏父子窗口生命周期；没有附着或操作 Explorer |
| 更新关闭边界 | 门禁、实际编译身份的嵌入空信任集、实际活动路由/文件名为空各 1 项通过；无真实更新请求 |
| PE 元数据 | 5 项通过，包含实际 Nexus 契约、上游兼容字段与未知契约拒绝 |
| 完整发行构建 | 正常 build.mjs 入口（包含辅助程序）退出 0；接续取证轮主程序用时 6 分 05 秒，没有改用 quick、跳过辅助程序或生成安装包 |
| 开发构建 | 原构建退出 0，用时 3 分 46 秒；接续轮直接复用，没有重跑 |
| 本树 capture 探针 | 带 capture 特性 release 构建退出 0，用时 2 分 04 秒；使用本实验树 EXE，没有回退到主树探针 |
| 两种配置窗口运行 | release/debug 各 1 轮通过，退出码均为 0；4 项页面断言、4 张窗口捕获通过，前台违规、拒绝控制、未空闲步骤、stderr 与 panic 均为 0 |
| 根隔离与清理 | 每轮 4 个虚构 Argus/其他标签哨兵的清理前哈希保持一致；两个完整测试 id 的配置及本地目录已精确删除，本轮 PID 均已退出 |

写入器使用完整标识 dev.worlt.argusnexus.test.g6-writer 和显式空临时根。实际日文件范围为 1767225600000—1767225605000，owner 为产品 dev.worlt.argusnexus、完整写入器标识、用途 active-history、布局版本 1。此项仅证明虚构采样经真实写入器成功，不能代表窗口录制已写盘。

## 产物与运行观测

两种 EXE 的实际 Windows 属性均为 ProductName/FileDescription = Argus Nexus，CompanyName = Argus Nexus contributors；版权保留 © 2026 Argus contributors，FileVersion/ProductVersion 均为 0.8.0+1712.gbcc19ba。发行 EXE SHA-256 为 1a27b071f570cf2df2edb7f2d8211fe9802e802c97f1a7697d296d39c9efc075，开发 EXE 为 9e74908aefb52c67012c1660a425fbf944c5c30808ee68eefbe52e1d4695badd，本树探针为 580560adb5649733e32924298091a3980aa0fed5e4fe458a5d978e941ed23cf7。

本轮标签分别为 g6-release-20261212-bcc19ba4、g6-debug-20261212-bcc19ba4，运行时均带本产品完整 test 标识、显式绝对测试根、hidden 与虚构 desktop fixture。按自有 EXE 精确定位 PID 后，探针只枚举该 PID 的窗口：两轮主窗口类均为 Zed::Window，标题分别为 Argus Nexus、Argus Nexus 开发版；隐藏单实例窗口类均匹配完整测试 id 加 -sic。PID、HWND、命令、探针/契约/fixture 哈希及 PE 字段已归档。

已查看四张窗口捕获：普通品牌及开发后缀正确，关于页显示 Nexus 官网、下载与反馈入口尚未配置，上游来源和社区明确标注为 Argus 上游。没有点击链接、更新或其他外部动作。fixture 中的显示版本 0.1.0、模拟版权及系统数字属于虚构回答，不能当作 EXE 真实属性或发布版本；真实属性以上述 PE 读取为准。设置页本轮只检查默认语言与外观页，不将截图当成快捷键缺字段读取或更新页控件证据。

自有档案在清理之前导出，保留设置、偏好、诊断及哨兵前后清单；scratch 只剩 APPDATA/LOCALAPPDATA 下的虚构哨兵。独立实验树保留供复核，其本地契约/断言差异没有合回主树。最终审计核对主树契约、上游清单、版本/锁文件和发布工作流共 7 份文件的原 SHA-256 与 Git blob 均未变，v0.8.0 和 1,657 条上游历史、只读远端保护及项目提交身份保持一致，开发重建暂停文件不存在。

## 结论边界

接续时已先读取全部已有构建记录，未发现仍在运行的构建进程。初次发行包装器将 Cargo stderr 进度误判为 PowerShell 错误，后一次记录未保存最终退出码；探针日志虽写有完成，预期 EXE 不存在。故保留这些不完整记录，并只补取发行正常入口与缺失探针的可靠结果，没有重跑已通过的定向测试。新增日志使用 resume 后缀，避免覆盖先前证据。

Task 1.15 与最终身份切换保持未完成。开发和发行产物只允许在完整测试标识、显式绝对临时根及虚构 fixture 下运行，不启动正式身份或默认开发身份。

本轮完成 G6 的编译身份、开发/完整发行构建与最小隔离窗口矩阵。托盘运行 GUID、真实任务栏附着、锁竞争/二次启动转交、更新页完整控件矩阵及完整窗口历史写盘没有运行证据；隐藏任务栏生命周期、配置缺字段和虚构写入器只按各自已测范围计入。后续可在现有访问边界内补必要观测，不将最小矩阵写成 G6 所有场景、最终激活或完整并存验收通过。

真实用户配置、活动安装目录、服务、PawnIO、任务、IFEO 与卸载项没有用于本轮核对。真实原版保护对照、普通权限完整并存留在 Task 1.20；安装与管理员行为留在 Task 1.21；独立发布源、完整签名/缓存归属留在 Task 1.22。

## 更新页补充观测（2026-12-12，接续 58acf0a6）

已核对主树 HEAD 58acf0a6、干净工作区与现有独立实验树；使用前重新核对开发/发行 EXE、capture 探针、fixture 和实验契约哈希，均匹配上轮归档。复用已有构建与定向测试，没有重编、切换主树契约或重新运行 Rust/Node 测试。

新增开发/发行两轮 disabled 更新页 fixture 观测，共 18 项页面检查、16 张窗口捕获，均退出 0、前台违规 0，stderr、失败和未空闲列表为空。模拟窗口指针点击后，自动检查保持关闭，渠道/线路/代理仍禁用；稳定版、测试版及 auto/direct/proxy 三种线路画面已核对，direct 隐藏代理卡，自定义代理没有编辑/保存表单。状态卡没有检查/下载/重启按钮。本地更新说明能实际打开并用 Escape 关闭，没有点击其中的外部链接。

首轮因无图标按钮没有 clickAnchor 锚点，2 个对话框断言失败，保留完整记录，不计入通过轮次；该轮应用本身退出 0、无前台违规且目录已清理。v2 改用窗口内逻辑坐标模拟指针，以实际打开本地说明作为输入有效性检查，没有修改产品代码或放宽断言。新归档为外层 archives.local/2026-12-12/g6/observations-58acf0a6/，成功轮在 v2/，原 execution-bcc19ba4/ 不覆盖。

每轮清理前均导出自有档案，4 个虚构哨兵哈希不变，完整测试 id 的 APPDATA/LOCALAPPDATA 目录已精确清理，所属 PID 已退出。主树原有 7 份受保护文件的 SHA-256 与 Git blob、upstreamManifest、Unconfigured、上游标签/历史、只读远端及项目 Git 身份已复核。

disabled 状态与禁用提示由 fixture 提供，本轮只证明对应 UI 的渲染和交互，不证明真实宿主回答或真实更新网络。托盘运行 GUID、锁竞争/转交、真实任务栏附着、完整窗口历史写盘以及更新页其他状态在该轮尚未覆盖；后续结果见下节。Task 1.15 与最终切换继续未完成。

## 托盘 GUID 补充观测（2026-12-12，接续 9a8a691a）

已核对主树 HEAD 9a8a691a 及干净状态、上游标签/1,657 条历史、只读远端和项目身份。新增测试观测模块，从真正发送给 Shell_NotifyIconW 的结构读取 GUID/HWND，连同 API 返回值关联完整测试 id、运行副本 EXE 与自有 PID；inspectLayout 只读取得记录，不重新计算 GUID，不读取 Explorer 私有数据，不触发托盘点击。保留最近 16 次调用；延时故障注入单独标记 simulated。

实际启动链路默认跳过测试托盘，首轮三项字段断言因此失败；应用退出 0、前台违规 0、目录已清理。随后新增显式 ARGUS_TEST_TRAY_OBSERVE=1，要求完整活动产品测试身份校验，默认行为保持原样。首轮不计通过，原始记录保留。

修改实验树前已归档其完整差异。只同步主树观测相关源码，Nexus 契约和实验活动断言留在独立树；开发主程序最终构建退出 0，用时 1 分 09 秒。原 capture 探针、fixture、实验契约哈希均与旧档案一致；发行 EXE 仍匹配原哈希。本轮未重建发行版、探针或重跑已通过的身份/更新定向测试。新增源码后的开发 EXE 已变化，旧开发哈希不再代表新产物；本轮 sourceSha256 见本地 v2/input.json。

v2 标签 g6-tray-debug-20261212-9a8a691a-v2，两项观测通过。完整 id 为 dev.worlt.argusnexus.test.g6-tray-debug-20261212-9a8a691a-v2，运行副本位于实验树自己的 target/native-validation 对应标签目录。实际 GUID 为 B9D4997A-4106-84A8-A653-30DAF16CC246，PID 20668、HWND 15927782，与探针独立 started/shown 记录一致。NIM_ADD（0）、NIM_SETVERSION（4）均返回 true 且 simulated=false，usesGuid=true、registered=true，两次读取 GUID/HWND 不变。

运行退出 0、前台违规 0，stderr、失败与未空闲列表为空。清理前导出及四个虚构哨兵哈希检查通过，两个精确数据目录已删除，自有 PID 已退出。原始档案位于外层 archives.local/2026-12-12/g6/tray-9a8a691a/，成功轮 v2/；没有覆盖旧证据。没有生成截图或点击托盘。原生正常退出沿用既有 worker shutdown 删除路径；本轮没有独立取得最终 NIM_DELETE 回执，不把 PID 退出当作删除 API 已确认。

此结果只覆盖 Nexus 开发构建下单个完整测试 id 与运行副本的注册，不证明正式身份、发行版新增观测、跨路径/多实例矩阵、Explorer 重启或点击行为。锁竞争、真实任务栏附着、更新其他状态和完整窗口历史写盘在该轮仍待办；锁竞争后续见下节。主树 upstreamManifest、Unconfigured、受保护配置及历史约束保持原样，Task 1.15 与最终激活未完成。

## 独立桌面锁竞争（2026-12-12，接续 65f1e895）

已核对干净主树完整 HEAD 65f1e895d39cd33d6cee7872b5c714d47d654410。复用托盘 v2 开发 EXE，SHA-256 为 b64d31a50fe6222102e5c76af478197c7cb614164004e97b84e0613ca9fc420d；fixture、实验契约及旧探针哈希与原记录一致。先导出实验树差异并保留旧探针，再仅同步新增 competition 探针源码。最终 capture 探针构建退出 0，用时 15.34 秒；中间一次路径字符串转义错误导致构建退出 101，修正及全部构建日志保留，不记为运行失败。没有重建主程序或重跑已通过的定向测试。

新命令校验完整活动测试 id、虚构 fixture、绝对临时根和全新目录；两个 id 同属于 Nexus，末尾分别为 g6-competition-20261212-65f1e895-a/b。创建不切换的独立桌面，所有自有进程挂起创建、加入内存限额且关闭即终止的 job 后再恢复。输入桌面的监视线程不迁移；每阶段有超时，外层总超时 200 秒，失败保留档案。

| 检查 | 实际观测 |
| --- | --- |
| 首实例持锁 | A PID 23072；主窗 HWND 919512 初始隐藏；接收窗 HWND 16124694 |
| 同 id 再启动 | PID 8572 实际运行，退出 0；A 主窗变为可见、PID 存活，接收 HWND 不变 |
| 异 id 独立运行 | B PID 24192；主窗 HWND 12126666、接收窗 HWND 17107578，保持隐藏且与 A 同时存活 |
| 收尾 | 三个进程退出码均 0、前台违规 0；未切换桌面；两份档案导出、四个虚构哨兵哈希及精确清理通过，三个 PID 均退出 |

同 id 发送进程在真实转交成功分支退出，接收端隐藏窗口实际显示，二者共同证明转交发生；本轮未直接记录 WM_COPYDATA 负载与原生回复值，不把该证据描述为协议抓包或输入焦点验收。异 id 的独立接收窗口和同时存活证明其未退出转交。没有截图、托盘点击或 Explorer 操作。

原始证据位于外层 archives.local/2026-12-12/g6/competition-65f1e895/，包含 input.json、运行事件、退出码、两份 profile、summary.json、实验差异和构建日志。新探针哈希以 input.json 为准，旧探针保留为 probe-before.exe，既有捕获证据按旧版本复用。7 份主树受保护文件哈希/blob、上游标签与历史、只读远端及项目身份保持一致。

本轮仅覆盖开发构建、同 EXE 路径、顺序启动的同 id 与异 id 场景；未覆盖发行/跨路径、同时竞争首锁、持有者退出后的接管或正式身份。真实任务栏、完整窗口历史写盘、更新其他状态及真实原版保护仍待对应工作包。主树保持 upstreamManifest、Unconfigured，Task 1.15 和最终激活未完成。

## 发行与跨路径竞争（2026-12-12，接续 6275fdd5）

起点完整 HEAD 为 6275fdd53b37ce4e9624684ece1d84d02a4c5644，主树初始干净。复核 competition-65f1e895 的输入与归档探针：开发 EXE SHA-256 仍为 b64d31a50fe6222102e5c76af478197c7cb614164004e97b84e0613ca9fc420d，发行 EXE 仍为 1a27b071f570cf2df2edb7f2d8211fe9802e802c97f1a7697d296d39c9efc075，旧探针为 18c56b721a3694400aeb35e163e518ca03c14a94f8bc2f3efa8e56951fbf2bd1；fixture 与实验契约哈希保持一致。没有重建主程序或重跑已有定向测试。

competition 新增可选 SECOND_EXE，仅改变后两个进程的映像路径，沿用绝对路径、重解析点拒绝、完整测试 id、独立根、受限 job、独立桌面及前台监视。实验树差异和旧探针先归档，仅同步该探针源码；capture 探针 release 构建退出 0，用时 27.71 秒，新 SHA-256 为 f1c67b55acb57db9522f057786f50b81445a8b73cdddb4c5ec1ee5b80c2064ac。旧五参数形式继续由发行同路径轮实际覆盖。

三轮使用各自全新测试根和 a/b 标识；跨路径轮的第二映像是实验树 target 下另一目录的同名 EXE 普通副本，运行前核对与源 EXE 字节哈希一致。实际 started 事件确认后两个进程使用副本路径；未将该结果称为跨工作区构建或不同版本兼容。

| 场景 | 首实例 PID / 接收 HWND | 同 id 第二 PID | 异 id PID / 接收 HWND |
| --- | --- | --- | --- |
| 发行同路径 | 18684 / 10421578 | 20904 | 6568 / 19073534 |
| 开发跨路径 | 26388 / 788474 | 21880 | 29128 / 4721396 |
| 发行跨路径 | 26876 / 9964360 | 2828 | 26792 / 18417720 |

每轮同 id 第二进程退出 0，首实例从隐藏变为可见且接收 HWND 保持不变；异 id 建立不同接收 HWND、保持隐藏且与首实例同时存活。九个退出码均 0、前台违规均 0，未切换桌面；六份自有档案均在清理前导出，每轮四个虚构哨兵哈希未变，六个完整测试 id 的 APPDATA/LOCALAPPDATA 目录精确清理，九个 PID 均退出。

原始证据在外层 archives.local/2026-12-12/g6/competition-6275fdd5/，按 release-same、debug-cross、release-cross 分目录保存输入、实际启动路径、事件、退出码、profile 与 summary；顶层保存编排、探针、构建日志和实验差异。旧 competition-65f1e895 档案保留。7 份主树受保护文件哈希/blob、上游标签与 1,657 条历史、祖先关系、只读远端及项目提交身份均复核通过；主树 upstreamManifest、Unconfigured，实验激活差异未合回。

本轮补齐上述顺序启动矩阵，不含同时抢首锁、持有者退出后接管、不同工作区编译、正式身份、直接 WM_COPYDATA 负载/回复或输入焦点验收。建议下一步补同时首锁与退出后接管；真实任务栏、窗口历史写盘、更新其他状态及真实原版保护继续待办。Task 1.15 和最终切换仍未完成。

## 同时抢首锁与退出后接管（2026-12-12，接续 7545acb9）

起点完整 HEAD 为 `7545acb9b5e52201823c32db7a0a5b57caf62cd7`，主树初始干净，活动身份仍为 `upstreamManifest`，渠道仍为 `Unconfigured`。复用 `competition-6275fdd5` 的开发 EXE `b64d31a50fe6222102e5c76af478197c7cb614164004e97b84e0613ca9fc420d`、发行 EXE `1a27b071f570cf2df2edb7f2d8211fe9802e802c97f1a7697d296d39c9efc075`、fixture、Nexus 实验契约和已有受限桌面编排。探针源码先归档旧版本和实验树差异，再在既有 Nexus 独立树重建 capture 探针，SHA-256 为 `6493b88ad95167f11560b8ab129c153abd21429db34907715ced0da32174780d`，旧探针 `f1c67b55acb57db9522f057786f50b81445a8b73cdddb4c5ec1ee5b80c2064ac` 保留。

竞争命令保留原有顺序模式，并增加 `initial-race` 和 `owner-takeover`。首锁模式先挂起创建两个同标识进程，再连续恢复两个主线程，不等待任一进程完成初始化。接管模式让首实例按 `--stop-after 2` 自然退出，再启动同标识后续实例。两种模式均继续使用新建独立桌面，不调用 `SwitchDesktop`，进程恢复前加入受限 job，前台监视线程留在输入桌面。

| 场景 | 结果 |
| --- | --- |
| 开发同时抢首锁 | 两个进程退出码均为 0，唯一获锁者建立主窗和接收窗，另一进程作为转交者退出 0 |
| 发行同时抢首锁 | 两个进程退出码均为 0，唯一获锁者建立主窗和接收窗，另一进程作为转交者退出 0 |
| 开发退出后接管 | 首实例先建立隐藏主窗和接收窗并自然退出 0，后续实例随后建立可见主窗和新的接收窗并退出 0 |
| 发行退出后接管 | 首实例先建立隐藏主窗和接收窗并自然退出 0，后续实例随后建立可见主窗和新的接收窗并退出 0 |

四轮共八个应用进程退出码均为 0，前台违规均为 0，桌面未切换。每轮使用两个虚构完整测试标识和四个哨兵目录，清理前导出档案，哨兵哈希保持一致，应用配置与本地目录精确清理，临时根在收尾时删除，所有记录中的 PID 均已退出。实际事件、输入、档案和失败身份探针均保存在外层 `archives.local/2026-12-12/g6/competition-7545acb9/`。

本轮证明了同标识进程的首锁竞争唯一性和自然退出后的再次获锁与窗口重建。首锁模式通过两次挂起创建后的同时放行观测，接管模式使用正常测试退出，未覆盖强制终止后的 abandoned mutex 路径、直接 WM_COPYDATA 负载/回复、不同工作区编译或真实身份。主树仍保持 `upstreamManifest`、`Unconfigured`，实验身份差异未合回。
