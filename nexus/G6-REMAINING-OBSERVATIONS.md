# G6 剩余观测入口

更新日期：2026-12-12。最新从主树 `4fa75692` 排查并修复 `classic_tests.rs` 高 DPI（168 DPI）仿任务栏未缩放尺寸导致的读数布局断言失败（`16b2b0a0`），主树与 G6 独立树全部 3 项 `classic_bar_` 测试均已通过；此前开发/发行 `settings unread` 与宿主更新门禁只读观测、虚构历史写盘、首锁竞争与自然退出后接管均已完成。实际结果见 [G6 验证记录](G6-VALIDATION-RESULTS.md)，任务状态只维护在 [todo](../tasks/todo.md)。本文件区分可复用证据与仍需准备的入口，不将入口设计计作验收。下节更新页观测保留当轮范围，后续产物哈希以本文末尾为准。

## 本轮已补的窗口观测

复用现有独立树的开发、发行 EXE 与 capture 探针；运行前逐一核对它们和契约、fixture 的 SHA-256，与上轮归档一致，没有重编或重跑 Rust/Node 定向测试。新标签为 g6-updates-<profile>-20261212-58acf0a6-v2，均使用完整 Nexus 测试标识、各自绝对临时根和虚构 fixture。

| 观测 | 本轮证据及限制 |
| --- | --- |
| 已禁用状态 | fixture 显式给出 disabled；自动检查关闭，状态卡没有检查/下载/重启按钮。提示文字也来自 fixture，不作为真实宿主门禁回答 |
| 自动检查、渠道、线路、代理 | 模拟窗口指针点击后画面仍禁用，没有展开选项；两种渠道及 auto/direct/proxy 三种线路分别显示，direct 隐藏代理卡，自定义代理没有编辑/保存表单 |
| 本地更新说明 | 通过无图标按钮的窗口坐标实际点击打开，再通过 Escape 关闭；说明来自构建嵌入的上游版本内容，只验证本地阅读能力，未点击其中外部链接 |
| 前台与收尾 | 两种 profile 各 9 项页面检查、8 张窗口捕获，退出 0、前台违规 0，stderr、未空闲及失败列表为空；清理前导出、4 个虚构哨兵哈希及精确清理通过，PID 均退出 |

首轮使用 clickAnchor 的脚本没有命中无图标按钮，2 个对话框断言失败；源码中的按钮没有记录该锚点，缺失锚点不会自动报错。该轮进程退出 0、前台违规 0、目录已清理，但不计入通过轮次。已保留首轮脚本、输入和失败输出；v2 改用对应窗口的逻辑坐标，并用可打开的本地说明验证输入有效。坐标依赖本轮窗口尺寸和布局，后续布局变化后不能直接复用。

原始证据在外层 archives.local/2026-12-12/g6/observations-58acf0a6/，成功轮位于 v2/，上轮 execution-bcc19ba4/ 未覆盖。此轮不证明真实更新请求、完整更新控件状态机或宿主回答到 UI 的端到端链路；上轮 Nexus 编译门禁、空信任集及空路由定向测试仍按原范围复用。

## 后续工作包

| 缺项 | 已核对入口与最小下一步 | 可接受证据与边界 |
| --- | --- | --- |
| 托盘运行 GUID | 已补 [只读观测](../src-gpui/src/shell/tray_observation.rs)，实际注册链路在 [gdi_icon](../src-gpui/src/shell/gdi_icon.rs)，tray_icon 负责像素生成。测试模式默认跳过创建，ARGUS_TEST_TRAY_OBSERVE=1 经完整身份校验显式启用；开发构建两次只读观测通过，实际 GUID、id、EXE、PID/HWND 及 ADD/SETVERSION 成功回执已归档 | 仅单个开发测试实例注册，非正式/发行/跨路径矩阵；删除最终回执、Explorer 重启和点击行为未验证。本轮发行历史检查未启用托盘观测；不得点击真实通知区或读取 Explorer 私有数据 |
| 锁竞争/二次启动转交 | [competition 探针](../tools/window-probe/src/windows/competition.rs)已在不切换的独立桌面验证开发/发行同路径及各自等哈希副本跨路径：同 id 第二进程退出 0、首实例由隐藏变为可见，异 id 建立独立接收窗口且同时存活；后续同时抢首锁及自然退出后接管也已通过 | 已记录实际 EXE 路径、PID/HWND、可见性、退出码；未直接截获消息负载/回复。强制终止后的 abandoned mutex 与不同工作区构建仍未覆盖；不得在当前桌面二次启动 |
| 真实任务栏附着 | 2026-12-12 已查明并修复 `classic_tests.rs` 在 168 DPI 下未缩放仿任务栏尺寸导致的 `tiles=0` 失败（`16b2b0a0`），主树与 G6 Nexus 独立实验树全部 3 项 `classic_bar_` 测试及 3 项任务栏身份测试均通过，详见 [G6 实际记录](G6-VALIDATION-RESULTS.md) | 替身只证明测试宿主内的窗口行为。真实 Explorer 附着仍未执行，不操作现用任务栏补证 |
| 完整窗口历史写盘 | 已补 [显式虚构入口](../src-gpui/src/test_history.rs)，开发与完整发行窗口各四个 sample 经 Sampler 通道及实际记录器落盘；关闭写入器后在进程存活时读回范围、CPU 和完整 owner，导出/哨兵/精确清理通过 | 只覆盖 fixture worker，未执行真实 Collector、维护或历史页真实查询。默认 fixture 仍使用 inactive，不启用 live，不读取真实历史；发行轮临时根已删除，开发轮旧哨兵根保持保留 |
| 更新控件剩余状态 | 已补 [实际宿主只读入口](../src-gpui/src/updater/observation.rs) 与 [settings unread 启动等待覆盖](../src-gpui/src/test_settings.rs)：开发/发行常规更新门禁观测，及开发/发行 `settings unread` 独占锁隔离观测均已通过（`app.settingsUnread` 优先于渠道未配置、历史禁用、原 `settings.json` 字节不变，关闭开关返回 null）。通知/更新内容偏好交互及完整控件矩阵仍待补 | 只读内存观测与模拟页面分别记录，不计作宿主到更新页完整接线或网络调用计数；不请求真实更新、不启动安装器。既有门禁注入测试按原范围保留 |

同时抢首锁与退出后接管已在 [G6 实际记录](G6-VALIDATION-RESULTS.md)末节完成，竞争档案在外层 archives.local/2026-12-12/g6/competition-7545acb9/。首锁模式没有覆盖强制终止后的 abandoned mutex 路径。

当前开发 EXE 为 `48ebd340…`，完整发行 EXE 为 `04f4f49f…`，实验探针为 `6493b88a…`。旧开发 `4488d9de…`、`d90a251e…`、`b64d31a5…` 和旧发行 `e9b78ff6…`、`5132ea38…`、`1a27b071…` 仅代表当轮范围。最新开发/发行 `settings unread` 观测记录见外层 `archives.local/2026-12-12/g6/settings-unread-6ecff08d/` 与 `settings-unread-release-2ed4f085/`。G6 现有本地可隔离观测均已齐备，下一步可等用户决定是否推进最终身份切换（Task 1.15），或继续在可丢弃/隔离边界内补齐其余细项。若继续改实验树，先归档当前差异，再重建受影响产物；实验契约与活动断言不得合回主树。

主树始终保持 upstreamManifest、Unconfigured，Task 1.15 与最终身份切换未完成。真实原版保护与完整并存归 Task 1.20，安装/管理员/服务/PawnIO 归 Task 1.21，独立发布链归 Task 1.22；本轮没有扩大这些访问范围。
