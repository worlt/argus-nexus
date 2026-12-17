import data from "../../content/site.json";
import { downloadOrigin, origin, repo } from "../../scripts/release.mjs";
import { languages, localized, notesLanguage, languageInfo, type Language } from "./languages";
import { withLanguages } from "./site-i18n";

export { downloadOrigin, origin, repo };

export type { Language } from "./languages";
export { localized } from "./languages";
export type Policy = "privacy" | "signing" | "security";
export const policies: Policy[] = ["privacy", "signing", "security"];
interface Download {
  name: string;
  size: number;
  sha256: string;
  url: string;
  upstream: string;
}
export interface DocLink {
  label: string;
  file: string;
  path: string;
  note: string;
  /** The page's own pages, a folder in the sidebar (scripts/content.mjs). */
  children?: DocLink[];
}

/** A chapter's pages in reading order, each followed by its own pages. */
export const chapterPages = (items: DocLink[]) => items.flatMap((item) => [item, ...(item.children ?? [])]);
interface Snapshot {
  nexusPreview?: boolean;
  softwareLanguages: string[];
  release: {
    version: string;
    tag: string;
    published: string;
    beta: string;
    files: {
      installer: Download;
      portable: Download;
      installerArm64?: Download;
      portableArm64?: Download;
    };
  };
  translations: Record<
    Language,
    {
      operatingSystem: string;
      requirements: string;
      signing: string;
      privacy: string;
      // The README's feature demos that fit a phone's width, with their
      // captions; absent from a site.json written before they were read.
      features?: FeatureDemo[];
    }
  >;
  editions: Edition[];
  contact: boolean;
  // Each language that has release notes; the others fall back to changelogLanguage.
  changelog: Partial<Record<Language, ReleaseNote[]>>;
  // Commits per day up to the documented development commit.
  activity: { total: number; first: string; days: [string, number][] };
  // GitHub's figures, absent when they could not be fetched.
  repository: { stars: number; forks: number; releases: number; downloads: number; checked: string } | null;
}
// One animated demo of the README's feature table (docs/images/features/),
// as the README shows it: an image per theme, its description, and the
// caption as the title, the language's colon and the text.
export interface FeatureDemo {
  light: string;
  dark: string;
  alt: string;
  title: string;
  separator: string;
  text: string;
}
// One release of the changelog: plain text for summaries, HTML (links kept) for the full notes.
export interface ReleaseNote {
  version: string;
  date: string;
  // GitHub's comparison with the previous release; empty for the first.
  compare: string;
  notice: string;
  withdrawn: boolean;
  intro: string;
  introHtml: string;
  groups: {
    title: string;
    kind: "feature" | "fix" | "performance" | "breaking" | "upgrade" | "known" | "other";
    items: { label: string; text: string; html: string }[];
  }[];
}
export interface Edition {
  id: "stable" | "dev";
  label: string;
  note: string;
  ref: string;
  base: string;
  folder: string;
  routes: Record<string, string>;
  nav: { label: string; items: DocLink[] }[];
}
// Written by scripts/content.mjs; raise siteFormat there when this shape changes.
if (data.format !== 7)
  throw Error("content/site.json is from an older version of the website scripts. Restart start-website.bat.");
const snapshot = data as unknown as Snapshot;
// The language a page's release notes are in: its own changelog, or the
// source language's when the release has no edition in it.
export const changelogLanguage = (lang: Language): Language =>
  snapshot.changelog[lang]?.length ? lang : notesLanguage(lang);
export const site = {
  ...snapshot,
  changelog: Object.fromEntries(languages.map(({ id }) => [id, snapshot.changelog[changelogLanguage(id)] ?? []])) as Record<Language, ReleaseNote[]>,
  translations: Object.fromEntries(languages.map(({ id }) => [id, snapshot.translations[id] ?? snapshot.translations[notesLanguage(id)]])) as Snapshot["translations"],
};
export const nexusPreview = snapshot.nexusPreview === true;
export const [stable, development] = site.editions;
// The first native release documents the interface demonstrated on the home page.
const [releaseMajor, releaseMinor] = site.release.version.split(".").map(Number);
export const nativeStable = releaseMajor > 0 || (releaseMajor === 0 && releaseMinor >= 4);
// The development base is nested inside the stable one; the last match is the closest.
export const editionOf = (path: string) =>
  site.editions.findLast((edition) => path.startsWith(edition.base)) ?? stable;
