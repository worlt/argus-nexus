import { differences, fastest, latency, questions } from "@/lib/home-content";
import { about, development, localized, mebibytes, nexusPreview, origin, repo, site, stable } from "@/lib/site";

export const dynamic = "force-static";

// Home page links into the development edition; here they name the stable page
// that describes the released version, when it has one.
const absolute = (href: string) => {
  const [path, hash] = href.split(/#(.*)/s);
  const file = Object.keys(development.routes).find((name) => development.routes[name] === path);
  return origin + ((file && stable.routes[file]) || path) + (hash ? "#" + hash : "");
};
const markdown = (path: string) => origin + "/llms.mdx" + path + "content.md";

// The site for language models (llmstxt.org): what Argus is, the facts the home
// page states, and the stable documentation as Markdown.
export function GET() {
  const r = site.release,
    { installer, portable, installerArm64, portableArm64 } = r.files;
  const released = site.changelog.en[0]?.version === r.version ? site.changelog.en[0].date : r.published.slice(0, 10);
  const arm64Lines = installerArm64 && portableArm64
    ? [
        `- Installer (ARM64): ${installerArm64.url} (${mebibytes(installerArm64.size)} MiB, SHA-256 ${installerArm64.sha256})`,
        `- Portable edition (ARM64): ${portableArm64.url} (${mebibytes(portableArm64.size)} MiB, SHA-256 ${portableArm64.sha256})`,
      ]
    : [];
  const lines = [
    nexusPreview ? "# Argus Nexus website preview" : "# Argus",
    "",
    "> " + about.en.description,
    "",
    about.en.lead,
    "",
    "中文简介：" + about.zh.description,
    "",
    ...(nexusPreview ? ["- Nexus release: none published yet"] : [`- Latest release: ${r.tag}, released ${released}`]),
    ...(!nexusPreview ? ["- System requirements: " + site.translations.en.operatingSystem, "- Price and license: free and open source under AGPL-3.0"] : []),
    ...(nexusPreview ? ["- Nexus installers: not available yet", "- The interface demo is based on the Argus upstream project."] : [
      `- Installer: ${installer.url} (${mebibytes(installer.size)} MiB, SHA-256 ${installer.sha256})`,
      `- Portable edition: ${portable.url} (${mebibytes(portable.size)} MiB, SHA-256 ${portable.sha256})`,
    ]),
    ...arm64Lines,
    "- Source code: " + repo,
    nexusPreview
      ? "- Any interface measurements shown on this site describe the Argus upstream project, not a Nexus release."
      : `- Measured speed: ${latency("en").find((row) => row.id === fastest.id)?.label} takes ${fastest.argus} ms in Argus and ${fastest.native} ms in Task Manager (median time from the click until the window shows the target content)`,
    ...(!nexusPreview ? [""] : []),
    ...(!nexusPreview ? ["Compared with the Windows Task Manager (only the differences):", ""] : []),
    ...(!nexusPreview ? differences("en").map(([need, argus, native]) => `- ${need}: Argus — ${argus}. Task Manager — ${native}.`) : []),
    ...(!nexusPreview ? [""] : []),
    ...(!nexusPreview ? ["Questions:", ""] : []),
    ...(!nexusPreview ? questions("en").map(([, question, answer, link]) => `- ${question} ${answer} (${absolute(link)})`) : []),
    "",
    nexusPreview
      ? "Documentation is inherited from the Argus upstream project. See the source and license notes in the Nexus repository."
      : `The documentation is written in Chinese. The sections after Website link to the Markdown of each page in the stable edition, released with ${r.tag}.`,
    "",
    "## Website",
    "",
    `- [Home](${origin}/en/): ${nexusPreview ? "Nexus website preview in English; the Chinese homepage is " + origin + "/" : "overview in English; the Chinese home page is " + origin + "/"}`,
    nexusPreview
      ? `- [Download](${origin}/en/download/): Nexus installers have not been released yet.`
      : `- [Download](${origin}/en/download/): installer, portable edition, system requirements and checksums`,
    nexusPreview
      ? `- [Release status](${origin}/en/changelog/): no Nexus release notes yet.`
      : `- [Changelog](${origin}/en/changelog/): new features, fixes and upgrade notes in every release`,
    nexusPreview
      ? `- [Privacy](${origin}/en/privacy/): inherited application privacy information; this website preview does not request updates or downloads.`
      : `- [Privacy](${origin}/en/privacy/): local data, update requests and network connections`,
    ...(nexusPreview ? [] : [`- [Security](${origin}/en/security/): reporting a vulnerability`]),
    "",
    ...(nexusPreview ? [] : stable.nav.flatMap((group) => [
      "## " + group.label,
      "",
      ...group.items.flatMap((item) => [
        `- [${item.label}](${markdown(item.path)})` + (item.note ? ": " + item.note : ""),
        ...(item.children ?? []).map(
          (child) => `  - [${child.label}](${markdown(child.path)})` + (child.note ? ": " + child.note : ""),
        ),
      ]),
      "",
    ])),
    "## Optional",
    "",
    nexusPreview
      ? `- [Upstream documentation](${repo}/blob/main/UPSTREAM.md): source and license notes`
      : `- [Full documentation](${origin}/llms-full.txt): every page above in one file, in Chinese`,
    ...(!nexusPreview ? [`- [Development documentation](${origin + development.base}): the main branch, with changes not yet released`] : []),
    ...(!nexusPreview ? [`- [Interaction latency](${origin}/benchmarks/windows-interaction.json): the raw measurements behind the speed figure`] : []),
    `- [简体中文首页](${origin + localized("zh")}): the home page in Chinese`,
  ];
  return new Response(lines.join("\n") + "\n", { headers: { "Content-Type": "text/plain; charset=utf-8" } });
}
