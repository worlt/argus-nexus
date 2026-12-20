# 把 Nexus 网站导入 Vercel

仓库已包含网站预览构建配置。导入后，Vercel 会在 `main` 有新提交时自动构建和更新网站。首次部署会生成 `*.vercel.app` 地址。此配置只发布静态网站，不会创建 Nexus 安装包，也不会运行 Cloudflare 发布流程。

1. 登录 Vercel，选择 **Add New → Project**。
2. 在 GitHub 仓库列表中找到并导入 `worlt/argus-nexus`。
3. 保持仓库中的默认设置，点击 **Deploy**。

无需填写环境变量。Vercel 使用与官网相同的 Nexus 发布元数据和静态校验。下载页链接到 Nexus GitHub Releases 中的安装版和免安装版，更新日志只展示 Nexus 自身的发行信息；GitHub 元数据暂不可用时，构建使用仓库内的 Nexus 回退数据。部分应用演示和历史文档源自 Argus 上游，仓库保留了相应来源及许可信息。

如果 Vercel 要求手动填写，项目根目录请选择仓库根目录，构建命令为 `corepack pnpm --dir website build:vercel`，输出目录为 `target/official-web/dist/site`。不要配置 Argus 上游域名、签名密钥或 Cloudflare 项目。
