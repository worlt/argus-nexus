# Argus Nexus 项目管理

这里记录 Argus Nexus 的来源、开发约定、阶段计划和会话交接信息。它服务于项目维护，不代替面向用户的 README、使用指南或架构文档。

Argus Nexus 基于 [Ray-lea/Argus](https://github.com/Ray-lea/Argus) 的 `v0.8.0` 基线建立。基线前的提交历史、原作者署名、许可证和第三方声明保留；基线之后的项目提交由 `worlt <2516930419@qq.com>` 产生。

当前已完成仓库准备、原版构建基线和产品身份盘点，程序行为仍以 Argus 0.8.0 为准。下一步设计并存、数据与更新兼容策略，再分项实施运行时身份隔离。

## 文件入口

- [来源与维护者声明](SOURCE.md)：说明上游基线、提交历史、许可证和署名方式
- [开发流程](WORKFLOW.md)：从大白话需求到提交的固定步骤
- [阶段提示词](PROMPTS.md)：新会话或新阶段可直接复制使用的提示词
- [会话交接](HANDOFF.md)：每次中断后恢复工作的入口
- [当前状态](STATUS.md)：已完成、正在进行和下一步建议
- [准备阶段验证](VERIFICATION.md)：已经运行的检查、本地备份及未覆盖范围
- [原版构建基线](BASELINE.md)：原版构建、两轮隔离启动与现有安装保护证据
- [产品身份盘点](IDENTITY-INVENTORY.md)：身份字段、源码位置、处理分类及兼容设计输入
- [长期计划](../tasks/plan.md)：阶段、任务、依赖和风险
- [任务清单](../tasks/todo.md)：当前可执行任务

另有[决策记录](DECISIONS.md)、[需求卡片模板](REQUEST-TEMPLATE.md)及[公开发布检查](RELEASE-CHECKLIST.md)，用于保存取舍、组织新功能和准备公开仓库。
