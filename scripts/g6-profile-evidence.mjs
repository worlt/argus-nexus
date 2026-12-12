// Export an already stopped scratch writer's profile, then clean the exact id.
import assert from "node:assert/strict";
import { isAbsolute, join, resolve } from "node:path";
import { lstatSync, readFileSync } from "node:fs";
import { cleanupTestProfile } from "./lib/owned-test.mjs";
import { prepareProfileEvidence } from "./lib/profile-evidence.mjs";
import { t } from "./lib/console-language.mjs";

const [identifier, output] = process.argv.slice(2);
assert(identifier && output, "usage: node scripts/g6-profile-evidence.mjs <identifier> <new-output-directory>");
const root = process.env.ARGUS_TEST_DATA_ROOT;
assert(root && isAbsolute(root), "explicit absolute ARGUS_TEST_DATA_ROOT required");
const beforeCleanup = prepareProfileEvidence(identifier, { environment: process.env, output });
const report = join(resolve(root), "writer-evidence.json");
const stat = lstatSync(report);
assert(stat.isFile() && !stat.isSymbolicLink() && stat.nlink === 1, "plain writer report required");
const writer = JSON.parse(readFileSync(report, "utf8"));
assert.equal(writer.identifier, identifier);
cleanupTestProfile(identifier, { beforeCleanup });
console.log(t("已导出虚构写入器证据并清理精确测试目录。", "Synthetic writer evidence exported; exact test profile cleaned."));
