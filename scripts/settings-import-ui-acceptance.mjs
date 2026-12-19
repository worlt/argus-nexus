import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { t } from "./lib/console-language.mjs";

const root = resolve(import.meta.dirname, "..");
process.chdir(root);
const source = join(process.env.APPDATA ?? "", "dev.argus.taskmanager");
const sourceFiles = ["settings.json", "preferences.json"].map((name) => join(source, name));
for (const path of sourceFiles) assert(existsSync(path), `real Argus import source is missing: ${path}`);

const digest = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");
const before = Object.fromEntries(sourceFiles.map((path) => [path.split(/[\\/]/).at(-1), digest(path)]));
const label = `real-argus-import-ui-${process.pid}`;
const scratch = resolve("target/native-validation", `import-ui-data-${process.pid}`);
const stepFile = resolve("target/native-validation", `import-ui-steps-${process.pid}.json`);
assert(!existsSync(scratch) && !existsSync(stepFile), "refusing to reuse an existing acceptance path");
mkdirSync(dirname(scratch), { recursive: true });
mkdirSync(scratch, { recursive: false });

const plan = {
  about: "Imports real Argus settings and preferences through the UI into an isolated Nexus test profile, then uses the UI undo action. The source files are checked for unchanged SHA-256 hashes.",
  run: { live: true, env: { ARGUS_TEST_IMPORT_MUTATIONS: "1" } },
  window: [1000, 820],
  steps: [
    { control: { dialog: "settingsImport", args: { sourceDir: source } }, wait: 1600, inspect: "layout", label: "import-dialog", expect: { "dialog.kind": "settingsImport", "dialog.ready": true } },
    { control: { clickAnchor: "import-preview" }, wait: 2500, inspect: "layout", label: "preview", expect: { "dialog.kind": "settingsImport", "dialog.settingsImportPreviewReady": true, "dialog.hasError": false }, expectNot: { "dialog.settingsImportPreferencesSelectedCount": 0 }, capture: "preview" },
    { probe: "size 1000 1000", wait: 500, inspect: "layout", label: "resized", capture: "preview-tall" },
    { control: { clickAnchor: "clear-import-toasts" }, wait: 300 },
    { control: { clickAnchor: "import-commit" }, wait: 2500, inspect: "layout", label: "committed", expect: { "dialog.settingsImportPreferencesCommitted": true, "dialog.settingsImportPreferencesUndone": false }, expectNot: { "dialog.settingsImportPreferencesAppliedCount": 0 }, capture: "committed" },
    { control: { reveal: "import-undo-preferences" } },
    { control: { clickAnchor: "clear-import-toasts" }, wait: 300 },
    { control: { clickAnchor: "import-undo-preferences" }, wait: 2500, inspect: "layout", label: "undone", expect: { "dialog.settingsImportPreferencesCommitted": true, "dialog.settingsImportPreferencesUndone": true }, capture: "undone" },
  ],
};

writeFileSync(stepFile, JSON.stringify(plan, null, 2));
let status = 1;
try {
  const result = spawnSync(process.execPath, ["scripts/ui-shots.mjs", label, stepFile, "--language", "en-US"], {
    cwd: root,
    env: { ...process.env, ARGUS_TEST_DATA_ROOT: scratch },
    encoding: "utf8",
    windowsHide: true,
    stdio: "inherit",
  });
  status = result.status ?? 1;
} finally {
  const after = Object.fromEntries(sourceFiles.map((path) => [path.split(/[\\/]/).at(-1), digest(path)]));
  const unchanged = JSON.stringify(after) === JSON.stringify(before);
  const evidence = resolve("target/native-validation", label, "import-ui-acceptance.json");
  writeFileSync(evidence, JSON.stringify({ identifier: `dev.worlt.argusnexus.test.${label}`, sourceHashesBefore: before, sourceHashesAfter: after, sourceUnchanged: unchanged }, null, 2));
  assert(unchanged, "real Argus source files changed during isolated UI import validation");
  rmSync(stepFile, { force: true });
  // ui-shots removes both test-identity profiles. Remove only this newly
  // created root when it is empty. Retain unexpected contents for inspection.
  const { readdirSync } = await import("node:fs");
  if (existsSync(scratch)) {
    for (const entry of readdirSync(scratch, { withFileTypes: true })) {
      const path = join(scratch, entry.name);
      if (entry.isDirectory() && !entry.isSymbolicLink() && readdirSync(path).length === 0) {
        rmSync(path, { recursive: true, force: true });
      }
    }
    if (readdirSync(scratch).length === 0) rmSync(scratch, { recursive: true, force: true });
  }
}
assert.equal(status, 0, "isolated import UI run failed; see results.json under target/native-validation");
console.log(t("Argus 来源文件哈希前后相同，UI 提交与撤销流程通过。", "Argus source hashes are unchanged; UI commit and undo passed."));
