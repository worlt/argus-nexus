# Argus Nexus 会话交接

## 2026-12-17 x64 测试安装包与免安装包

按用户要求生成可供本人试用的 x64 测试包，并推送构建入口。提交 `4eb2d57d` 允许 `workflow_dispatch` 手动生成未签名测试包，Nexus 正式发行开关仍关闭，`release.yml` 正式发布门禁未改。GitHub Actions `50049473889` 全绿，包含 x64 构建、临时运行器静默安装/卸载、SHA-256 清单和 Artifact 上传。制品名为 `Argus-x64-4eb2d57d43268baf732e16de1eba558420edd18c`，内含安装程序、免安装 EXE 和校验清单，保留至 2026-12-31 12:22 UTC。制品 SHA-256 为 `0484778e4e51577eba00313e24abe63b1e2b78eb1be05aa945df41a8a5b36c85`。这是未签名试用包，不是 Release；没有在开发机运行安装程序，也未做签名、正式 Release 或 ARM64 构建。下载入口为 Actions 运行 `50049473889` 的 Artifacts 区域。新会话无需重跑构建，可直接用 GitHub CLI 下载该 run 的 Artifact。

## 2026-12-17 官网恢复 Nexus 品牌与文档内容

按用户要求恢复官网中被 Task 1.22 清空的文档正文、搜索索引、Markdown 页面接口和完整 `llms-full.txt`。网站显示 `resources/logo.svg` 与 `resources/icons/icon.ico` 中的 Nexus 标志；文档入口清楚区分 Argus v0.8.0 原版存档与当前仓库的 Nexus 开发文档，并在正文及 Markdown 输出中说明来源和发行状态。精简根 README 后，系统要求摘要改从本地保存的上游完整 README 提取。修复预览构建隔离缓存时静态导出目录未随 `ARGUS_NEXT_DIR` 调整的问题。

Vercel 预览构建、文档/品牌/索引验证、TypeScript 检查、网站语言测试 9 项，以及浏览器检查均通过。浏览器在 1440、768、390 px 检查首页、文档导航、版本切换和搜索，每种宽度搜索到 48 条结果；截图在 `target/official-web/review/nexus-docs-20261217-final/`。构建产物里的 SVG 与 ICO 分别和 Nexus 源资源逐字节一致。用户已授权本轮提交并推送，未手动部署网站。浏览器额外输出目录 `website/target/` 已加入网站 gitignore。

## 2026-12-17 README 视觉整理

按用户给出的 GitHub 展示截图，恢复原版的居中品牌头部、简短标语和横向导航，并以适配明暗主题的上游应用截图作为首页主视觉。将原有基线功能预览前置，合并重复文档入口，将快捷键、上游多语言入口、官网徽章和签名细节收进折叠区，保留原版 README 与 logo 文件及签名锚点。项目说明仍明确标注预览来自 Argus 0.8.0，Nexus 尚无独立安装包。

README 定向 markdownlint、AutoCorrect、docs 引用检查，以及 README 功能演示、官网徽章和 fixture 定向测试通过（8 项）。全量 `node scripts/docs-lint.mjs` 发现 `nexus/HANDOFF.md`、`nexus/STATUS.md` 各有一处既存重复标题，与本次 README 修改无关；未整理全仓文档。未做浏览器截图实测、提交或推送。

## 2026-12-17 简体中文 README 精简与上游完整版归档

按用户要求，将仓库首页 README 从嵌入大段 Argus 原版介绍调整为简洁的 Nexus 项目说明，列出项目状态、入口、基线功能、系统要求、构建方式、常用快捷键、文档、贡献与许可。保留网站演示所需的 7 个功能卡片、各语言导航、官网徽章和 `code-signing-policy` 锚点及上游签名/责任人/隐私信息。

将用户本地 `Argus-0.8.0/README.md` 的完整原文副本加入 `README.argus-v0.8.0.md`，配套的 `readme/upstream-argus-v0.8.0/logo.svg` 与上游 v0.8.0 原始 blob 完全一致。完整 README 正文与本地原文件逐字比对一致，仅把 logo 图片路径指向配套原版 logo。八份完整上游译文也改为引用该原版 logo；简体中文 Nexus 首页继续使用 Nexus 标志。

`pnpm docs:lint` 检查 10 份 README 通过，1701 个 docs 引用通过；README 演示、徽章及数据 fixture 定向测试 8 项通过。本轮仅做本地提交，未推送。

## 2026-12-17 Logo 修改已推送

用户确认深黑版本并要求推送。Logo 修改提交 `495965c0`（点阵镜像）与 `3fc0d97b`（底色加深）已推送至 `origin/main`。推送前核实远端没有新增提交，推送后本地 `HEAD` 与 `origin/main` 均为 `3fc0d97b75b81436ac4d5462d025ffd2a8bfa574`，工作区干净。此次只推送代码，未手动触发网站部署，也未验证线上页面或 Windows 外壳缓存。

## 2026-12-17 Logo 深黑底色复调

用户反馈前版底色不够黑，已将 10 份 SVG 的底板改为深石墨黑渐层（`#25292e` 至 `#050608`），显著降低表面反光与冷色感，同时保留克制的灰色边缘层次。点阵、镜像方向、外形及小尺寸几何均不变。重新生成 32 px PNG 和 11 尺寸 ICO，网站派生图标/favicon 已同步。

