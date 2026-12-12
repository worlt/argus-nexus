import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, linkSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { assertionFiles, experimentalAssertions } from "../lib/g6-assertions.mjs";
import { cleanupTestProfile, testDirectories, testIdentifier } from "../lib/owned-test.mjs";
import { prepareProfileEvidence } from "../lib/profile-evidence.mjs";
import { acquireSettingsLock } from "../lib/settings-lock.mjs";

function scratch(run) {
  const parent = mkdtempSync(join(tmpdir(), "g6-evidence-"));
  const root = join(parent, "root");
  mkdirSync(root);
  try { run({ parent, root, environment: { ARGUS_TEST_DATA_ROOT: root } }); }
  finally { rmSync(parent, { recursive: true, force: true }); }
}

test("G6 patch is reviewable and applicable without changing the checkout", () => {
  const sources = new Map(assertionFiles.map((file) => [file, readFileSync(file, "utf8").replaceAll("\r\n", "\n")]));
  const after = experimentalAssertions(sources);
  for (const [file, before] of sources) {
    assert.notEqual(after.get(file), before);
    assert.equal(readFileSync(file, "utf8").replaceAll("\r\n", "\n"), before);
  }
  assert(after.get(assertionFiles[0]).includes("Distribution::Unconfigured"));
  assert(after.get(assertionFiles[0]).includes("active_metadata_and_runtime_wrappers_match_shared_fixture"));
  assert(after.get(assertionFiles[4]).includes("fn upstream_fields_remain_from_manifest()"));
  assert(after.get(assertionFiles[5]).includes("Argus Nexus$/u"));
  assert(after.get(assertionFiles[6]).includes("assert!(!missing.hotkey_enabled);"));
  assert(after.get(assertionFiles[6]).includes("assert!(!store.get().hotkey_enabled);"));
  assert(after.get(assertionFiles[6]).includes("for enabled in [false, true]"));
  assert(after.get(assertionFiles[7]).includes('super::init_updates("dev.worlt.argusnexus.test.update-gate", false)'));
  assert(after.get(assertionFiles[8]).includes("let embedded = TrustedKeys::embedded();"));
  assert(after.get(assertionFiles[9]).includes('assert!(file_name("9.9.9").is_none());'));
  assert.throws(() => experimentalAssertions(new Map(sources).set(assertionFiles[0], "changed")));
  scratch(({ parent }) => {
    const patch = join(parent, "assertions.patch");
    const generated = spawnSync(process.execPath, ["scripts/g6-assertion-patch.mjs", patch], { encoding: "utf8", env: { ...process.env, ARGUS_LOCALE: "en-US" } });
    assert.equal(generated.status, 0, generated.stderr);
    const checked = spawnSync("git", ["apply", "--check", patch], { encoding: "utf8" });
    assert.equal(checked.status, 0, checked.stderr);
    const text = readFileSync(patch, "utf8");
    assert(!text.includes("diff --git a/resources/"));
  });
});

test("evidence exports profile bytes, owner and hashes before exact cleanup", () => scratch(({ parent, root, environment }) => {
  const identifier = testIdentifier("g6-export");
  const directories = testDirectories(identifier, environment);
  const sentinel = join(root, "APPDATA", "contoso-original", "sentinel");
  mkdirSync(join(root, "APPDATA", "contoso-original"), { recursive: true });
  writeFileSync(sentinel, "fictional");
  const output = join(parent, "evidence");
  const beforeCleanup = prepareProfileEvidence(identifier, { environment, output, sentinels: ["APPDATA/contoso-original"] });
  for (const dir of directories) mkdirSync(dir, { recursive: true });
  writeFileSync(join(directories[0], "settings.json"), "{}");
  mkdirSync(join(directories[1], "history"));
  writeFileSync(join(directories[1], "history", ".argus-nexus-owner.json"), '{"fixture":true}');
  cleanupTestProfile(identifier, { environment, beforeCleanup });
  assert(directories.every((dir) => !existsSync(dir)));
  assert.equal(readFileSync(join(output, "0", "settings.json"), "utf8"), "{}");
  const record = JSON.parse(readFileSync(join(output, "before-cleanup.json"), "utf8"));
  assert(record.unchanged);
  assert(record.profiles[1].some((entry) => entry.path === "history/.argus-nexus-owner.json" && entry.sha256));
  assert.equal(readFileSync(sentinel, "utf8"), "fictional");
}));

