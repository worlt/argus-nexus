import assert from "node:assert/strict";
import { copyFileSync, lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import {
  isActiveTestIdentifier,
  testIdentifier as deriveTestIdentifier,
  readIdentityContract,
} from "./nexus-identity.mjs";

const workspace = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

export function testIdentifier(tag) {
  return deriveTestIdentifier(tag, workspace);
}

function assertNoSymbolicComponents(base, target) {
  const root = resolve(base);
  const destination = resolve(target);
  const suffix = relative(root, destination);
  assert(suffix && suffix !== ".." && !suffix.startsWith(`..${sep}`), "test path escaped its data root");
  const rootStat = lstatSync(root, { throwIfNoEntry: false });
  assert(!rootStat?.isSymbolicLink(), "test data root cannot be a link");
  let current = root;
  for (const component of suffix.split(sep)) {
    current = join(current, component);
    const stat = lstatSync(current, { throwIfNoEntry: false });
    assert(!stat?.isSymbolicLink(), "test profile path cannot contain links");
  }
}

function canonicalPath(path) {
  try {
    return realpathSync.native(path).replaceAll("\\", "/").toLowerCase();
  } catch {
    return resolve(path).replaceAll("\\", "/").toLowerCase();
  }
}

function pathsOverlap(left, right) {
  const a = canonicalPath(left).replace(/\/+$/, "");
  const b = canonicalPath(right).replace(/\/+$/, "");
  return a === b || a.startsWith(`${b}/`) || b.startsWith(`${a}/`);
}

// Only direct children of the two application-data roots, with a test identity.
// With ARGUS_TEST_DATA_ROOT set, a test instance keeps them under that folder
// instead (`<root>\APPDATA\<identifier>`, `<root>\LOCALAPPDATA\<identifier>`):
// the instance reads the same variable, so it is passed on to the child.
export function testDirectories(identifier, environment = process.env) {
  assert(isActiveTestIdentifier(identifier, workspace), "test identifier for the active product required");
  const contract = readIdentityContract(workspace);
  const own = environment[contract.testDataRootEnvironmentVariable];
  const directories = [contract.testDataDirectories.roaming, contract.testDataDirectories.local].map((key) => {
    assert(own || environment[key], `${key} required`);
    const root = own ? resolve(own, key) : resolve(environment[key]);
    const path = resolve(root, identifier);
    assert.equal(dirname(path), root);
    assertNoSymbolicComponents(root, path);
    return path;
  });
  assert(!pathsOverlap(directories[0], directories[1]), "test profile directories must be isolated");
  return directories;
}

/**
 * Removes the folders of a test identity. With `logs`, the instance's
 * diagnostics logs are copied into that folder first and their paths
 * returned: a test instance that panics aborts, and the place of the panic is
 * written nowhere else.
 */
export function cleanupTestProfile(identifier, { logs, beforeCleanup, environment = process.env } = {}) {
  const directories = testDirectories(identifier, environment);
  // Synchronous export: a failure must preserve the profile for diagnosis.
  if (beforeCleanup) {
    const result = beforeCleanup({ identifier, directories: [...directories] });
    assert(!result || typeof result.then !== "function", "beforeCleanup must be synchronous");
  }
  let kept = [];
  if (logs) {
    const diagnostics = join(directories[1], "logs", "diagnostics");
    assertNoSymbolicComponents(directories[1], diagnostics);
    kept = keepLogs(diagnostics, logs);
  }
  for (const path of directories) {
    assertNoSymbolicComponents(dirname(path), path);
    rmSync(path, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  }
  return kept;
}

// The plain files of the diagnostics folder; nothing below it and no links.
function keepLogs(from, to) {
  let entries;
  try {
    entries = readdirSync(from, { withFileTypes: true });
  } catch {
    return [];
  }
  const kept = [];
  for (const entry of entries) {
    if (!entry.isFile()) continue;
    mkdirSync(to, { recursive: true });
    const path = join(to, entry.name);
    copyFileSync(join(from, entry.name), path);
    kept.push(path);
  }
  return kept;
}

/** The lines of kept logs that record a panic, for the failure message of a run. */
export function panics(logs) {
  return logs.flatMap((path) =>
    readFileSync(path, "utf8")
      .split(/\r?\n/)
      .filter((line) => /\bpanic\b/.test(line))
      .map((line) => line.trim()),
  );
}