新验证脚本基于现有 SVG 检查材质色值与形状坐标不变。10 份 SVG XML/几何核对、ICO 全尺寸和 PNG 帧核对、网站主图及各图标逐字节核对均通过。已复看新版对照预览。未运行完整应用、安装器或完整网站构建，未推送或部署。预览及脚本快照在 `archives.local/2026-12-17-logo-update/`。开发自动重建暂停状态已解除。

## 2026-12-17 Logo 点阵镜像与底板材质调整

用户要求将截图红框内的点阵左右镜像，并改善黑色底。首轮灰黑渐层变化过弱，收到反馈后改为带冷色表面反光的深石墨底板，配合方向性边缘明暗。已修改 `resources/logo.svg` 和 9 份 `resources/icons/logo-*.svg`，继续保留 SVG 矢量格式、顶部三个圆点、外框轮廓和各尺寸像素对齐。点阵按自身水平范围镜像，蓝色列位于左侧。不加发光、光晕或持续动画。

通过原有 `scripts/icons.mjs` 重建 `32x32.png` 与包含 11 个尺寸的 `icon.ico`。本轮检查了 10 份 SVG 的 XML、点阵镜像和顶部元素保留、统一材质定义、ICO 尺寸以及 PNG 与对应 ICO 帧一致性，并查看原版与新版及深浅背景多尺寸对照图。网站生成资源已同步并逐字节核对主图、6 份小尺寸 SVG 和 favicon。

本轮仅做本地资源修改与提交，未推送、未部署，未运行完整原生应用、安装器或完整网站构建。上线和实际 Windows 外壳缓存效果尚未验证。预览与本地验证工具归档于 `archives.local/2026-12-17-logo-update/`。开发自动重建暂停已解除。下一步请用户确认视觉效果，明确要求更新线上站点后再推送和部署。

## 2026-12-17 Vercel 无 Git 历史构建修复

## 2026-12-17 Nexus 网站身份与内容清理（已推送并部署）

本轮将 Nexus 网站的首页、联系入口、应用演示“关于”页、更新弹窗和隐私/安全说明调整为 Nexus 自身状态；移除原作者官网、邮箱、QQ群、Telegram、赞助者、上游发行入口和不适用的性能/AI 宣传。保留 Argus 上游来源说明、AGPL 许可证、第三方声明与 Nexus 未发布提示。

网站公开文档路径目前只展示上游来源/许可说明，不再展示未经 Nexus 审查的 Argus 稳定版或开发版正文。文档搜索索引为空，Markdown 与语言模型文档接口返回来源提示。原始文档仍在仓库，供来源核对。

Vercel 专用构建生成 318 个静态路由，TypeScript、9 项网站语言测试及 `check:vercel` 通过。新增发布产物扫描覆盖 HTML、JS、JSON、TXT 和 Markdown，未发现原域名、邮箱、QQ群号、Telegram 或上游 GitHub 仓库路径。G6 独立工作树未修改。

提交 `a72789438c1e996969eea48515e0b98df32a363c` 已推送至 `worlt/argus-nexus` 的 `main`。GitHub 的 Vercel 检查状态为 success（Deployment has completed）。本次只部署网站预览，没有创建 Nexus Release、签名应用或启用 Cloudflare。

## 2026-12-17 Vercel 无 Git 历史构建修复

网站预览的稳定版文档已从 Argus v0.8.0 提交 `ce337336127e43fd410759c22668ac285636fa7d` 导出为 `website/upstream/v0.8.0/` 快照，附来源说明和 AGPL-3.0-or-later 许可证。Vercel 预览生成稳定文档时读取快照，不再查询 `v0.8.0` 标签或该历史提交；软件语言列表读取随仓库提交的目录。完整 `corepack pnpm --dir website build:vercel` 与 `check:vercel` 已在浅克隆（`git rev-parse --is-shallow-repository` 为 true，且无标签）中通过，生成 254 个页面。主工作树相同构建和定向检查也通过，网站语言测试 9 项通过。浅克隆中存在 Next.js 提示工作区文件位于嵌套仓库之外，此提示不影响构建或检查。

代码和本交接记录尚待提交推送。Vercel 导入应选单项目并把 Root Directory 设为仓库根目录 `.`，使用根目录 `vercel.json`；不要导入多服务项目。G6 独立工作树保持原样。

## 2026-12-17 Vercel 构建修正

Vercel 日志显示实际构建来源为 `worlt/argus-nexus-website`。该仓库由 Vercel 单次导入生成，没有 Git 历史中的 `v0.8.0` 标签。完整仓库 `worlt/argus-nexus` 保留对应上游文档提交 `ce337336127e43fd410759c22668ac285636fa7d`，但没有公开该版本标签，以免与 Nexus 版本发布混淆。预览构建已改用固定提交号，并在移除全部 Git 标签的完整历史克隆中通过构建和定向测试。仍需将 Vercel 项目 Git 来源切换到 `worlt/argus-nexus`，根目录使用仓库根目录。

## 2026-12-17 Task 1.22 当前结论

Task 1.22 的 Nexus 更新信任根与发布身份适配已完成，Node 定向测试 42 项、Rust 信任根隔离 1 项及更新清单测试 2 项通过。提交 `c7c71e0d` 已推送至 `origin/main`。公开仓库 `worlt/argus-nexus` 为 PUBLIC，主分支应保持与远端同步。公开历史、当前文件和本次差异的常见私钥头、GitHub/AWS/Stripe/Google/Slack/Azure 凭据扫描未发现匹配。GitHub Secret Scanning 已启用、开放告警 0；non-provider pattern scanning 关闭，故扫描并非所有凭据格式的穷尽证明。

