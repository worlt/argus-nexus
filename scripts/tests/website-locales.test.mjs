import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import { choiceKeys, languages, localized, languageOfPath, notesLanguage, offeredLanguage, offerMark, offerMarkKey, offers, preferredLanguage } from "../../website/src/lib/languages.ts";
import { translateValue } from "../../website/src/lib/translate.ts";
import { labelTables, translateHtml } from "../../website/scripts/translate-html.mjs";
import { prepareReplicaCatalogs } from "../../website/scripts/locales.mjs";
import { releaseNotes, upstreamReleaseSections } from "../../website/scripts/content.mjs";
import { textErrors } from "../lib/locale-validation.mjs";

test("website routes round-trip and missing release notes fall back to a source language", () => {
  for (const { id, name } of languages) {
    assert.equal(languageOfPath(localized(id, "/download/")), id);
    assert.ok(name.length > 2 && !/^[A-Z]{2,3}$/.test(name));
    assert.equal(notesLanguage(id), ["zh", "zh-TW"].includes(id) ? "zh" : "en");
  }
  assert.equal(languageOfPath("/docs/dev/"), "zh");
});
test("upstream release bodies retain separate Chinese and English notes", () => {
  const sections = upstreamReleaseSections("**简体中文** · **English**\n\n## 简体中文\n\n### 修复\n\n- **问题修复**：中文说明。\n\n## English\n\n### Fixes\n\n- **Bug fix**: English details.\n\n## 下载文件说明\n\nNot part of the notes.");
  assert.match(sections.zh, /中文说明/);
  assert.doesNotMatch(sections.zh, /English details|下载文件说明/);
  assert.match(sections.en, /English details/);
  assert.doesNotMatch(sections.en, /Not part of the notes/);
  const note = releaseNotes("## [0.9.1](https://github.com/Ray-lea/Argus/compare/v0.9.0...v0.9.1) - 2026-12-17\n\n" + sections.zh, "v0.9.1", "https://github.com/Ray-lea/Argus")[0];
  assert.equal(note.version, "0.9.1");
  assert.match(note.groups[0].items[0].html, /中文说明/);
});
test("the demo's system choice follows the first supported browser language", () => {
  assert.equal(preferredLanguage(["it-IT", "de-AT", "en-US"]), "de");
  assert.equal(preferredLanguage(["zh-Hant-CN"]), "zh-TW");
  assert.equal(preferredLanguage(["zh-Hans-TW"]), "zh");
  assert.equal(preferredLanguage(["zh-HK"]), "zh-TW");
  assert.equal(preferredLanguage(["zh-CN-x-hant"]), "zh");
  assert.equal(preferredLanguage(["ja-JP"]), "ja");
  assert.equal(preferredLanguage(["ko-KR"]), "ko");
  assert.equal(preferredLanguage(["pt-BR"]), "en");
});
test("a page offers the visitor's language until one is chosen or the offer is closed", () => {
  assert.equal(offeredLanguage("zh", null, null, ["en-US", "zh-CN"]), "en");
  assert.equal(offeredLanguage("zh", null, null, ["zh-CN", "en-US"]), null);
  assert.equal(offeredLanguage("zh-TW", null, null, ["zh-CN"]), "zh");
  assert.equal(offeredLanguage("zh", null, null, []), null);
  // A choice outranks the browser; an unknown stored value does not count as one.
  assert.equal(offeredLanguage("en", "ja", null, ["en-US"]), "ja");
  assert.equal(offeredLanguage("ja", "ja", null, ["en-US"]), null);
  assert.equal(offeredLanguage("zh", "xx", null, ["de-DE"]), "de");
  // A closed offer is not made again; another language still is.
  assert.equal(offeredLanguage("zh", null, "en", ["en-US"]), null);
  assert.equal(offeredLanguage("zh", "fr", "en", ["en-US"]), "fr");
  for (const { id } of languages) assert.ok(Object.values(offers[id]).every(text => text.trim()), id);
});
test("the mark made before the first frame names the language the page will offer", () => {
  const browsers = [[], ["en-US", "zh-CN"], ["zh-CN", "en-US"], ["zh-Hant-CN"], ["zh-Hans-TW"], ["zh-HK"], ["zh-CN-x-hant"], ["it-IT", "de-AT", "en-US"], ["pt-BR"], [" Ko_kr "]];
  for (const { id: page } of languages)
    for (const chosen of [null, "ja", "xx", "zh-TW", "en"])
      for (const dismissed of [null, "en", "zh-TW"])
        for (const tags of browsers) {
          const dataset = {};
          const localStorage = { getItem: key => ({ [choiceKeys.chosen]: chosen, [choiceKeys.dismissed]: dismissed })[key] ?? null };
          new Function("localStorage", "navigator", "document", offerMark(page))(localStorage, { languages: tags }, { documentElement: { dataset } });
          assert.equal(dataset[offerMarkKey] ?? null, offeredLanguage(page, chosen, dismissed, tags), JSON.stringify({ page, chosen, dismissed, tags }));
        }
});
test("page copy translates nested values and formatter results without changing links", () => {
  const source = { label: "Ready", rows: ["Ready", "/en/download/"], show: value => `Count: ${value}` };
  const translated = translateValue({ Ready: "完成", "Count: {number}": "數量：{number}" }, source);
  assert.equal(translated.label, "完成");
  assert.deepEqual(translated.rows, ["完成", "/en/download/"]);
  assert.equal(translated.show(21), "數量：21");
  assert.equal(source.label, "Ready");
});
test("policy translations retain URLs and literal code while escaping translated HTML", () => {
  const html = '<p>Read <a href="/docs/?mode=1">the guide</a> and <code>--hidden</code>.</p>';
  const translated = translateHtml(html, { "the guide": "指南", "Read {link0} and {code0}.": "<script> {code0} 與 {link0}", "--hidden": "must stay literal" });
  assert.ok(translated.includes('href="/docs/?mode=1"'));
  assert.ok(translated.includes("<code>--hidden</code>"));
  assert.ok(translated.includes("&lt;script&gt;"));
  assert.ok(!translated.includes("must stay literal"));
  assert.throws(() => translateHtml(html, { "the guide": "指南", "Read {link0} and {code0}.": "{link0}" }), /placeholders/);
});
test("narrow policy tables retain the translated column labels", () => {
  const result = labelTables('<table><thead><tr><th>功能</th><th>控制方式</th></tr></thead><tbody><tr><td>更新</td><td><a href="/docs/">說明</a></td></tr></tbody></table>');
  assert.ok(result.includes('data-label="功能"'));
  assert.ok(result.includes('data-label="控制方式"'));
  assert.ok(result.includes('<a href="/docs/">說明</a>'));
});
test("all site catalogs have matching keys, placeholders and protected identifiers", async () => {
  let expected;
  for (const { id } of languages.filter(item => !["zh", "en"].includes(item.id))) {
    const catalog = JSON.parse(await readFile(new URL(`../../website/src/locales/${id}.json`, import.meta.url), "utf8"));
    expected ??= Object.keys(catalog).sort();
    assert.deepEqual(Object.keys(catalog).sort(), expected, id);
    const holes = value => [...new Set([...value.matchAll(/\{(\w+)\}/g)].map(match => match[1]))].sort();
    for (const [source, value] of Object.entries(catalog)) {
      assert.deepEqual(holes(value), holes(source), `${id}: ${source}`);
      assert.deepEqual(textErrors(source, value), [], `${id}: ${source}`);
    }
  }
});

