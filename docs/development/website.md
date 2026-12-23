# 官网与发布

本页说明 Argus Nexus 官网的内容来源、静态构建、本地预览与检查。站点源码位于 [`website/`](../../website/)，使用 Next.js 静态导出与 Fumadocs 文档组件。官网展示 Nexus 自有 GitHub 仓库和发布文件，不能沿用上游 Argus 的域名、联系入口、发布清单或 Cloudflare 项目。

## 页面与内容来源

| 内容 | 来源 |
| --- | --- |
| 多语言首页、下载、更新日志与政策页 | `website/src/` 与 `website/src/locales/` |
| 稳定版文档 `/docs/` | 当前稳定版标签中的 `docs/` |
| 开发版文档 `/docs/dev/` | 本地工作区；CI 构建时由 `ARGUS_DOCS_DEV_REF` 固定到指定提交 |
| 发行版本、下载地址、文件大小与 SHA-256 | `worlt/argus-nexus` 的 GitHub Releases 与 `SHA256SUMS.txt` |
| 首页交互耗时与测量条件 | `website/src/data/`；显示结果前需确认测试对象与日期确实适用于 Nexus |

构建时读取 GitHub Releases 的稳定版更新清单，并将 Nexus 安装包直接链接到对应版本的 Release。网络不可用时会使用 `website/src/data/release-fallback.json`，构建日志会明确提示回退。发布或更新该快照前，须从公开 Release 核实版本、资产名称、大小和 SHA-256。

首页演示使用虚构进程与读数，不能将演示数据描述为实时采集。性能对照须同时展示采样日期、应用版本、测试设备与计时条件；上游 Argus 的历史数据不能直接用来证明当前 Nexus 的性能。

## 产品名称

当前产品的介绍、操作说明和演示窗口使用 Argus Nexus。上游项目、历史版本与旧数据来源保留 Argus，例如 Argus v0.8.0、Argus 0.3.4 和 Argus 数据导入。

命令、文件名、路径、配置键与协议名称须与实现保持一致。`argus-core`、`ARGUS_*`、`ArgusPrivileged`、`Argus Privileged` 等技术标识保留原样。修改演示文案时，同步 `replica/i18n/en.ts`、`replica/i18n/catalog-map.json` 与七份 `src/locales/` 译文。

## 本地开发与构建

Windows 可运行仓库根目录的 `start-website.bat`，默认开发地址为 `http://localhost:4321`。编辑页面、组件、样式或 `docs/` 下的 Markdown 后，检查对应页面和视口。开发服务器将工作区文档映射到 `/docs/dev/`，稳定版路由读取稳定标签。

在仓库根目录运行：

```powershell
pnpm install --frozen-lockfile
pnpm site:build
pnpm site:check
```

也可在网站包目录直接运行：

```powershell
pnpm --dir website build
pnpm --dir website check
pnpm --dir website check:vercel
```

构建产物位于 `target/official-web/dist/`。`check` 与 `check:vercel` 均检查类型、网站语言和下载测试，以及同一份静态构建产物；`check:vercel` 不是线上部署验证。

运行 `pnpm --dir website check:browser http://127.0.0.1:4321` 可在独立无头浏览器中检查首页交互、主题与语言记忆、文档导航和搜索，并在 `target/official-web/review/` 保存截图。需要时可用 `CHROME_PATH` 指定独立安装的 Chrome 或 Edge。修改共享布局、导航、主题或响应式行为后，复核本轮截图再记录结论。

## 下载校验

网站校验从 Nexus GitHub Release 元数据读取安装版与免安装版的地址、文件大小和 SHA-256，并检查稳定版、测试版清单中的签名字段。下载地址必须属于 `worlt/argus-nexus` 对应版本的 Release。静态检查覆盖生成的 HTML、内部链接与锚点；公网下载字节校验由 `website/scripts/verify-downloads.mjs` 实施，需要网络可用。

不要为通过静态检查而生成空的下载重定向规则、伪造镜像资产或修改发布校验的预期值。若发布资产或清单结构改变，应先核对 GitHub Release 与应用更新器实际接受的格式，再增加相应夹具和测试。

## 发布边界

生产部署只按用户已配置并核实的 Nexus 托管资源进行。仓库中的 `.github/workflows/website.yml` 仍包含 Cloudflare 多服务部署步骤，配置目录为 `website/cloudflare/`，其中有上游 Argus 的域名和服务标识。该路径不能直接作为 Nexus 的生产部署配置；在独立域名、Cloudflare 项目、令牌权限和各服务名称核验完成前，不得启用或执行该部署流程。

GitHub Actions 的网站作业受仓库变量 `NEXUS_WEBSITE_ENABLED` 控制，并且需要对应凭据。构建与静态检查可在本地完成，不代表线上部署成功。推送、发布或部署遵守项目根目录与 `.github/AGENTS.md` 的规则，必须等用户明确要求。

## 搜索与机器可读内容

构建会生成 `sitemap.xml`、按文档版本分开的搜索索引、`llms.txt`、`llms-full.txt` 和文档 Markdown 副本。文档副本应与页面正文一致，页面标题、链接、规范地址和发布日期须指向 Nexus 内容。新增交互区块时检查其 Markdown 输出，避免把模拟界面状态误写成真实产品能力。

## 邮件与分发清单

Nexus 官网当前不显示上游 Argus 的联系邮箱或软件源安装清单。公开反馈入口使用 Nexus GitHub Issues 与 Discussions，安全问题使用仓库的 GitHub Security Advisories。新增邮件、软件源或镜像发布前，先核验 Nexus 专属服务和托管配置。