发布身份通过独立 `resources/nexus-update.json` 与 Nexus 产品身份绑定，更新验签不会回退到 Argus 上游公钥。发布工作流使用 Nexus 专属 Secret 名称、产物名和网站门禁。当前没有 Nexus 签名密钥或 Cloudflare Nexus 项目条件，`NEXUS_DISTRIBUTION_ENABLED=false`，无 Actions secrets，未签名、未推标签、未发 Release、未部署网站。不得复用 Argus 上游密钥、域名、SignPath 或 Cloudflare 项目。

G6 工作树 `target/worktrees/g6-nexus-20261212-bcc19ba4` 保持独立，含其原有未提交改动，严禁清理或覆盖。全量 `pnpm test` 的 4 个 Windows `uninstall-smoke` 子进程返回 101，未通过；与本次发布适配文件无关。Rust 定向验证已使用 `Use-ArgusBuildEnvironment.ps1` 加载项目工具链。提交后文档状态更新还需提交推送。

## 2026-12-17 Task 1.22 发布身份适配进展

当前工作树正完成 Task 1.22 的发布身份隔离。`resources/nexus-update.json` 已包含 Nexus 专属的产物前缀和更新说明命名空间。发布脚本与验收逻辑改为从 Nexus 身份读取 `Argus Nexus` 文件名，并从独立更新配置读取密钥；空 Nexus 公钥不会回退到 `resources/app.json`。运行时按活动身份分别读取 Argus 的 `argus` 或 Nexus 的 `nexus` 更新说明。

`.github/workflows/release.yml` 已改为 `NEXUS_SIGNING_PRIVATE_KEY`、`NEXUS_SIGNING_PRIVATE_KEY_PASSWORD`、`NEXUS_PQ_SIGNING_KEY` 和 Nexus 产物命名，签名环境仍只传给运行预构建签名器的步骤。发布门禁保持 `NEXUS_DISTRIBUTION_ENABLED=false`。GitHub 当前没有 Actions secrets，也没有 Nexus 代码签名密钥，因此没有推版本标签、签名产物或创建 Release。网站部署继续未启用，当前网站脚本仍含 Argus 域名和 Worker 配置，Cloudflare Nexus 项目条件未具备。

发布/更新相关 Node 定向测试 42 项通过。Rust 更新信任隔离、Nexus 更新说明键和带空格产物路径定向测试通过。完整 `pnpm test` 在 4 个 Windows 卸载器冒烟用例处未通过，子进程均返回 101，失败来自 `uninstall-smoke` 测试流程，与本次发布适配文件无关。GitHub 仓库仍为 PUBLIC，Secret Scanning 已启用且开放告警为 0，non-provider patterns 仍关闭。G6 工作树必须保留原样。

## 2026-12-17 Task 1.22 公开仓库进展

用户确认“开手机信”指现在公开 GitHub 仓库。提交 `9496f8ab` 已推送到 `origin/main`，仓库 `worlt/argus-nexus` 已设为 PUBLIC。公开前扫描全部 Git 历史补丁及当前跟踪文件中的常见私钥头、GitHub/AWS/Stripe/Google 凭据模式，未命中。公开后启用 GitHub Secret Scanning，当前告警数为 0。GitHub 的 non-provider pattern scanning 仍显示 disabled，因此本次审查不等于所有可能凭据格式的穷尽证明。

当前 `main` 与 `origin/main` 同步，工作区干净。Nexus 更新信任隔离改动为 `9496f8ab`；更新信任配置仍没有生产公钥并要求 ML-DSA 签名，故更新渠道保持失败关闭。G6 工作树 `target/worktrees/g6-nexus-20261212-bcc19ba4` 未修改。

公开仓库不代表发布渠道已就绪。`NEXUS_DISTRIBUTION_ENABLED=false`，Actions secrets 为空；网站的 `NEXUS_WEBSITE_ENABLED` 未开启，Cloudflare token/account 未配置。发布脚本、产物命名、签名 secret 映射和网站内容仍有上游 Argus 身份/域名引用，未完成 Nexus 专属发布适配。不要推版本标签、创建 Release、签名产物或部署网站，直到独立渠道实现并验证。代码签名与 Cloudflare 项目条件仍缺失。

## 2026-12-17 Task 1.22 续办记录

已新增 `resources/nexus-update.json`，为 Nexus 更新签名配置建立独立资源入口；`src-gpui/src/update_signature.rs` 的 Nexus 身份只读取该文件，并核对 schema 与 Nexus 产品标识。当前 minisign 公钥为空、ML-DSA 公钥列表为空且 `pqRequired=true`，因此所有 Nexus 更新验签均失败关闭，不会信任 `resources/app.json` 中的 Argus 上游密钥。没有生成或复用生产私钥。

定向验证：`cargo test -p argus nexus_identity_does_not_trust_upstream_update_keys` 通过（1 项）；Node 发布/更新验签测试 19 项通过；变更 Rust 文件由 `rustfmt --edition 2024` 格式化；资源 Biome 检查通过；`git diff --check` 通过。`cargo fmt --all --check` 因仓库多处既有无关差异失败，未全库改格式。

