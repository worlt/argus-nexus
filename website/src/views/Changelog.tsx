import { copyFor, localize } from "@/lib/site-i18n";
import { longDate } from "@/components/home/Releases";
import { DownloadButton } from "@/components/site/DownloadButton";
import { CopyButton } from "@/components/site/CopyButton";
import { Icon } from "@/components/site/Icon";
import { KindFilter } from "@/components/site/KindFilter";
import { SiteFrame } from "@/components/site/SiteFrame";
import { VersionNav } from "@/components/site/VersionNav";
import { pageMetadata } from "@/lib/page";
import { changelogHash, changelogLanguage, localized, nexusPreview, nexusReleases, origin, repo, site, text, type Language, type ReleaseNote } from "@/lib/site";
import { languageInfo } from "@/lib/languages";

// A release's notice, intro and groups of entries; new features as cards.
function ReleaseBody({ note, lang }: { note: ReleaseNote; lang: Language }) {
  return (
    <div lang={languageInfo(note.sourceLanguage ?? changelogLanguage(lang)).tag} className="release-content">
      {note.notice && (
        <p className="cl-notice">
          <Icon name="alert" size={16} />
          {note.notice}
        </p>
      )}
      {note.introHtml && <p className="cl-intro" dangerouslySetInnerHTML={{ __html: note.introHtml }} />}
      {note.groups.map((group) => (
        <section key={group.title} className={"cl-group is-" + group.kind} data-rise="">
          <h3>
            <span className="cl-kind">{group.title}</span>
            <small className="figures">{group.items.length}</small>
          </h3>
          <ul className={group.kind === "feature" ? "cl-cards" : "cl-items"}>
            {group.items.map((item, j) => (
              <li key={j}>
                {item.label && <b>{item.label}</b>}
                <span dangerouslySetInnerHTML={{ __html: item.html }} />
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

// Every release from the changelog files, newest first: the version index on
// the side, each release with its intro and its groups of entries.
const copy = {
  zh: {
    title: "Argus Nexus 更新日志",
    description: "Argus Nexus 各版本的新功能、修复、性能改进与升级提示，取自项目的更新日志。",
    h1: "更新日志",
    download: "下载",
    rss: "订阅发布",
    releases: "GitHub Releases",
    index: "版本",
    latest: "最新",
    withdrawn: "已撤回",
    page: "发布页面",
    compare: "与上一版比较",
    filter: "按类别筛选",
    all: "全部",
    copyLink: "复制此版本的链接",
    copied: "已复制链接",
    facts: (nexus: number, upstream: number, first: string) => [`${nexus} 个 Argus Nexus 版本`, `${upstream} 个 Argus 原版历史版本`, `Nexus 首个版本发布于 ${first}`],
  },
  en: {
    title: "Argus Nexus changelog",
    description: "New features, fixes, performance work and upgrade notes in each Argus Nexus release, from the project's changelog.",
    h1: "Changelog",
    download: "Download",
    rss: "Subscribe",
    releases: "GitHub Releases",
    index: "Versions",
    latest: "Latest",
    withdrawn: "Withdrawn",
    page: "Release page",
    compare: "Compare with previous",
    filter: "Filter by kind",
    all: "All",
    copyLink: "Copy a link to this release",
    copied: "Link copied",
    facts: (nexus: number, upstream: number, first: string) => [`${nexus} Argus Nexus releases`, `${upstream} original Argus releases`, `First Nexus release ${first}`],
    sourceNote: "Releases are shown by date across two branches, Argus Nexus and original Argus. Upstream releases are refreshed during the site build, with checked-in history retained when the network is unavailable.",
    sourceLink: "Argus Releases",
  },
};

export const changelogMetadata = (lang: Language) =>
  pageMetadata({ lang, path: "/changelog/", title: copyFor(lang, copy).title, description: copyFor(lang, copy).description });

export function Changelog({ lang }: { lang: Language }) {
  const t = copyFor(lang, copy),
    notes = [...site.changelog[lang]].sort((a, b) => b.date.localeCompare(a.date) || b.version.localeCompare(a.version)),
    r = site.release;
  const ownNotes = nexusReleases(lang);
  const ownVersions = new Set(ownNotes.map((note) => note.version));
  const first = ownNotes.at(-1);
  const isNexus = (note: ReleaseNote) => note.compare.startsWith(repo + "/compare/");
  // The kinds of entries in any release, new features first, with their
  // titles and how many entries each has across all releases.
  const kinds = new Map<string, { kind: string; title: string; count: number }>();
  for (const note of notes)
    for (const group of note.groups) {
      const known = kinds.get(group.kind) ?? { kind: group.kind, title: group.title, count: 0 };
      known.count += group.items.length;
      kinds.set(group.kind, known);
    }
  const order = ["feature", "fix", "performance", "breaking", "upgrade", "known", "other"];
  const options = [...kinds.values()].sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind));
  const total = options.reduce((sum, k) => sum + k.count, 0);
  const kindsOf = (note: ReleaseNote) => [...new Set(note.groups.map((g) => g.kind))].join(" ");
  const sourceLabel = (note: ReleaseNote) => isNexus(note)
    ? (lang === "zh" ? "Argus Nexus" : "Argus Nexus")
    : (lang === "zh" ? "Argus 原版" : "Original Argus");
  return (
    <SiteFrame lang={lang} path="/changelog/" title={t.title}>
      <div className="site-wrap changelog">
        <header className="cl-head">
          <h1>{t.h1}</h1>
          {lang !== "zh" && lang !== "zh-TW" && lang !== "en" && notes.some((note) => note.sourceLanguage === "en") && <p className="release-language">{localize(lang, "Recent Argus original release notes are shown in English.")}</p>}
          {nexusPreview && <p>{lang === "zh" ? "Nexus 尚无已发布版本或更新日志，界面资料取自 Argus 上游。" : "Nexus has no published releases or release notes yet. Interface information is based on Argus upstream."}</p>}
          {!nexusPreview && <ul className="cl-facts figures">
            {t.facts(ownNotes.length, notes.length - ownNotes.length, first ? longDate(first.date, lang) : "").map((fact) => (
              <li key={fact}>{fact}</li>
            ))}
          </ul>}
          {!nexusPreview && <p className="cl-source">{lang === "zh" ? <>Argus Nexus 基于 Argus v0.8.0 独立发展。原版发布记录在构建时从上游获取，网络不可用时使用仓库内归档。<a href="https://github.com/Ray-lea/Argus/releases">查看 Argus 原版发布</a></> : <>{t.sourceNote} <a href="https://github.com/Ray-lea/Argus/releases">{t.sourceLink}</a>.</>}</p>}
          {!nexusPreview && <div className="cl-source-legend" aria-label={lang === "zh" ? "版本来源" : "Release sources"}>
            <span className="cl-source-key is-agn"><i aria-hidden="true" />AGN · {lang === "zh" ? "Argus Nexus" : "Argus Nexus"}</span>
            <span className="cl-source-key is-ag"><i aria-hidden="true" />AG · {lang === "zh" ? "Argus 原版" : "Original Argus"}</span>
          </div>}
          <div className="cl-actions">
            {!nexusPreview && <DownloadButton
              primary
              href={r.files.installer.url}
              arm64={r.files.installerArm64?.url}
              page={localized(lang, "/download/")}
              started={text[lang].started}
            >
              {t.download} {r.tag}
            </DownloadButton>}
            {!nexusPreview && <a className="btn" href={repo + "/releases.atom"}>
              <Icon name="rss" size={16} />
              {t.rss}
            </a>}
            <a className="btn" href={nexusPreview ? repo : repo + "/releases"}>
              <Icon name="github" size={16} />
              {t.releases}
            </a>
          </div>
        </header>

        <div className="cl-body">
          {!nexusPreview && <VersionNav
            label={t.index}
            versions={notes.map((note) => ({
              id: changelogHash(note).slice(1),
              version: note.version,
              date: longDate(note.date, lang),
              note: note.withdrawn ? t.withdrawn : undefined,
              kinds: kindsOf(note),
              source: isNexus(note) ? "agn" : "ag",
              sourceLabel: sourceLabel(note),
            }))}
          />}
          <div className="cl-main">
          {!nexusPreview && <KindFilter label={t.filter} options={[{ kind: "", title: t.all, count: total }, ...options]} />}
          {!nexusPreview && <div className="cl-list">
            {notes.map((note) => (
              <article
                key={note.version}
                id={changelogHash(note).slice(1)}
                className={"cl-release" + (note.withdrawn ? " is-withdrawn" : "") + (!isNexus(note) ? " is-upstream" : "") + (note.version === r.version ? " is-nexus-latest" : "")}
                data-kinds={kindsOf(note)}
              >
                <header className="cl-release-head" data-rise="">
                  <h2>
                    <a href={changelogHash(note)} className="figures">
                      v{note.version}
                    </a>
                  </h2>
                  {note.version === r.version && <span className="release-badge is-nexus-latest">{lang === "zh" ? "Argus Nexus" : localize(lang, "Latest Nexus")}</span>}
                  {!isNexus(note) && <span className="release-badge is-upstream">{lang === "zh" ? "Argus 原版" : localize(lang, "Original Argus")}</span>}
                  {note.withdrawn && <span className="release-badge is-muted">{t.withdrawn}</span>}
                  <time dateTime={note.date}>{longDate(note.date, lang)}</time>
                  <CopyButton
                    className="cl-copy"
                    icon="link"
                    text={origin + localized(lang, "/changelog/") + changelogHash(note)}
                    label={t.copyLink}
                    done={t.copied}
                  />
                  <span className="cl-links">
                    {note.version === r.version && (
                      <a href={repo + "/releases/tag/v" + note.version}>
                        {t.page} <Icon name="external" size={13} />
                      </a>
                    )}
                    {note.compare && note.compare.startsWith(repo) && (
                      <a href={note.compare}>
                        {t.compare} <Icon name="external" size={13} />
                      </a>
                    )}
                  </span>
                </header>
                <ReleaseBody note={note} lang={lang} />
              </article>
            ))}
          </div>}
          </div>
        </div>
      </div>
    </SiteFrame>
  );
}
