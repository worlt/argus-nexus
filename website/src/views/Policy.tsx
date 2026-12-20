import { copyFor, localize } from "@/lib/site-i18n";
import { SiteFrame } from "@/components/site/SiteFrame";
import { pageMetadata } from "@/lib/page";
import { localized, nexusPreview, repo, site, text, type Language, type Policy as PolicyName } from "@/lib/site";

const summary = (lang: Language, policy: PolicyName) => {
  const en = lang !== "zh";
  return {
    privacy: localize(lang, en
      ? "How Argus Nexus stores data and connects to update services."
      : "Argus Nexus 的本地数据存储、更新请求与网络连接。"),
    signing: localize(lang, en
      ? "Update signature verification and code signing policy for Argus Nexus."
      : "Argus Nexus 的更新签名校验与代码签名说明。"),
    security: localize(lang, en
      ? "Report a vulnerability privately to the Argus Nexus maintainers."
      : "向 Argus Nexus 维护者私下报告安全漏洞。"),
  }[policy];
};

export const policyMetadata = (lang: Language, policy: PolicyName) =>
  pageMetadata({
    lang,
    path: "/" + policy + "/",
    title: text[lang][policy] + " · Argus Nexus",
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
          {policy === "security" ? (
            <div className="site-prose">
              <p>
                {localize(lang, en
                  ? "Send the affected Argus Nexus and Windows versions, reproduction steps and expected impact to the maintainers."
                  : "请提供受影响的 Argus Nexus 与 Windows 版本、复现步骤和可能的影响。")}
              </p>
              <ul>
                <li>
                  <a href={repo + "/security/advisories/new"}>
                    {localize(lang, en ? "GitHub private vulnerability report" : "GitHub 私密漏洞报告")}
                  </a>
                </li>
                <li>
                  <a href={repo + "/issues"}>GitHub Issues</a>
                </li>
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