未完成发布身份适配。当前 `scripts/lib/update-acceptance.mjs`、发布工作流及发布说明仍硬编码 Argus 产物名，`.github/workflows/release.yml` 仍映射 Argus 命名的签名 secrets，网站工作流/内容仍绑定 Argus 域名和 Cloudflare Worker。Actions 变量 `NEXUS_DISTRIBUTION_ENABLED=false`，未设置可用 secrets。不得启用这些工作流或复用上游凭据。公开仓库前还需完成发布身份/产物适配，并进行完整历史与敏感内容审查。

本轮未公开仓库。工作区仅有上述代码与资源改动，G6 工作树保持原样。当前历史共 1,837 个提交；对 `v0.8.0..HEAD` 补丁中常见私钥头、GitHub token、AWS key 和 Stripe live key 模式的扫描未命中。该正则扫描不等于完整凭据审计，尚未完成整库历史扫描。

## 2026-12-17 Task 1.22 接续

用户已明确授权代理自主推进，包括公开仓库、签名、GitHub Release 和网站部署，不再要求每项发布动作单独确认。此授权已记录，后续只在真实技术/账户条件缺失或会误发上游时暂停相应步骤。

Task 1.21 按用户确认的范围结束：可由托管 Windows 运行器真实覆盖的场景已有报告，剩余拆分令牌交互桌面、不同版本降级、PawnIO 硬件等环境专属项目不作为继续阻塞下一任务的必要条件。保留原始 coverage `fullTaskAccepted=false` 和所有未覆盖项，不宣称完整矩阵通过。详细证据见 `nexus/ACCEPTANCE-1.21.md`。

Task 1.22 发布链尚未就绪。核对时 `origin` 是 `worlt/argus-nexus`，仓库为私有且没有 Nexus Release；`NEXUS_DISTRIBUTION_ENABLED=false`。没有 GitHub Actions secrets，且该仓库唯一可见变量为上述关闭开关。Nexus 更新器运行时无信任根，`resources/nexus-public-links.json` 所有链接为空；`resources/app.json` 和发布/网站工作流仍有 Argus 上游密钥、公示文案、发布者、官网及 Cloudflare 项目配置。不得开启当前发布工作流或将上游凭据用于 Nexus。优先完成独立签名信任根与发布产物适配、定向测试、公开历史泄漏审查；然后用已获授权的范围公开仓库并配置/验证可用的签名与部署渠道。AuthentiCode/SignPath 和 Cloudflare 还需可用的 Nexus 项目/账户条件，检查时未发现。

当前本地 `main` 与 `origin/main` 同步，最新提交 `5e154f87` 记录 Task 1.21 范围收尾及发布授权；工作区干净。独立 G6 工作树 `target/worktrees/g6-nexus-20261212-bcc19ba4` 保持原样，不覆盖其未提交实验改动。Actions 必须显式使用 `-R worlt/argus-nexus`，否则多远端环境会默认选中上游 Argus。最近 Nexus Task 1.21 补测为 `49987134175`，成功。

## 2026-12-17 Task 1.21 当前状态

最新补测运行是 GitHub Actions `49987134175`，源码提交 `edf8b8c77561bf3ba48db4a07f128c496be79ac1`，特权验收和 coverage 汇总均通过，复用已验证安装包 `49771818266`。服务更新失败恢复、系统 IFEO 恢复失败，以及新增的跨账户共享服务引用场景均有真实报告。多账户用例确认其他账户的有效授权导致卸载准备返回共享引用状态，授权记录与 RUNNING 服务保留；删除第二账户夹具后，最终引用解除，服务按后续卸载步骤清理。临时账户名长度问题已修正，失败运行 `49986724955` 仅为夹具错误，不算产品失败。报告制品为 `task-1-21-privileged-49987134175` 与 `task-1-21-coverage-49987134175`。

运行 `49987134175` 的 coverage 仍为 `fullTaskAccepted=false`。多账户覆盖仅限共享授权/卸载准备的这条路径，跨账户任务授权撤销、多副本撤销仍未完成。真实降级、卸载 UI 显式清理选择、安装失败恢复、交互式 UAC 拆分令牌桌面和 PawnIO 硬件仍未验收。Task 1.21 部分通过但整体未完成。未发布 Release、未签名、未部署网站。

新增系统级故障注入在临时 Windows 运行器上通过。脚本临时收紧 IFEO 注册表 ACL，使恢复命令实际遇到拒绝访问；报告确认 IFEO 原值保留、结构化失败报告生成，以及 `taskmgr-recovery.json`、`argus-taskmgr-recover.exe` 和 `argus-taskmgr-launcher.exe` 均保留。恢复 ACL 后再次调用产品恢复命令，清理成功。服务安装、运行、更新、授权修复、删除，任务管理器 UI 就绪握手，以及 IFEO 他方值冲突保护也通过。

本次运行的 `coverage.json` 仍为 `fullTaskAccepted=false`。真实不同版本降级、安装/维护失败恢复、多账户/多副本撤销、交互式 UAC 拆分令牌桌面、卸载 UI 显式清理选择和 PawnIO 双服务硬件仍未验收。先前数据清理命令的受限令牌集成证据见运行 `49971026814`，其账户仍属于 Administrators 组，不等同于标准账户交互桌面或卸载 UI 验收。此前验收脚本故障及失败运行均保留原记录，不计作产品通过。

