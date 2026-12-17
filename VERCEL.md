# 把 Nexus 网站导入 Vercel

仓库已包含网站预览构建配置。导入后，Vercel 会在 `main` 有新提交时自动构建和更新网站。首次部署会生成 `*.vercel.app` 地址。此配置只发布静态网站，不会创建 Nexus 安装包，也不会运行 Cloudflare 发布流程。

1. 登录 Vercel，选择 **Add New → Project**。
2. 在 GitHub 仓库列表中找到并导入 `worlt/argus-nexus`。
3. 保持仓库中的默认设置，点击 **Deploy**。

无需填写环境变量。预览保留完整网站与应用界面演示，下载页会说明 Nexus 尚无可下载发行版。此预览期间，更新日志页显示 Nexus 发布状态，避免将 Argus 上游的历史发行记录展示成 Nexus 版本。部分应用演示和历史文档源自 Argus 上游，仓库保留了相应来源及许可信息。

如果 Vercel 要求手动填写，项目根目录请选择仓库根目录，构建命令为 `corepack pnpm --dir website build:vercel`，输出目录为 `target/official-web/dist/site`。不要配置 Argus 上游域名、签名密钥或 Cloudflare 项目。
