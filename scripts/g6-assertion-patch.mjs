import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { assertionFiles, experimentalAssertions } from "./lib/g6-assertions.mjs";
import { t } from "./lib/console-language.mjs";

const output = process.argv[2];
if (!output) throw Error("usage: node scripts/g6-assertion-patch.mjs <new-patch-file>");
const root = resolve(import.meta.dirname, "..");
const sources = new Map(assertionFiles.map((path) => [path, readFileSync(resolve(root, path), "utf8").replaceAll("\r\n", "\n")]));
const changed = experimentalAssertions(sources);
let patch = "";
for (const [path, before] of sources) {
  const oldLines = before.trimEnd().split("\n");
  const newLines = changed.get(path).trimEnd().split("\n");
  let start = 0;
  while (oldLines[start] === newLines[start] && start < oldLines.length) start++;
  start = Math.max(0, start - 3);
  let tail = 0;
  while (oldLines[oldLines.length - tail - 1] === newLines[newLines.length - tail - 1] && tail < oldLines.length - start) tail++;
  tail = Math.max(0, tail - 3);
  const oldPart = oldLines.slice(start, oldLines.length - tail);
  const newPart = newLines.slice(start, newLines.length - tail);
  patch += "diff --git a/" + path + " b/" + path + "\n--- a/" + path + "\n+++ b/" + path + "\n";
  patch += "@@ -" + (start + 1) + "," + oldPart.length + " +" + (start + 1) + "," + newPart.length + " @@\n";
  let leading = 0;
  while (oldPart[leading] === newPart[leading] && leading < oldPart.length) leading++;
  let trailing = 0;
  while (oldPart[oldPart.length - trailing - 1] === newPart[newPart.length - trailing - 1] && trailing < oldPart.length - leading) trailing++;
  patch += oldPart.slice(0, leading).map((line) => " " + line + "\n").join("");
  patch += oldPart.slice(leading, oldPart.length - trailing).map((line) => "-" + line + "\n").join("");
  patch += newPart.slice(leading, newPart.length - trailing).map((line) => "+" + line + "\n").join("");
  patch += oldPart.slice(oldPart.length - trailing).map((line) => " " + line + "\n").join("");
}
writeFileSync(resolve(output), patch, { flag: "wx" });
console.log(t("已生成实验断言补丁；未应用，也未修改活动契约。", "Experimental assertion patch generated; not applied; active contract unchanged."));