此前未把系统级 IFEO 恢复失败纳入可执行的托管运行器测试，本轮增加故障注入后取得真实证据。除此之外没有启动重复矩阵。Task 1.21 部分通过但未完成。未发布 Release、未签名、未部署网站。除非出现新的可丢弃环境或可增加真实覆盖的新条件，不再为相同场景重复启动 Actions。

接续时先读本段、`nexus/STATUS.md` 首节、`nexus/ACCEPTANCE-1.21.md` 和 `tasks/todo.md`，再检查 `git status -sb` 与 `git log -3 --oneline`。

## 2026-12-16 当前接续点

用户不懂开发，希望代理直接合并处理、少打扰、少跑重复测试，并给一条完整接续提示词。当前 `main` 与 `origin/main` 同步，清理验收代码最新提交为 `4ef13fa7`。本次交接文档提交后再次核对最终 HEAD。

最新 Actions `49785176322` 改用计划任务运行临时普通账户脚本，但没有生成报告，任务结果为 `267011`。临时账户和配置文件删除通过。此前 `49781813394` 的普通账户 Known Folder 查询收到 `0x80070005`。这些运行都没有有效执行产品清理命令，失败事实保留，不能记为通过。最新制品名为 `task-1-21-privileged-49785176322`。

代码提交 `2145863a` 让数据清理打开上级目录时仅请求 traversal 权限，待清理目录仍需列目录权限。对应定向单测 1 项通过，但真实账户集成没有通过。普通凭据与任务计划两种启动尝试都未有效执行清理命令。管理员运行器账户已有数据被安全保留。不要在相同托管运行器反复换包装方式重跑，也不要把单测或夹具清理说成产品集成通过。继续验收需要可交互登录并能加载标准账户用户资料的可丢弃 Windows 会话。

工作流新增 `acceptance-scope=privileged`、`reuse-package-run` 两项省时输入，但 live-tests 输入实际名为 `include-live-tests`。错误输入 `run-live-tests` 曾触发 GitHub 422，没有产生运行。随后 `49769560683` 默认启动 live-tests，已取消该冗余作业。正确派发示例为 `gh workflow run task-1-21.yml -R worlt/argus-nexus --ref main -f include-live-tests=false -f acceptance-scope=privileged`。只有复用与当前源码完全对应且包构建成功的运行制品时，才使用 `reuse-package-run`。

不要继续 Direct3D 专项。不要发布 Release、签名或部署网站。剩余限制包括真实不同版本降级包、交互式 UAC 拆分令牌桌面、PawnIO 硬件、系统级失败注入、多账户/多副本，以及需交互登录的普通账户数据清理集成。Task 1.21 仍未完成，coverage 为 `fullTaskAccepted=false`。不要重复当前失败 Actions 路径。交接时应一次性给出仓库路径、最新提交、报告、已通过项和环境限制，并说明本轮额外尝试没有取得新增验收通过。

## 2026-12-16 Task 1.21 接续更新

用户希望把可合并的验收集中完成，减少重复 Actions 与中间打扰。最近完整运行 `49749310035` 已对当前代码完成 8 个作业，全部通过；不要为相同代码和相同场景重复启动来制造进度。汇总检查确认工作区干净，默认旧 Nexus 包运行 `49061972972` 的产品版本仍是 `0.8.0`，不能充当降级测试的旧版本。当前托管运行器缺少交互式 UAC 拆分令牌桌面和 PawnIO 硬件。剩余真实边界包括安装/维护失败后的系统级恢复、多账户/多副本引用、显式卸载清理 UI 与系统层 IFEO 恢复失败。若继续，先把托管临时 Windows 运行器能真实覆盖的新增场景合成一个验收改动和一次 Actions；不得把重复的既有结果当新证据。若没有能安全实现且能增加真实覆盖的场景，明确说明 Task 1.21 仍部分验收，并列出需要另一种环境的项目，不要求用户自行配置。

本轮已把真实 Nexus 数据清理命令的验收加入现有 `privileged` 作业，覆盖删除当前用户数据、保留自定义历史、移除目录联接且不改外部目标。对应 8 项清理单测通过，YAML 和 PowerShell 语法检查通过。新真实 Windows 集成场景正在等待本次提交后的 Actions 运行结果。它不声称已自动点击卸载 UI 复选框。

最新完整验收为 Actions `49749310035`，提交 `34baa9ebc6d28296a1ed62f53ad881aee74a03f2`，8 个作业全部通过。原 9 项目录冲突及新增目录联接目标都通过，联接目标返回拒绝码 `5`、内容未变且清理成功。IFEO 启用前遇到他方值时拒绝接管，启用后被他方改写时恢复操作保留后来值；随后 Nexus 自己的设置正常恢复。任务管理器 UI readiness handshake、服务安装/更新/授权修复/删除均通过。

前一轮 `49744191466` 的目录联接、启用前 IFEO 冲突和 UI 握手通过，但测试误把恢复命令非零退出当作必需条件，导致特权作业失败，后来值检查未执行。已保留该失败运行和报告，修正后完整重跑通过。coverage 仍为 `fullTaskAccepted=false`。未覆盖项包括合适的降级包、显式数据清理交互、安装失败恢复、多账户/多副本撤销、系统层 IFEO 恢复失败注入、UAC 拆分令牌桌面和 PawnIO 双服务硬件条件。未发布 Release、未签名、未部署网站，Direct3D 专项保持收口。

