import { copyFor, localize } from "@/lib/site-i18n";
import { longDate } from "@/components/home/Releases";
import { DownloadButton } from "@/components/site/DownloadButton";
import { CopyButton } from "@/components/site/CopyButton";
import { Icon } from "@/components/site/Icon";
import { KindFilter } from "@/components/site/KindFilter";
import { SiteFrame } from "@/components/site/SiteFrame";
import { VersionNav } from "@/components/site/VersionNav";
import { pageMetadata } from "@/lib/page";
import { changelogLanguage, localized, nexusPreview, nexusReleases, origin, repo, site, text, type Language, type ReleaseNote } from "@/lib/site";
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
    page: "发布页",
    compare: "与上一版比较",
    filter: "按类别筛选",
    all: "全部",
    copyLink: "复制此版本的链接",
    copied: "已复制链接",
    facts: (nexus: number, upstream: number, first: string) => [`${nexus} 个 Argus Nexus 版本`, `${upstream} 个 Argus 原版历史版本`, `Nexus 首个版本发布于 ${first}`],
    nexusBranch: "Argus Nexus 分支",
    originBranch: "Argus 原版主线",
    forkPoint: "分支基线",
    branchMap: "版本分支",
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
    nexusBranch: "Argus Nexus branch",
    originBranch: "Original Argus mainline",
    forkPoint: "Fork point",
    branchMap: "Release branches",
    sourceNote: "Releases are shown by date across two branches, Argus Nexus and original Argus. Upstream releases are refreshed during the site build, with checked-in history retained when the network is unavailable.",
    sourceLink: "Argus Releases",
  },
};

export const changelogMetadata = (lang: Language) =>
  pageMetadata({ lang, path: "/changelog/", title: copyFor(lang, copy).title, description: copyFor(lang, copy).description });

export function Changelog({ lang }: { lang: Language }) {
  const t = copyFor(lang, copy),
    notes = [...site.changelog[lang]],
    r = site.release;
  const ownNotes = nexusReleases(lang);
  const isNexusRelease = (note: ReleaseNote) => note.compare.startsWith(repo + "/compare/");
  const byVersion = (a: ReleaseNote, b: ReleaseNote) => {
    const av = a.version.split(".").map(Number), bv = b.version.split(".").map(Number);
    for (let i = 0; i < Math.max(av.length, bv.length); i++) {
      const difference = (bv[i] ?? 0) - (av[i] ?? 0);
      if (difference) return difference;
    }
    return b.date.localeCompare(a.date);
  };
  const nexusBranch = notes.filter(isNexusRelease).sort(byVersion);
  const originBranch = notes.filter((note) => !isNexusRelease(note)).sort(byVersion);
  const branchId = (note: ReleaseNote) => `${isNexusRelease(note) ? "nexus" : "argus"}-v${note.version}`;
  const first = ownNotes.at(-1);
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
  const renderRelease = (note: ReleaseNote, isNexus: boolean) => {
    const id = branchId(note);
    return <article key={id} id={id} className={"cl-release" + (note.withdrawn ? " is-withdrawn" : "") + (!isNexus ? " is-upstream" : "") + (note.version === r.version && isNexus ? " is-nexus-latest" : "")} data-kinds={kindsOf(note)}>
      <header className="cl-release-head" data-rise="">
        <h2><a href={"#" + id} className="figures">v{note.version}</a></h2>
        {isNexus && note.version === r.version && <span className="release-badge is-nexus-latest">{lang === "zh" ? "Nexus 最新版" : localize(lang, "Latest Nexus")}</span>}
        {!isNexus && <span className="release-badge is-upstream">{lang === "zh" ? "Argus 原版" : localize(lang, "Original Argus")}</span>}
        {note.withdrawn && <span className="release-badge is-muted">{t.withdrawn}</span>}
        <time dateTime={note.date}>{longDate(note.date, lang)}</time>
        <CopyButton className="cl-copy" icon="link" text={origin + localized(lang, "/changelog/") + "#" + id} label={t.copyLink} done={t.copied} />
        <span className="cl-links">
          {note.version === r.version && <a href={repo + "/releases/tag/v" + note.version}>{t.page} <Icon name="external" size={13} /></a>}
          {note.compare?.startsWith(repo) && <a href={note.compare}>{t.compare} <Icon name="external" size={13} /></a>}
        </span>
      </header>
      <ReleaseBody note={note} lang={lang} />
    </article>;
  };
  return (
    <SiteFrame lang={lang} path="/changelog/" title={t.title}>
      <div className="site-wrap changelog">
        <header className="cl-head">
          <h1>{t.h1}</h1>
          {lang !== "zh" && lang !== "zh-TW" && lang !== "en" && notes.some((note) => note.sourceLanguage === "en") && <p className="release-language">{localize(lang, "Recent Argus original release notes are shown in English.")}</p>}
          {nexusPreview && <p>{lang === "zh" ? "Nexus 尚无已发布版本或更新日志。界面资料取自 Argus 上游。" : "Nexus has no published releases or release notes yet. Interface information is based on Argus upstream."}</p>}
          {!nexusPreview && <ul className="cl-facts figures">
            {t.facts(ownNotes.length, notes.length - ownNotes.length, first ? longDate(first.date, lang) : "").map((fact) => (
              <li key={fact}>{fact}</li>
            ))}
          </ul>}
          {!nexusPreview && <p className="cl-source">{lang === "zh" ? <>更新日志分为 Argus 原版主线和从 v0.8.0 基线分出的 Argus Nexus 支线。原版发布记录在构建时从上游获取，网络不可用时使用仓库内归档。<a href="https://github.com/Ray-lea/Argus/releases">查看 Argus 原版发布</a></> : <>{t.sourceNote} <a href="https://github.com/Ray-lea/Argus/releases">{t.sourceLink}</a>.</>}</p>}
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
            branches={{ nexus: t.nexusBranch, argus: t.originBranch }}
            mainline={originBranch.map((note) => ({
              id: branchId(note),
              version: note.version,
              date: longDate(note.date, lang),
              note: note.withdrawn ? t.withdrawn : undefined,
              kinds: kindsOf(note),
            }))}
            nexus={nexusBranch.map((note) => ({
              id: branchId(note), version: note.version, date: longDate(note.date, lang),
              note: note.withdrawn ? t.withdrawn : undefined, kinds: kindsOf(note),
            }))}
            forkId="argus-v0.8.0"
          />}
          <div className="cl-main">
          {!nexusPreview && <KindFilter label={t.filter} options={[{ kind: "", title: t.all, count: total }, ...options]} />}
          {!nexusPreview && <div className="cl-history" aria-label={t.branchMap}>
            {originBranch.flatMap((note) => {
              const upstream = renderRelease(note, false);
              if (note.version !== "0.8.0") return [upstream];
              return [upstream, <div className="cl-fork-track" key="nexus-fork" aria-label={t.nexusBranch}>
                <div className="cl-fork-label">{t.nexusBranch}</div>
                {nexusBranch.map((nexusNote) => renderRelease(nexusNote, true))}
              </div>];
            })}
          </div>}
          </div>
        </div>
      </div>
    </SiteFrame>
  );
}
