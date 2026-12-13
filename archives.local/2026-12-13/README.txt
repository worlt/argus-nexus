p3-1820/  第三阶段同步交接文件整理前的补丁、原交接和隔离测试数据。
p3-chain/  交换链合并、隔离窗口回归、全组件长测和峰值对照。含原始 JSON、10 份 CSV、截图、测试脚本、构建日志及二进制摘要。
p3-device/  设备创建与释放独立探针、软硬件渲染、早期及最终版交替对照、全组件保护和四种唤醒。含 20 组隔离进程结果和设备探针 CSV。
p3-device/  另补新旧各 1 轮约 60 秒无窗口对照，含 late.mjs、lateOld.log、late.log 和对应结果。

p3-recovery/  冷恢复驻留量与监控刷新对照。包含 current-long/current-repeat 原始输出、report.mjs、reuse.cpp、四组 CSV、汇总及 18 组隔离运行的 result.json 与应用日志；构建区分 f0c6505e 旧版、bfec7b11 早期 500ms 实验、0ddefe9e 上轮 3 秒版、554ad417 诊断中间版和 fe7908b1 本轮最终开发构建。