test("sentinel changes and exporter failures preserve profiles", () => scratch(({ parent, root, environment }) => {
  const identifier = testIdentifier("g6-preserve");
  const directories = testDirectories(identifier, environment);
  writeFileSync(join(root, "sentinel"), "before");
  const beforeCleanup = prepareProfileEvidence(identifier, { environment, output: join(parent, "out"), sentinels: ["sentinel"] });
  for (const dir of directories) mkdirSync(dir, { recursive: true });
  writeFileSync(join(root, "sentinel"), "after");
  assert.throws(() => cleanupTestProfile(identifier, { environment, beforeCleanup }), /sentinel changed/);
  assert(directories.every(existsSync));
  assert.throws(() => cleanupTestProfile(identifier, { environment, beforeCleanup: () => { throw Error("export failed"); } }), /export failed/);
  assert.throws(() => cleanupTestProfile(identifier, { environment, beforeCleanup: () => Promise.resolve() }), /synchronous/);
  assert(directories.every(existsSync));
}));

test("writer export command retains its scope report and cleans only the stopped scratch profile", () => scratch(({ parent, root, environment }) => {
  const identifier = testIdentifier("g6-writer");
  const directories = testDirectories(identifier, environment);
  for (const dir of directories) mkdirSync(dir, { recursive: true });
  writeFileSync(join(directories[0], "settings.json"), "{}");
  writeFileSync(join(root, "writer-evidence.json"), JSON.stringify({ identifier }));
  const output = join(parent, "export");
  const result = spawnSync(process.execPath, ["scripts/g6-profile-evidence.mjs", identifier, output], { encoding: "utf8", env: { ...process.env, ...environment, ARGUS_LOCALE: "en-US" } });
  assert.equal(result.status, 0, result.stderr);
  assert(directories.every((dir) => !existsSync(dir)));
  assert(existsSync(join(root, "writer-evidence.json")));
  assert(existsSync(join(output, "before-cleanup.json")));
}));

test("evidence rejects ambient roots, escapes, overlap and linked profiles", () => scratch(({ parent, root, environment }) => {
  const identifier = testIdentifier("g6-boundaries");
  const output = join(parent, "out");
  assert.throws(() => prepareProfileEvidence(identifier, { environment: {}, output }));
  assert.throws(() => prepareProfileEvidence(identifier, { environment: { ARGUS_TEST_DATA_ROOT: "relative" }, output }));
  assert.throws(() => prepareProfileEvidence(identifier, { environment, output: join(root, "out") }));
  assert.throws(() => prepareProfileEvidence(identifier, { environment, output, sentinels: ["../external"] }));
  const directories = testDirectories(identifier, environment);
  for (const dir of directories) mkdirSync(dir, { recursive: true });
  assert.throws(() => prepareProfileEvidence(identifier, { environment, output, sentinels: ["APPDATA"] }));
  const beforeCleanup = prepareProfileEvidence(identifier, { environment, output });
  writeFileSync(join(parent, "external"), "keep");
  linkSync(join(parent, "external"), join(directories[0], "linked"));
  assert.throws(() => cleanupTestProfile(identifier, { environment, beforeCleanup }), /hard linked/);
  assert(directories.every(existsSync));
  rmSync(join(directories[0], "linked"));
  symlinkSync(parent, join(directories[0], "junction"), "junction");
  assert.throws(() => cleanupTestProfile(identifier, { environment, beforeCleanup }), /links/);
  rmSync(join(directories[0], "junction"));
  assert.equal(readFileSync(join(parent, "external"), "utf8"), "keep");
}));

test("settings lock holds only owned scratch settings.json exclusively and releases cleanly", async () => {
  const parent = mkdtempSync(join(tmpdir(), "g6-settings-lock-"));
  const root = join(parent, "root");
  mkdirSync(root);
  const environment = { ARGUS_TEST_DATA_ROOT: root };
  try {
    const identifier = testIdentifier("g6-lock");
    const [config] = testDirectories(identifier, environment);
    mkdirSync(config, { recursive: true });
    const file = join(config, "settings.json");
    writeFileSync(file, '{"updateCheck":false}');
    await assert.rejects(() => acquireSettingsLock(identifier, { environment: {} }), /ARGUS_TEST_DATA_ROOT/);
    await assert.rejects(() => acquireSettingsLock(identifier, { environment: { ARGUS_TEST_DATA_ROOT: "relative" } }), /ARGUS_TEST_DATA_ROOT/);
    const lock = await acquireSettingsLock(identifier, { environment });
    try {
      assert.throws(() => readFileSync(file, "utf8"), /EBUSY/);
    } finally {
      await lock.release();
    }
    assert.equal(readFileSync(file, "utf8"), '{"updateCheck":false}');
  } finally {
    rmSync(parent, { recursive: true, force: true });
  }
});
