import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve, dirname, join } from "node:path";
import { test } from "node:test";
import { activeIdentity, readIdentityContract } from "../lib/nexus-identity.mjs";
import { cleanupTestProfile, panics, testDirectories, testIdentifier } from "../lib/owned-test.mjs";

const contract = readIdentityContract();
const active = activeIdentity().identifier;

test("owned profile cleanup accepts only the active product's test identities", () => {
  const environment = { APPDATA: resolve("roaming"), LOCALAPPDATA: resolve("local") };
  const otherProduct = active === contract.formalIdentifier
    ? contract.reservedIdentifierPrefixes[0]
    : contract.formalIdentifier;
  for (const id of [
    active,
    `${active}.test`,
    `${active}.devbuild.2d4d646ed1c5`,
    `${otherProduct}.test.run-1`,
    `${active}.test.a/../b`,
    `${active}.test.a\\b`,
  ]) {
    assert.throws(() => testDirectories(id, environment));
  }
  const identifier = testIdentifier("run-1");
  assert.deepEqual(testDirectories(identifier, environment).map(dirname), Object.values(environment));
  assert.throws(() => testDirectories(identifier, {}));
  assert.throws(() => testDirectories(identifier, { APPDATA: resolve("same"), LOCALAPPDATA: resolve("same") }));
});

test("a test data root isolates both profile folders and preserves other tags and Argus data", () => {
  const own = mkdtempSync(join(tmpdir(), "argus-owned-test-root-"));
  const environment = { [contract.testDataRootEnvironmentVariable]: own };
  const firstId = testIdentifier("run-a");
  const secondId = testIdentifier("run-b");
  try {
    const first = testDirectories(firstId, environment);
    const second = testDirectories(secondId, environment);
    assert.deepEqual(first, [
      join(own, "APPDATA", firstId),
      join(own, "LOCALAPPDATA", firstId),
    ]);
    assert.deepEqual(testDirectories(firstId, environment).map(dirname), first.map(dirname));

    const original = [
      join(own, "APPDATA", "dev.argus.taskmanager"),
      join(own, "LOCALAPPDATA", "dev.argus.taskmanager"),
    ];
    for (const directory of [...first, ...second, ...original]) {
      mkdirSync(directory, { recursive: true });
      writeFileSync(join(directory, "sentinel.txt"), directory);
    }

    cleanupTestProfile(firstId, { environment });
    assert(first.every((directory) => !existsSync(directory)));
    assert(second.every((directory) => existsSync(join(directory, "sentinel.txt"))));
    assert(original.every((directory) => readFileSync(join(directory, "sentinel.txt"), "utf8") === directory));
  } finally {
    rmSync(own, { recursive: true, force: true });
  }
});

test("cleanup keeps the diagnostics logs of the removed profile", () => {
  const root = mkdtempSync(join(tmpdir(), "argus-owned-test-"));
  try {
    const environment = { APPDATA: join(root, "roaming"), LOCALAPPDATA: join(root, "local") };
    const identifier = testIdentifier("logs-1");
    const [config, data] = testDirectories(identifier, environment);
    const diagnostics = join(data, "logs", "diagnostics");
    mkdirSync(join(diagnostics, "older"), { recursive: true });
    mkdirSync(config, { recursive: true });
    writeFileSync(join(config, "settings.json"), "{}");
    writeFileSync(join(diagnostics, "argus.log"), "start\r\n12:00:01 ERROR panic at src\\frontend\\tips.rs:42\r\nnot a panicky line\r\n");
    writeFileSync(join(diagnostics, "older", "nested.log"), "nested");

    const kept = cleanupTestProfile(identifier, { logs: join(root, "out", "logs"), environment });
    assert.deepEqual(kept, [join(root, "out", "logs", "argus.log")]);
    assert(readFileSync(kept[0], "utf8").startsWith("start"));
    assert(!existsSync(join(root, "out", "logs", "older")), "only the plain files of the folder are kept");
    assert(!existsSync(config) && !existsSync(data));
    assert.deepEqual(panics(kept), ["12:00:01 ERROR panic at src\\frontend\\tips.rs:42"]);

    mkdirSync(config, { recursive: true });
    assert.deepEqual(cleanupTestProfile(identifier, { logs: join(root, "out", "none"), environment }), []);
    assert(!existsSync(join(root, "out", "none")) && !existsSync(config));
    assert.deepEqual(cleanupTestProfile(identifier, { environment }), []);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
