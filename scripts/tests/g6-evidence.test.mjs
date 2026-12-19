import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, linkSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { readIdentityContract } from "../lib/nexus-identity.mjs";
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

test("active identity contract is Nexus and distribution capability is configured", () => {
  const contract = readIdentityContract();
  assert.equal(contract.activeIdentitySource, "nexus");
  assert.equal(contract.formalIdentifier, "dev.worlt.argusnexus");
  assert(readFileSync("crates/argus-app/src/config.rs", "utf8").includes("Distribution::Configured"));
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
      const probe = spawnSync(
        "powershell.exe",
        [
          "-NoProfile",
          "-NonInteractive",
          "-Command",
          "$ErrorActionPreference = 'Stop'; try { $fs = [System.IO.File]::Open($env:ARGUS_LOCK_TARGET, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite); $fs.Dispose(); exit 1 } catch { exit 0 }",
        ],
        { encoding: "utf8", env: { ...process.env, ARGUS_LOCK_TARGET: file }, windowsHide: true },
      );
      assert.equal(probe.status, 0, `exclusive lock probe failed: ${probe.stderr}`);
    } finally {
      await lock.release();
    }
    assert.equal(readFileSync(file, "utf8"), '{"updateCheck":false}');
  } finally {
    rmSync(parent, { recursive: true, force: true });
  }
});
