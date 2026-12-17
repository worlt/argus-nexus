import { copyFor, localize } from "@/lib/site-i18n";
import { development, localized, nexusPreview, repo, site, stable, text, type Language } from "@/lib/site";
import { SiteLink } from "./SiteLink";

export function Footer({ lang = "zh" }: { lang?: Language }) {
  const t = text[lang],
    en = lang !== "zh";
  const columns = localize(lang, [
    {
      title: localize(lang, en ? "Product" : "产品"),
      links: [
        [localized(lang, "/download/"), t.download],
        [localized(lang, "/#faq"), t.questions],
        [localized(lang, "/changelog/"), t.changelog],
      ],
    },
    {
      title: localize(lang, en ? "Documentation (Chinese)" : "文档"),
      links: [
        [stable.base, nexusPreview ? "Argus 原版文档 · v0.8.0" : localize(lang, en ? "Stable" : "稳定版") + " " + site.release.tag],
        [development.base, nexusPreview ? "Nexus 开发文档" : localize(lang, en ? "Development" : "开发版")],
        [
          (stable.nav.find((group) => group.label === "使用指南") ?? stable.nav[0])?.items[0]?.path ?? stable.base,
          localize(lang, en ? "User guide" : "使用指南"),
        ],
      ],
    },
    {
      title: localize(lang, en ? "Project" : "项目"),
      links: [
        [repo, "GitHub"],
        [repo + "/issues", localize(lang, en ? "Issues" : "问题反馈")],
        [repo + "/blob/main/LICENSE", "AGPL-3.0"],
      ],
    },
    {
      title: localize(lang, en ? "Policies" : "政策"),
      links: [
        [localized(lang, "/privacy/"), t.privacy],
        [localized(lang, "/signing/"), t.signing],
        [localized(lang, "/security/"), t.security],
      ],
    },
  ]);
  return (
    <footer className="site-wrap site-footer">
      <div className="footer-brand">
        <SiteLink lang={lang} className="brand" href={localized(lang)}>
          <img src="/assets/argus.svg" width="22" height="22" alt="" />
          {nexusPreview ? "Argus Nexus" : "Argus"}
        </SiteLink>
        <p>
          {nexusPreview ? (en
            ? "Argus Nexus website preview. Read the upstream v0.8.0 documentation archive or current repository development docs."
            : "Argus Nexus 网站预览。可查阅 Argus v0.8.0 原版文档存档与当前仓库的开发文档。") : localize(lang, en
            ? "A fast, modern, information-rich task manager for Windows."
            : "快速、现代、信息丰富的 Windows 任务管理器。")}
        </p>
      </div>
      <nav className="footer-links" aria-label={localize(lang, en ? "Site" : "站点")}>
        {columns.map((column) => (
          <div key={column.title}>
            <h2>{column.title}</h2>
            {column.links.map(([href, label]) => (
              <SiteLink lang={lang} key={label} href={href}>
                {label}
              </SiteLink>
            ))}
          </div>
        ))}
      </nav>
      <p className="footer-fine">
        {nexusPreview
          ? <><a href={repo + "/blob/main/UPSTREAM.md"}>{localize(lang, en ? "Upstream source and license" : "上游来源与许可")}</a> · <a href={repo + "/issues"}>GitHub Issues</a></>
          : <>© Argus contributors · <a href={site.contact ? "mailto:contact@argustask.com" : repo + "/issues"}>{t.contact}</a></>}
      </p>
    </footer>
  );
}
