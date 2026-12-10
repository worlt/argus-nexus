# Argus Nexus 项目管理

这里记录 Argus Nexus 的来源、开发约定、阶段计划和会话交接信息。它服务于项目维护，不代替面向用户的 README、使用指南或架构文档。

Argus Nexus 基于 [Ray-lea/Argus](https://github.com/Ray-lea/Argus) 的 `v0.8.0` 基线建立。基线前的提交历史、原作者署名、许可证和第三方声明保留；基线之后的项目提交由 `worlt <2516930419@qq.com>` 产生。

当前阶段只完成仓库准备，程序行为仍以 Argus 0.8.0 为准。产品改名、运行时标识、安装包、更新通道和功能设计按后续阶段逐项处理。

## 文件入口

- [来源与维护者声明](SOURCE.md)：说明上游基线、提交历史、许可证和署名方式
- [开发流程](WORKFLOW.md)：从大白话需求到提交的固定步骤
- [阶段提示词](PROMPTS.md)：新会话或新阶段可直接复制使用的提示词
- [会话交接](HANDOFF.md)：每次中断后恢复工作的入口
- [当前状态](STATUS.md)：已完成、正在进行和下一步建议
- [准备阶段验证](VERIFICATION.md)：已经运行的检查、本地备份及未覆盖范围
- [长期计划](../tasks/plan.md)：阶段、任务、依赖和风险
- [任务清单](../tasks/todo.md)：当前可执行任务

另有[决策记录](DECISIONS.md)、[需求卡片模板](REQUEST-TEMPLATE.md)及[公开发布检查](RELEASE-CHECKLIST.md)，用于保存取舍、组织新功能和准备公开仓库。