export const text = withLanguages({
  zh: {
    home: "首页",
    docs: "文档",
    download: "下载",
    changelog: "更新日志",
    started: "下载已开始",
    install: "下载 Windows 版",
    skip: "跳到正文",
    privacy: "隐私政策",
    signing: "代码签名策略",
    security: "安全报告",
    contact: "联系维护者",
    questions: "常见问题",
    source: "源代码",
    language: "语言",
    search: "搜索文档",
    theme: "主题",
    themeOptions: { auto: "跟随系统", light: "浅色", dark: "深色" },
  },
  en: {
    home: "Home",
    docs: "Docs",
    download: "Download",
    changelog: "Changelog",
    started: "Download started",
    install: "Download for Windows",
    skip: "Skip to content",
    privacy: "Privacy",
    signing: "Code signing policy",
    security: "Security",
    contact: "Contact",
    questions: "Questions",
    source: "Source code",
    language: "Language",
    search: "Search docs",
    theme: "Theme",
    themeOptions: { auto: "System", light: "Light", dark: "Dark" },
  },
});
// What Argus is: the home page's head tags and lead, the structured data and llms.txt.
export const about = withLanguages({
  zh: {
    title: "Argus Nexus · Windows 系统监控项目",
    description:
      "Argus Nexus 是基于 Argus v0.8.0 开发的独立衍生项目。当前网站展示项目状态、文档和注明来源的应用界面演示，Nexus 安装包尚未发布。",
    lead: "这里介绍 Argus Nexus 项目、文档与网站预览。应用界面演示和部分文档沿用 Argus 上游内容，并在相应页面注明来源。Nexus 尚无可供下载的发行版。",
  },
  en: {
    title: "Argus Nexus · Windows system monitoring project",
    description:
      "Argus Nexus is an independent derivative project based on Argus v0.8.0. This site presents project status, documentation and an attributed interface demo. No Nexus installer has been released.",
    lead: "Explore the Argus Nexus project, documentation and website preview. The interface demo and some documentation are inherited from Argus and attributed on the relevant pages. No Nexus release is available to download.",
  },
});
export const jsonLd = (data: unknown) =>
  JSON.stringify(data).replaceAll("<", "\\u003c");
export const sourceFor = (lang: Language) => languageInfo(lang).tag;
export const mebibytes = (bytes: number) => (bytes / 1048576).toFixed(1);
// The withdrawn releases are left out; the last entry is the first release.
export const releases = (lang: Language) => site.changelog[lang].filter((note) => !note.withdrawn);
// The same entity on every page that describes it; the home page adds its features.
export function softwareSchema(lang: Language, features?: string[]) {
  const { release } = site;
  if (nexusPreview) return {
    "@context": "https://schema.org",
    "@type": "WebSite",
    name: "Argus Nexus preview",
    url: origin + localized(lang),
    description: about[lang].description,
    inLanguage: site.softwareLanguages,
    sameAs: [repo],
  };
  return {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    "@id": origin + "/#software",
    name: nexusPreview ? "Argus Nexus preview" : "Argus",
    url: origin + localized(lang),
    description: about[lang].description,
    image: origin + "/assets/argus.svg",
    screenshot: origin + "/assets/preview-" + notesLanguage(lang) + "-dark.png",
    applicationCategory: "UtilitiesApplication",
    operatingSystem: site.translations[lang].operatingSystem,
    inLanguage: site.softwareLanguages,
    ...(nexusPreview ? {} : {
    softwareVersion: release.version,
    datePublished: releases(lang).at(-1)?.date,
    dateModified: release.published.slice(0, 10),
    downloadUrl: release.files.installer.url,
    }),
    installUrl: origin + localized(lang, "/download/"),
    ...(nexusPreview ? {} : { fileSize: mebibytes(release.files.installer.size) + " MiB" }),
    ...(nexusPreview ? {} : {
    releaseNotes: origin + localized(lang, "/changelog/"),
    softwareHelp: { "@type": "CreativeWork", url: origin + stable.base },
    featureList: features,
    license: repo + "/blob/" + release.tag + "/LICENSE",
    }),
    isAccessibleForFree: true,
    sameAs: [repo],
    offers: { "@type": "Offer", price: "0", priceCurrency: "USD" },
  };
}
