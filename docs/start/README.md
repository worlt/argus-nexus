# 什么是 Argus Nexus

Argus Nexus 是基于 Argus v0.8.0 开发的独立开源 Windows 任务管理器项目。它保留上游的进程、性能、服务、启动项、连接与历史功能，并加入极轻量后台模式、Argus 数据导入与 Nexus 自有更新签名。本页介绍 Nexus 的功能、来源与适用范围。

## 项目来源与定位

Argus Nexus 以快速、现代、信息丰富为目标。它基于 Argus v0.8.0 独立开发，来源与继承范围见仓库的[修改声明](../../NOTICE.md)。Nexus 保留上游的进程、性能、历史、服务、启动项、连接、文件占用与 AI 只读访问，并新增极轻量后台模式、Argus 设置导入与历史快照管理，以及独立的更新发布和签名信任链。

界面使用 Mica 材质，跟随 Windows 的强调色与深浅主题，图表曲线随屏幕刷新率连续移动。界面提供简体中文、繁体中文、英文、西班牙文、德文、日文、韩文、法文与俄文 9 种语言。

## 主要功能

下表列出 Argus Nexus 的主要功能及其说明页面。未标为 Nexus 新增的功能来自 Argus 上游基线：

| 功能 | 内容 | 详见 |
| --- | --- | --- |
| 进程 | 按应用、进程树或列表查看，支持搜索、排序与结束进程树 | [进程页](../guide/processes.md) |
| 性能 | CPU 的每个核心、频率、温度与功耗，以及内存、磁盘、网络与 GPU | [性能页](../guide/performance.md) |
| 历史 | 选择时间范围后单击曲线上的任一时刻，查看当时占用最高的进程 | [历史](../guide/history.md) |
| 服务与启动项 | 启停与删除服务、修改启动类型；启用、禁用或删除启动项 | [服务与启动项](../guide/services.md) |
| 连接 | 按端口查找连接及所属进程，可直接断开连接 | [连接页](../guide/connections.md) |
| 文件占用查询增强 | 延续上游 Argus 的拖放查询，新增 Ctrl+L、路径输入与确认后批量结束 | [文件占用](../guide/README.md#文件占用) |
| 进程调整 | 设置优先级、开启效率模式，或添加在每次启动时套用的规则 | [进程页](../guide/processes.md) |
| 托盘与监控 | 托盘图标实时显示 CPU 占用；桌面监控与任务栏监控常驻显示读数 | [常驻、托盘与快捷键](../guide/resident-mode.md) |
| 替换任务管理器 | 替换系统任务管理器，按 Ctrl+Shift+Esc 打开 Argus Nexus | [替换系统任务管理器](../guide/settings/task-manager.md) |
| 应用内更新 | 稳定版与测试版两个通道，后台下载，可查看更新内容 | [安装与更新](install.md) |
| 极轻量后台模式（Nexus 新增） | 隐藏窗口后关闭界面进程，按已启用的组件继续后台运行 | [启动与后台](../guide/settings/startup.md#极轻量后台模式) |
| Argus 数据导入与历史快照（Nexus 新增） | 预览后导入设置与界面偏好，并只读查看导入的历史快照 | [设置](../guide/settings.md) |

## 工作方式

Argus Nexus 由 Rust 编写，直接调用 Windows 的 NT 原生接口与 Win32 API 采集数据，不使用 WMI。界面基于 GPUI Kit 的原生组件绘制。

Argus Nexus 以标准权限即可查看全部进程。需要管理员权限的操作有两种执行方式：

- **特权服务**：可选安装的 Windows 服务，以标准权限运行 Argus Nexus 时，代为执行需要管理员权限的操作。
- **管理员运行**：以管理员身份启动 Argus Nexus。

两种方式都可在首次启动的引导或**设置 → 权限**中开启，权限的范围见[权限](../guide/settings/permissions.md)。

CPU 的内部传感器（例如每个核心的温度与电压）需要开启**内核传感器**，它依赖特权服务与签名的 PawnIO 驱动。各类读数的来源与限制见[硬件数据的来源与限制](../guide/hardware-data.md)。

设置、历史记录和诊断日志保存在 Nexus 独立的数据目录中，旧 Argus 数据可通过导入功能迁移。联网用途与数据处理方式见[隐私策略](../../PRIVACY.md)。

## 许可与名称

Argus Nexus 以 [GNU Affero General Public License 第 3 版或任何更高版本](../../LICENSE)（AGPL-3.0-or-later）发布，源代码托管在 [worlt/argus-nexus](https://github.com/worlt/argus-nexus)。Argus 上游由 [Ray-lea/Argus](https://github.com/Ray-lea/Argus) 维护。
