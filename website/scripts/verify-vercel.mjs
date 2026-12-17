import assert from "node:assert/strict";
import { readdir, readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import { repoRoot } from "./paths.mjs";

const output = join(process.cwd(), "..", "target", "official-web", "dist");
const site = JSON.parse(await readFile(join(process.cwd(), "content", "site.json"), "utf8"));
const release = JSON.parse(await readFile(join(output, "release.json"), "utf8"));
assert.equal(site.nexusPreview, true);
assert.equal(release.available, false);
assert.equal(release.nexusPreview, true);
assert.equal(release.snapshotDocs, true);
assert.equal(release.sourceCommit, undefined);
assert.equal(release.sourceTag, undefined);
assert.deepEqual(release.downloads, []);
assert.equal(site.repository, null);
for (const directory of ["downloads", "updates", "packages"]) {
  const entries = await readdir(join(output, directory));
  assert(entries.length === 0 || entries.every((entry) => entry.startsWith(".")), `${directory} must not contain release assets`);
}
for (const page of ["index.html", "download/index.html", "changelog/index.html", "en/download/index.html"]) {
  const html = await readFile(join(output, "site", page), "utf8");
  assert.match(html, /Nexus/);
  assert.doesNotMatch(html, /https:\/\/dl\.argustask\.com/);
}
const download = await readFile(join(output, "site", "download/index.html"), "utf8");
assert.match(download, /Nexus installers are not available yet|Nexus 安装包尚未发布/);
assert.doesNotMatch(download, /Argus_[0-9].*\.exe/);
const security = await readFile(join(output, "site", ".well-known", "security.txt"), "utf8");
assert.match(security, /github\.com\/worlt\/argus-nexus\/security\/advisories\/new/);
assert.doesNotMatch(security, /argustask\.com|Ray-lea\/Argus/);
assert((await stat(join(output, "site", "sitemap.xml"))).size > 0);
for (const file of ["llms.txt"]) {
  const body = await readFile(join(output, "site", file), "utf8");
  assert.doesNotMatch(body, /argustask\.com|Ray-lea\/Argus|dl\.argustask\.com/);
}
const modelIndex = await readFile(join(output, "site", "llms-full.txt"), "utf8");
assert.match(modelIndex, /Argus Nexus documentation/);
assert.match(modelIndex, /进程页列出正在运行的进程/);
assert.match(modelIndex, /原版文档存档/);
const logPage = await readFile(join(output, "site", "changelog/index.html"), "utf8");
assert.match(logPage, /Nexus has no published releases|Nexus 尚无已发布版本/);
assert.doesNotMatch(logPage, /releases\.atom|Ray-lea\/Argus/);
assert.match(logPage, /Argus Nexus 更新状态/);
const sitemap = await readFile(join(output, "site", "sitemap.xml"), "utf8");
assert.doesNotMatch(sitemap, /argustask\.com/);

for (const edition of ["stable", "dev"]) {
  const index = JSON.parse(await readFile(join(output, `site/docs-search/${edition}.json`), "utf8"));
  assert(index.pages.length > 0, `${edition} documentation must be searchable`);
  assert(index.pages.some((page) => page[1].includes("进程")), `${edition} process documentation must be searchable`);
}
const stableGuide = await readFile(join(output, "site/docs/guide/processes/index.html"), "utf8");
const developmentGuide = await readFile(join(output, "site/docs/dev/guide/processes/index.html"), "utf8");
assert.match(stableGuide, /进程页列出正在运行的进程/);
assert.match(developmentGuide, /进程页列出正在运行的进程/);
assert.match(stableGuide, /Argus Nexus|Argus v0\.8\.0 原版文档存档/);
assert.match(developmentGuide, /Argus Nexus 当前开发文档/);
for (const file of ["site/docs/guide/processes/index.md", "site/docs/dev/guide/processes/index.md", "site/llms.mdx/docs/guide/processes/content.md"]) {
  const body = await readFile(join(output, file), "utf8");
  assert.match(body, /进程页列出正在运行的进程/);
}
assert.equal(
  await readFile(join(output, "site/assets/argus.svg"), "utf8"),
  await readFile(join(repoRoot, "resources/logo.svg"), "utf8"),
  "Website branding must use the Nexus logo",
);
assert.deepEqual(
  await readFile(join(output, "site/favicon.ico")),
  await readFile(join(repoRoot, "resources/icons/icon.ico")),
  "Website favicon must use the Nexus icon",
);
const allStaticFiles = await readdir(join(output, "site"), { recursive: true });
for (const relative of allStaticFiles.filter((file) => /\.(?:html|json|txt|md|js)$/.test(file))) {
  if (/^(?:docs\/|docs-search\/|llms\.mdx\/docs\/|llms-full\.txt$)/.test(relative.replaceAll("\\", "/"))) continue;
  const body = await readFile(join(output, "site", relative), "utf8");
  assert.doesNotMatch(body, /argustask\.com|Ray-lea\/Argus|t\.me\/argustask|453803497|contact@argustask|security@argustask/i, `unrelated upstream identity leaked into ${relative}`);
}
console.log("Verified Nexus website branding, documentation, search, source labels, and release-channel isolation.");
