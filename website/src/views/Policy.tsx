import { copyFor, localize } from "@/lib/site-i18n";
import { SiteFrame } from "@/components/site/SiteFrame";
import { pageMetadata } from "@/lib/page";
import { localized, nexusPreview, repo, site, text, type Language, type Policy as PolicyName } from "@/lib/site";

const summary = (lang: Language, policy: PolicyName) => {
  const en = lang !== "zh";
  return {
    privacy: nexusPreview
      ? localize(lang, en ? "Privacy information for the Argus Nexus website preview." : "Argus Nexus 网站预览的隐私说明。")
      : localize(lang, en
      ? "How Argus stores data and connects to update services."
      : "Argus 的本地数据存储、更新请求与网络连接。"),
    signing: nexusPreview
      ? localize(lang, en ? "Current signing status for Nexus releases." : "Nexus 发行版的当前签名状态。")
      : localize(lang, en ? "The project's public code signing policy." : "Argus 项目的公开代码签名策略。"),
    security: nexusPreview
      ? localize(lang, en ? "How to report a security issue in Argus Nexus." : "如何报告 Argus Nexus 安全问题。")
      : localize(lang, en
      ? "Report a vulnerability privately to the Argus maintainers."
      : "向 Argus 维护者私下报告安全漏洞。"),
  }[policy];
};

export const policyMetadata = (lang: Language, policy: PolicyName) =>
  pageMetadata({
    lang,
    path: "/" + policy + "/",
    title: text[lang][policy] + (nexusPreview ? " · Argus Nexus" : " · Argus"),
    description: summary(lang, policy),
  });

export function Policy({ lang, policy }: { lang: Language; policy: PolicyName }) {
  const en = lang !== "zh",
    title = text[lang][policy];
  return (
    <SiteFrame lang={lang} path={"/" + policy + "/"} title={title}>
      <div className="site-wrap">
        <header className="page-head">
          <h1 data-rise="">{title}</h1>
          <p data-rise="2">{summary(lang, policy)}</p>
        </header>
        <article className="panel" data-rise="3">
          {nexusPreview && policy === "privacy" ? (
            <div className="site-prose">
              <h2>{localize(lang, en ? "This website" : "本网站")}</h2>
              <p>{localize(lang, en
                ? "This preview is a static website. It does not include project-operated analytics, advertising, newsletter sign-up or a contact form. The site uses browser storage only for display preferences such as language and theme."
                : "本预览为静态网站，不含项目自行运营的访问分析、广告、邮件订阅或联系表单。网站仅使用浏览器本地存储记住语言和主题等显示偏好。")}</p>
              <p>{localize(lang, en
                ? "The hosting provider may process request information, including network and browser data, to deliver and protect the website. See the hosting provider's privacy policy."
                : "网站托管服务商可能为提供和保护网站处理请求信息，包括网络与浏览器数据。具体规则请查看托管服务商的隐私政策。")}</p>
              <p><a href="https://vercel.com/legal/privacy-policy" rel="noreferrer">Vercel Privacy Policy</a></p>
              <h2>{localize(lang, en ? "External services" : "外部服务")}</h2>
              <p>{localize(lang, en
                ? "Links to GitHub leave this website. GitHub processes information under its own privacy statement. The site does not embed GitHub pages or send form data to GitHub automatically."
                : "打开 GitHub 链接会离开本网站。GitHub 按其隐私声明处理访问信息；本网站不会嵌入 GitHub 页面，也不会自动向 GitHub 发送表单数据。")}</p>
              <p><a href="https://docs.github.com/en/site-policy/privacy-policies/github-privacy-statement" rel="noreferrer">GitHub Privacy Statement</a></p>
              <h2>{localize(lang, en ? "Application demo" : "应用界面演示")}</h2>
              <p>{localize(lang, en
                ? "The interactive application demo runs in your browser and uses sample data. File-drop examples inspect file names only and do not upload files. This is a website demo, not a released Nexus application."
                : "交互式应用演示在浏览器中运行并使用示例数据。拖放演示仅读取文件名，不会上传文件。该演示属于网站内容，不是已发布的 Nexus 应用。")}</p>
              <p>{localize(lang, en ? "Questions about this page can be raised in the project repository." : "对此说明有疑问，可在项目仓库提交问题。")} <a href={repo + "/issues"}>GitHub Issues</a></p>
            </div>
          ) : nexusPreview && policy === "signing" ? (
            <div className="site-prose">
              <p>{localize(lang, en
                ? "No Nexus installer or signed application release has been published. Do not treat Argus upstream downloads or signatures as Nexus releases."
                : "Nexus 尚未发布安装包或经过签名的应用发行版。Argus 上游的下载文件和签名不代表 Nexus 发行版。")}</p>
              <p>{localize(lang, en
                ? "A Nexus release will be published only after its signing identity and verification information are available."
                : "待 Nexus 专属签名身份和验证信息准备完成后，才会发布 Nexus 发行版。")}</p>
              <p><a href={repo + "/blob/main/resources/nexus-update.json"}>{localize(lang, en ? "Nexus update trust configuration" : "Nexus 更新信任配置")}</a></p>
            </div>
          ) : nexusPreview && policy === "security" ? (
            <div className="site-prose">
              <p>{localize(lang, en
                ? "Include the affected component, reproduction steps and potential impact. Do not include secrets or personal data in a public issue."
                : "请说明受影响的组件、复现步骤和可能影响。请勿在公开问题中附上密钥或个人数据。")}</p>
              <p>{localize(lang, en
                ? "Use GitHub's private vulnerability reporting option when it is available for this repository. Otherwise, contact the repository maintainers before sharing sensitive details publicly."
                : "若此仓库提供 GitHub 私密漏洞报告入口，请优先使用。若入口不可用，请先联系仓库维护者，再决定如何提交敏感细节。")}</p>
              <ul>
                <li><a href={repo + "/security/advisories/new"}>{localize(lang, en ? "Check private vulnerability reporting" : "查看私密漏洞报告入口")}</a></li>
                <li><a href={repo + "/issues"}>GitHub Issues</a></li>
              </ul>
            </div>
          ) : policy === "security" ? (
            <div className="site-prose">
              <p>
                {localize(lang, en
                  ? "Send the affected Argus and Windows versions, reproduction steps and expected impact to the maintainers."
                  : "请提供受影响的 Argus 与 Windows 版本、复现步骤和可能的影响。")}
              </p>
              <ul>
                <li>
                  <a href={repo + "/security/advisories/new"}>
                    {localize(lang, en ? "GitHub private vulnerability report" : "GitHub 私密漏洞报告")}
                  </a>
                </li>
                {site.contact && (
                  <li>
                    <a href="mailto:security@argustask.com">security@argustask.com</a>
                  </li>
                )}
              </ul>
            </div>
          ) : (
            <div
              className={"site-prose" + (policy === "privacy" ? " privacy-content" : "")}
              dangerouslySetInnerHTML={{ __html: site.translations[lang][policy] }}
            />
          )}
        </article>
      </div>
    </SiteFrame>
  );
}