Argus 用户数据目录保护漏洞已修复。提交 `b05e9b8a` 已推送到 `origin/main`，修复后的 Actions `49735961532` 8 个作业全部成功。9 个冲突目标均返回拒绝码 `5`，内容未变、无 Nexus 卸载项、清理成功。任务管理器 UI 握手、IFEO 恢复和服务删除通过；live-tests 有 34 项通过，临时普通账户撤销测试通过。管理员运行器里的标准账户和拆分令牌组各跳过 1 项。失败运行 `49731159598` 保留为漏洞发现记录。coverage 仍是 `fullTaskAccepted=false`，降级包、显式数据清理、链接/失败恢复、多账户、多副本、IFEO 冲突和 PawnIO 双服务硬件条件仍未验收。未发布 Release、未签名、未部署网站，Direct3D 专项不再追查。

前一轮完整验收为 Actions `49735961532`，提交 `b05e9b8a`，8 个作业全部通过。9 项安装目录冲突均通过。详细结果见 `nexus/STATUS.md` 与 `nexus/ACCEPTANCE-1.21.md`。

live-tests 有 10 组、34 项通过。临时标准账户运行任务撤销测试也通过。管理员进程下的标准账户原组和拆分令牌测试仍各跳过 1 项，原因分别是当前进程为管理员和运行器不提供 UAC 拆分令牌桌面。coverage 报告仍为 `fullTaskAccepted=false`。尚缺已有 Argus 数据导入、有效降级包、显式清理界面、其他目录/链接冲突、失败恢复、多账户/多副本、他方 IFEO 冲突与恢复失败、双服务 PawnIO 硬件场景。

曾有一次验收脚本失误：`49720166726` 把 NSIS `/D` 参数错误地加了引号，导致首次安装和目录冲突两个场景失败。已在 `84de66c6` 修正参数并重跑通过，保留该次失败事实。没有发布 Release、签名或部署网站，Direct3D 专项不再追查。工作区最新状态应检查 `git status -sb` 和 `git log -3 --oneline`。下一步从尚未覆盖的矩阵挑选能在 Actions 临时运行器真实验证的项目，继续保持所有跳过和缺失证据为未验收。

## 2026-12-16 Task 1.21 前次接续记录

当时最新验收为 GitHub Actions 运行 `49713144262`，提交 `df20de5c`，全部 7 个作业通过。新增的首次安装场景确认安装程序和卸载项正常，安装没有改动服务、管理员任务、任务管理器 IFEO 或 Nexus 用户数据目录，且测试后卸载清理成功。构建、升级与普通卸载、双产品并存、特权服务、任务管理器 UI 就绪握手、IFEO 恢复和 live-tests 均通过。live-tests 10 组的 34 项通过；额外临时普通账户撤销测试也通过，账户创建、测试退出码 0 和账户删除均有报告记录。

普通账户测试在原有管理员 live-tests 组之外单独启动，所以原汇总仍诚实地将标准权限组列为跳过。拆分令牌测试也跳过，因为托管运行器没有可交互的 UAC 分拆令牌桌面。首次安装运行器没有预置 Argus 用户数据，未启动应用，因此没有验证已有 Argus 数据导入兼容性。coverage 报告仍将 `fullTaskAccepted` 记为 `false`。剩余缺项包括版本降级、显式清理界面、完整冲突与恢复矩阵、多账户/多副本、他方 IFEO 冲突和恢复失败，以及双服务 PawnIO 硬件条件。

普通账户测试工作流先后修正了 Cargo 实际测试程序路径和 Windows 账户名长度问题；前两次失败都有真实报告，没有记为通过。首次安装场景的工作流提交 `df20de5c` 已推送，运行 `49713144262` 的实测通过。完整证据以及尚有限制见 [状态记录](STATUS.md) 与 [验收矩阵](ACCEPTANCE-1.21.md)。本轮进度文档改动待提交推送。未发布 Release、未签名、未部署网站，Direct3D 专项保持收口。

## 2026-12-15 Task 1.21 当前接续

最新代码提交 `42e88da0` 已推送到 `origin/main`。GitHub Actions 运行 `49557642113` 全部作业通过。特权报告确认任务管理器 UI 已完成就绪握手、IFEO 已恢复、Nexus 服务已删除。旧运行 `49547923656` 虽显示工作流成功，实际 UI 在握手前退出，旧脚本只检查进程而误判；该结果不作为通过证据。

本次修复将 Nexus 身份显式传给任务管理器 UI，并把特权冒烟验收改成等待真实握手完成。电脑端 Release 构建、`argus-service` 二进制检查、任务管理器握手单测及 27 项 Node 定向测试通过。完整 `argus-service` 测试有 295 项通过、25 项忽略、1 项目录固定测试失败，单项复跑仍失败。全仓库格式检查也报告多处未改文件的既有格式差异。

Task 1.21 仍未全部验收。最新 live-tests 有 10 个组通过、34 项测试通过，标准账户和拆分令牌两组各跳过 1 项。降级包、显式数据清理、完整冲突/失败恢复、多账户与多副本撤销、他方 IFEO 冲突和双服务 PawnIO 等缺口仍保留。Release、签名和网站部署均未进行。详细结果及 Actions 制品编号见 [状态记录](STATUS.md) 和 [验收矩阵](ACCEPTANCE-1.21.md)。

