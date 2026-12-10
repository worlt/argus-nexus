# Argus Nexus 会话交接

新会话先读本文件，再读 `STATUS.md`、`../tasks/plan.md` 和 `../tasks/todo.md`。然后执行 `git status --short --branch`、`git log --oneline -8` 和 `git remote -v`，确认实际工作区没有与记录冲突。

## 固定事实

- 开发目录：`Argus Nexus/` 内层仓库
- 上游：`https://github.com/Ray-lea/Argus.git`
- 上游标签：`v0.8.0`
- 基线提交：`ce337336127e43fd410759c22668ac285636fa7d`
- 基线提交数量：1,657
- 后续提交人：`worlt <2516930419@qq.com>`
- 许可证：`AGPL-3.0-or-later`
- 当前原则：不重写上游历史，不擅自推送，不擅自发布，不连接真实设备

## 恢复顺序

1. 读根目录 `AGENTS.md` 及本次改动所在目录的 `AGENTS.md`。
2. 读本文件、`STATUS.md`、`tasks/plan.md` 和 `tasks/todo.md`。
3. 查看 Git 状态和最近提交，保留已有未提交改动。
4. 读取用户最新消息，把它作为当前任务的最新方向。
5. 先完成已经授权且不依赖用户选择的工作，再提出必要问题。
6. 完成后更新状态、任务清单和接续提示词。

## 当前开发身份

本地 Git 已设置为 `worlt` 和 `2516930419@qq.com`。上游远端只用于读取；推送地址已设置为无效保护地址，防止误推送。真正的 Nexus GitHub 远端必须在用户明确确定仓库地址后再配置。

## 本次交接结果

- 阶段 0 完成：来源历史、维护者与版权声明、README、工作流开关、开发流程和全部阶段提示词已保存为本地提交。
- 验证范围见 [VERIFICATION.md](VERIFICATION.md)，不得把文档和脚本检查描述成程序构建成功。
- Git bundle 和外层入口备份在外层 `archives.local/`，恢复说明与最终提交见该目录的 `README.txt`。bundle 不保存仓库本地配置。
- 下一步为 `tasks/todo.md` 的 Task 1.0：先发现已有工具，核对项目要求并记录原版构建与隔离启动结果。不要重新复制或初始化仓库。
- Task 1.1 盘点运行时身份；Task 1.2 设计并存、数据及更新策略，完成前不批量替换 Argus 字符串。
- 当前仍未构建、安装或发布 Nexus 程序，未创建 `origin`。

## 新会话接续

```text
继续 Argus Nexus。请在内层开发仓库先读 AGENTS.md、nexus/HANDOFF.md、nexus/STATUS.md、tasks/plan.md 和 tasks/todo.md，核对实际 Git 状态。阶段 0 已完成，请从 Task 1.0 核实构建环境和原版隔离基线开始，保留上游历史和既有改动。用户不懂开发，技术细节由代理处理。每次完成都说明实际结果、验证、建议下一步，并更新交接资料和新会话提示词。
```
