# 准备阶段验证记录

记录日期：2026-12-10。本记录只覆盖仓库、来源声明和开发准备，不代表程序已经构建、运行或完成 Nexus 身份隔离。

## 来源与历史

| 项目 | 实际结果 |
| --- | --- |
| 上游基线 | `v0.8.0`，提交 `ce337336127e43fd410759c22668ac285636fa7d` |
| 上游源码树 | `12c64182efe0c37a71287759679a003802329425`，与原始快照内容一致 |
| 历史范围 | 保留基线可达的 1,657 条提交，仓库不是浅克隆 |
| Git 对象完整性 | `git fsck --full --no-dangling` 通过，所需对象已完整下载 |
| 原始声明 | `LICENSE` 和 `THIRD-PARTY-NOTICES.txt` 的 SHA-256 与 `UPSTREAM.json` 一致 |
| 新提交身份 | 项目级 `worlt <2516930419@qq.com>`，上游作者保持原样 |
| 远端 | 保留 `upstream` 来源地址并保护推送地址，尚无 `origin` |

## 文件与脚本检查

- 修改及新增 Markdown 的结构、格式和相对链接检查通过；仓库文档引用扫描通过。
- 现有 `docs-lint.test.mjs` 与 `release-workflow.test.mjs` 合计 19 项测试通过。
- JSON、TOML 和工作流 YAML 能正确解析；根版本仍为 `0.8.0`。
- 工作流原有触发方式保留，分发、网站、签名与定时工作流均需要 Nexus 变量显式启用。
- 应用代码、锁文件、运行时清单、安装器、语言资源和第三方声明与基线相同。
- `git diff --check` 通过，暂存内容逐组核对。

相关检查入口：

```powershell
corepack pnpm docs:lint <本次修改的 Markdown 文件>
corepack pnpm exec node --test scripts/tests/docs-lint.test.mjs scripts/tests/release-workflow.test.mjs
git diff --check
git fsck --full --no-dangling
```

已通过 `corepack pnpm` 使用项目指定的 Node 26.13.1 和 pnpm 12.26.0，依赖按冻结锁文件安装，未修改锁文件或全局工具链。本阶段使用的临时核对脚本不会作为以后功能开发的固定限制。

## 本地保存与恢复

准备工作按归属、工作流开关、文档检查和协作资料分别保存为本地提交。提交后生成完整 Git bundle；其路径、最终提交、校验值和验证结果记录在外层 `archives.local/README.txt`。

Git bundle 保存历史和引用，不包含依赖目录、构建产物、仓库本地配置或外层工作区文件。恢复时先克隆到新的空目录，再按交接记录恢复项目级提交身份及来源远端的推送保护。外层入口文件另行备份。

## 未覆盖范围

准备阶段未运行 Rust 构建、完整项目测试、实际 GUI 核对、安装或特权功能测试，未创建远端仓库、推送、打新标签、签名、部署或发布程序。后续 Task 1.0 已完成原版发行构建和两轮隔离 GUI 验证，实际结果见 [BASELINE.md](BASELINE.md)；该记录不扩大本页的准备阶段验证范围。