2026-12-15 已完成 GitHub Actions 实际验收运行 `49526231564`。构建、同产品升级与普通卸载、两种 Argus/Nexus 并存顺序和可运行 live-tests 组通过。特权服务安装、更新和授权修复通过，但任务管理器替换在两次尝试中都因托管运行器的 `uiNotReady` 失败。当前是部分验收通过，Task 1.21 不得标记完成。报告制品已保留，Direct3D 专项继续保持收口。

2026-12-15 继续 Task 1.21，新增 [验收矩阵与执行边界](ACCEPTANCE-1.21.md)，修复 live-tests 把明确 `ignored` 的测试误判为通过的问题，相关 Node 测试 27 项通过。本机没有 argus-lab 配置或可丢弃 Windows 环境，GitHub Actions 已承担本轮可执行的真实验收。保留全部现有改动，不发布。Direct3D context 快照专项已收口，下文诊断记录仅供查阅，不作为继续追逐的待办。

2026-12-15 已完成 Task 1.21 的电脑端只读准备。机器冒烟公共入口现在按活动 Nexus 身份派生正式标识、卸载项、服务名和受保护目录，20 项定向 Node 测试及 3 个脚本语法检查通过。NSIS 和可丢弃 VM 均不可用，本轮没有运行安装器、特权服务、任务计划、IFEO 或驱动测试。Task 1.21 仍未完成。

最新进展见 [状态记录](STATUS.md) 首节。2026-12-15 已在隔离测试窗口完成硬件/软件渲染切换验证，6 组恢复请求、应答和恢复后首次成功提交通过 PID、HWND、buildId、requestId 闭合关联；renderer drop begin/end 也有同一进程与构建的直接事件。完整记录和未解决边界见 `nexus/STATUS.md` 首节，原始步骤结果位于 `target/native-validation/steps-hardware-acceleration/`。后续合成路径改动继续使用 `--check-gpu-growth`，窗口诊断使用按关闭/唤醒划分的生命周期判断。原始合成证据位于 `archives.local/2026-12-14/p3-composed/`。

2026-12-15 已补全只读 Direct3D context 快照的资源候选、绑定状态对象与 DirectComposition 外层对象分类，涵盖图表滤镜 buffer、DSV 底层纹理及 D3D11.1 VS/PS constant-buffer 范围 getter。静态检查结果和运行时证据边界见 `nexus/STATUS.md` 首节。继续禁止 ClearState、Flush 和解绑 API，不操作设备。

滤镜 owner 与 DSV/`om-dsv` 的运行时 COM identity 命中是专项诊断证据，不阻塞 Argus 正常使用或后续开发。当前电脑未提供可复用的 `supported=true` 图表准入样本，不再要求开启 HAGS、修改注册表、更新驱动或寻找第二台电脑；后续代理不得把这项缺口当作产品可用性阻塞。已有 context identity `0x1c14ca68040`、DSV 底层纹理候选 `0x1c17164bc00` 和只读安全边界仍按事实保留。

共享 immediate context 的安全单窗口解绑边界仍未证明。2026-12-15 的 4 轮只读复测中，辅助 renderer 销毁时读到另一个存活 HWND 的 `global-params-buffer` 与 `batch-buffer-0` 绑定，描述大小分别为 64 字节和 65536 字节。不要对单窗口 drop 使用全局 `ClearState`，也不要加入未经证明的解绑逻辑。原始输出见 `target/native-validation/context-handoff-main-live-2026-12-15.log`。

本轮通过测试步骤开关应用内硬件加速来触发安全的运行中设备切换，没有模拟设备移除或更改系统显卡设置。6 组恢复事件身份一致，详情、首次呈现时间和辅助窗口绑定对象归属见 `nexus/STATUS.md` 首节。不得操作真机。

已完成同一 release SHA 的组件归属补测：仅桌面监控与仅托盘组各 4 轮，10 秒 `windowGone` 后扩展采样的私有提交中位数约 86.68/34.05 MiB，默认堆 36.96/24.26 MiB，GPU 本地 17.39/0 MiB；开启历史的同组件差仅约 0.3–0.4 MiB。随后完成源码所有权追踪：桌面监控窗口拥有自己的渲染器、GPUI `Window` 图集引用及窗口图形资源，平台持有共享 `DirectXDevices` 并向各窗口渲染器克隆设备接口。此前源码审计尚未确认 renderer drop 时的对象归属。2026-12-15 的隔离运行快照已证实有另一个存活窗口的 constant buffer 仍绑定在共享 context 上，但具体 GPU 分配量和完整安全的定向解绑范围仍未知。不要清空共享 context 或加入未经证明的解绑逻辑。详细结论见 `nexus/STATUS.md`。

## 接续顺序