test("site catalogs contain no replacement-question-mark or damaged MB words", async () => {
  for (const { id } of languages.filter(item => !["zh", "en"].includes(item.id))) {
    const catalog = JSON.parse(await readFile(new URL(`../../website/src/locales/${id}.json`, import.meta.url), "utf8"));
    for (const [key, value] of Object.entries(catalog)) {
      if (typeof value !== "string") continue;
      assert.doesNotMatch(value, /\?{2,}|[A-Za-z]\?[A-Za-z]|\bMB[a-z]/, `${id}: ${key}`);
    }
  }
});

test("site locale JSON does not repeat translation keys", async () => {
  for (const { id } of languages.filter(item => !["zh", "en"].includes(item.id))) {
    const source = await readFile(new URL(`../../website/src/locales/${id}.json`, import.meta.url), "utf8");
    const keys = new Set();
    for (const match of source.matchAll(/^\s*"((?:[^"\\]|\\.)*)"\s*:/gm)) {
      const key = JSON.parse(`"${match[1]}"`);
      assert.ok(!keys.has(key), `${id} repeats ${key}`);
      keys.add(key);
    }
  }
});

test("new curve comparison copy is translated in every non-English site catalog", async () => {
  const keys = [
    "Documentation (Simplified Chinese)",
    "Median time from the mouse click until the window shows the target content.",
    "The same sample load is drawn two ways: Argus Nexus moves the curve at the display's refresh rate, Task Manager jumps once per update.",
  ];
  for (const { id } of languages.filter(item => !["zh", "en"].includes(item.id))) {
    const catalog = JSON.parse(await readFile(new URL(`../../website/src/locales/${id}.json`, import.meta.url), "utf8"));
    for (const key of keys) {
      assert.ok(catalog[key], `${id} is missing ${key}`);
      assert.notEqual(catalog[key], key, `${id} falls back to English for ${key}`);
    }
  }
});

test("demo dictionaries cover each language without untranslated fallbacks", async () => {
  const result = await prepareReplicaCatalogs();
  assert.deepEqual(result.missing, []);
  const base = result.dictionaries.en;
  for (const { id } of languages.filter(item => item.id !== "zh")) {
    assert.deepEqual(Object.keys(result.dictionaries[id].exact).sort(), Object.keys(base.exact).sort());
    assert.deepEqual(result.dictionaries[id].patterns.map(row => row[0]), base.patterns.map(row => row[0]));
  }
  for (const { id } of languages) {
    const dictionary = result.dictionaries[id];
    const strings = [
      ...Object.values(dictionary.exact),
      ...dictionary.patterns.map(([, value]) => value),
      ...Object.values(dictionary.plurals ?? {}).flatMap(forms => Object.values(forms)),
    ];
    assert.ok(strings.every(value => !value.includes("{product}")), `${id} demo dictionary has an unresolved product placeholder`);
    if (id !== "zh") {
      assert.ok(dictionary.exact["极轻量后台模式"], `${id} demo dictionary lacks the ultra-lightweight setting title`);
      assert.ok(dictionary.exact["关闭窗口后仅按已开启的组件保活，跳过进程明细采样，启用低功耗调度并回收内存"], `${id} demo dictionary lacks the ultra-lightweight setting description`);
    }
  }
  assert.equal(result.dictionaries.en.exact["极轻量后台模式"], "Ultra-lightweight background mode");
  // The history page joins dates, times and spans and names months as the application does.
  for (const { id, tag } of languages) {
    const format = JSON.parse(await readFile(new URL(`../../locales/${tag}/format.json`, import.meta.url), "utf8"));
    assert.deepEqual(result.dictionaries[id].joins, { dateTime: format.dateTime, "range.times": format.range.times, "range.dates": format.range.dates }, id);
    assert.deepEqual(result.dictionaries[id].months, format.monthNames.split(/\s+/), id);
  }
});