1. 在 `C:/D/A_code/Argus Nexus/Argus Nexus` 先读 `AGENTS.md`、本文件、[状态记录](STATUS.md) 和[唯一任务清单](../tasks/todo.md)。
2. 核对 `git status -sb`、`git diff --cached`、`git diff` 和 `git log -8 --oneline`。同一工作区可能有其他流程写入并提交，按实际状态保留成果。用 `node scripts/dev-hold.mjs` 检查开发重建暂停状态。
3. 读[第三阶段拆分记录](ULTRA-LIGHTWEIGHT-PHASE-3.md)和[测量方法](../docs/development/performance.md#托盘与内存)。测试只通过隔离实例与窗口探针，不激活窗口，不改动用户设置。

## 当前状态

- `afddae40`、`772b5940` 完成主窗口生命周期与后台保活，`afe1de3b`、`8f5bdd10` 记录控制和架构。`6fa3044c` 记住常规客户区尺寸，`2f620b40` 支持分组件验收。`e7bb6ca0` 已补齐产品全名。
- 尺寸对照两组布局应答均缩短，私有提交没有明显下降。已核对 100 轮交互、7 种实时配置和 12 轮全组件重建，另跑了 48 轮全组件。`9bf3eed4` 增加分时采样后，另做交替对照和 20 轮全组件复测，隐藏约 7.4 秒时私有提交中位数 91.67 MiB。开发构建和样本编号见状态记录。
- `b96b5103` 缩小亚像素字形首张页，全组件新旧各 12 轮交替对照，隐藏约 7.4 秒私有提交中位数 91.57 → 87.89 MiB，GPU 本地用量 21.39 → 17.89 MiB。17 张截图逐像素一致。`e2f5ae84` 为图集、交换链、绘制缓冲区关联 HWND。用 `node scripts/tray-rebuild.mjs 3 --components --memory` 复测，另开 `ARGUS_GPUI_DIAGNOSTICS=1` 定位资源，比较速度时关闭。
- 两轮连续隐藏均超过 5 分钟，各 308 个连续样本。第二轮作业私有提交 81.54–82.09 MiB，私有工作集 8.23 → 10.47 MiB，恢复应答 287.20 ms。首轮与编译重叠，恢复应答 1420.58 ms。详见状态记录和内层 `archives.local/2026-12-13/p3-pages/`。长测作业合计与重建主进程读数分开统计。
- `ce5eee21`、`ff456d98` 已完成首帧合并。启动与 3 轮重建的调整次数 11 → 5，布局应答中位数 172.5 → 172 ms。另测重建峰值 109.10 → 111.70 MiB，未见下降。旧版 738 秒长测、编译负载与回归数据见[状态记录](STATUS.md)和内层 `archives.local/2026-12-13/p3-chain/`。
- `0ddefe9e` 是上轮最终 3 秒释放版；`554ad417` 是本轮设备驻留诊断中间版；`fe7908b1` 是本轮监控刷新优化最终开发构建。不要混用 `f0c6505e`（释放前旧版）和 `bfec7b11`（早期 500ms 实验版）。本轮数据和逐构建 SHA-256/结果见[状态记录](STATUS.md)及 `archives.local/2026-12-13/p3-recovery/`。
- `0ddefe9e` 连续 12 轮冷恢复通过，显示/布局应答中位数 155.5/219.5 ms，7.4 秒私有提交 54.04 MiB、GPU 本地为 0；另有 180 秒隐藏连续 179 个样本。无桌面监控 120 秒后旧版与上轮最终版工作集为 56.19/67.89 MiB，仍差 11.70 MiB。设备创建前后工作集增量约 17.23–17.37 MiB（诊断构建）和 22.38–22.41 MiB（最终开发构建），不得全部归因于驱动。
- 独立设备测得适配器枚举约 0.6 ms、`D3D11CreateDevice` 约 44–48 ms，缓存收益不足，保留原适配器选择及回退。全组件同目录对照隐藏私有提交 88.90 → 89.46 MiB、句柄均 1683、布局 169 → 170.5 ms；本轮减少临时分配，尚未测得常驻内存下降。
- `fe7908b1` 冷恢复追踪补测（8 轮，诊断开启）快速/冷恢复应答中位数 165.5/212.5 ms；冷轮设备创建约 46–53 ms，与窗口开启阶段重叠，视图构造约 8.5–9.5 ms。结果只用于定位，见 `nexus/STATUS.md` 与 `archives.local/2026-12-13/p3-recovery-trace/`。不可把设备创建时间直接从布局应答中扣除。

- 已在交换链 `Present1 == S_OK` 与 DirectComposition `Commit` 成功路径接入按 HWND 记录的首次成功呈现计时，并完成桌面监控开/关交替及反向顺序隔离对照。结果、证据限制与输出目录见 `nexus/STATUS.md` 顶部。未发现可复现的优化收益，保持共享设备保护、适配器选择、故障回退和刷新行为不变；下一轮从用户指定的极轻量后台目标继续。

## 项目基线与工作边界

- 内层仓库保留 Ray-lea/Argus `v0.8.0` 的 1,657 条上游提交及原作者信息，许可为 AGPL-3.0-or-later。对照 [UPSTREAM.json](UPSTREAM.json) 和 [BASELINE.md](BASELINE.md)。本地新提交使用 `worlt <2516930419@qq.com>`。保持 upstream 推送保护，不推送、不发布、不改真实系统设置。
- 活动身份已切换为 `nexus`，更新渠道保持 `Unconfigured`。[Task 1.20](ACCEPTANCE-1.20.md) 已完成普通权限验收。Task 1.21 需要可丢弃 Windows 环境，Task 1.22 等独立发布授权。旧 G6 实验结果见[验证记录](G6-VALIDATION-RESULTS.md)，不沿用当时的临时身份或历史接续提示。
- 按需查阅[阶段计划](../tasks/plan.md)、[兼容策略](COMPATIBILITY.md)、[更新门禁](UPDATE-GATE.md)、[协作流程](WORKFLOW.md)和[提示词](PROMPTS.md)。工具缺失时按本机环境说明加载已有 Rust/MSVC 工具链。
