import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import {
  clear,
  developmentIdentifier,
  developmentProfile,
  launchIdentifier,
  prepare,
  releaseIdentifier,
} from "../dev-data.mjs";
import { readIdentityContract } from "../lib/nexus-identity.mjs";

const release = releaseIdentifier();
const contract = readIdentityContract();

function environment() {
  const base = mkdtempSync(join(tmpdir(), "argus-dev-data-"));
  return { base, APPDATA: join(base, "roaming"), LOCALAPPDATA: join(base, "local") };
}

function files(dir, names) {
  mkdirSync(dir, { recursive: true });
  for (const name of names) writeFileSync(join(dir, name), "x");
}

test("development identifier matches Rust and remains isolated by workspace", () => {
  assert.equal(developmentIdentifier("D:/Projects/Argus", release), `${release}.devbuild.2d4d646ed1c5`);
  assert.equal(developmentIdentifier("d:\\projects\\argus", release), developmentIdentifier("D:/Projects/Argus", release));
  const first = developmentIdentifier("D:/Projects/Argus", release);
  const second = developmentIdentifier("D:/Projects/Argus-worktree", release);
  assert.notEqual(first, second);
  assert.equal(launchIdentifier([]), developmentIdentifier());
  const explicitTestIdentifier = `${release}.test.a`;
  assert.equal(launchIdentifier(["--hidden", "--identifier", explicitTestIdentifier]), explicitTestIdentifier);
  assert.throws(() => launchIdentifier(["--identifier", second]));
  assert.throws(() => launchIdentifier(["--identifier", `${release}.devbuild.short`]));
});

test("development cleanup accepts only this workspace's exact profile", () => {
  const env = environment();
  const secondWorkspace = "D:/Fixtures/Argus-B";
  const secondId = developmentIdentifier(secondWorkspace, release);
  const otherProduct = release === contract.formalIdentifier
    ? contract.reservedIdentifierPrefixes[0]
    : contract.formalIdentifier;
  try {
    for (const identifier of [
      release,
      `${release}.test.fixture`,
      `${release}.devbuild.short`,
      secondId,
      otherProduct,
    ]) {
      assert.throws(() => developmentProfile(identifier, env, release));
    }
    assert.notEqual(developmentIdentifier(), secondId);
  } finally {
    rmSync(env.base, { recursive: true, force: true });
  }
});

test("two workspaces and the installed profile cannot clear one another", () => {
  const env = environment();
  const secondWorkspace = "D:/Fixtures/Argus-B";
  const firstId = developmentIdentifier();
  const secondId = developmentIdentifier(secondWorkspace, release);
  const first = developmentProfile(firstId, env, release);
  const secondHistory = join(env.LOCALAPPDATA, secondId, "history");
  const installed = join(env.LOCALAPPDATA, release, "history");
  const record = "2026-11-20.hist";
  try {
    files(first.history, [record]);
    files(secondHistory, [record]);
    files(installed, [record]);

    assert.throws(() => developmentProfile(secondId, env, release));
    clear(first, ["history"]);
    assert(!existsSync(join(first.history, record)));
    assert.ok(existsSync(join(secondHistory, record)));
    assert.ok(existsSync(join(installed, record)));

    files(first.history, [record]);
    assert.throws(() => clear({ identifier: secondId, history: secondHistory, stamp: "unknown" }, ["history"]));
    assert.ok(existsSync(join(first.history, record)));
    assert.ok(existsSync(join(secondHistory, record)));
    assert.ok(existsSync(join(installed, record)));
  } finally {
    rmSync(env.base, { recursive: true, force: true });
  }
});

test("unknown custom development history is preserved and rejected", () => {
  const env = environment();
  const identifier = developmentIdentifier();
  const settings = join(env.APPDATA, identifier, "settings.json");
  const custom = join(env.base, "custom-history");
  const sentinel = join(custom, "2026-11-20.hist");
  try {
    mkdirSync(join(env.APPDATA, identifier), { recursive: true });
    files(custom, ["2026-11-20.hist"]);
    writeFileSync(settings, JSON.stringify({ historyDir: custom }));
    assert.throws(() => developmentProfile(identifier, env, release), /custom development history/);
    assert.ok(existsSync(sentinel));
  } finally {
    rmSync(env.base, { recursive: true, force: true });
  }
});

test("a raised revision clears only its own profile files once", () => {
  const env = environment();
  const identifier = developmentIdentifier();
  const profile = developmentProfile(identifier, env);
  const days = ["2026-11-20.hist", "2026-11-20.proc", "2026-11-20.roll", "2026-11-20.idx", "2026-11-20.measure", "2026-11-12.merge-tmp"];
  const watch = ["process-watch.jsonl", "program-watch.v1.bin"];
  const kept = ["notes.txt", "2026-11-20.hist.bak", ".argus-history-maintenance.lock"];
  try {
    files(profile.history, [...days, ...watch, ...kept]);
    mkdirSync(join(profile.history, "2026-11-21.hist"));

    assert.equal(prepare(profile, { history: 1, watch: 1 }).removed.length, days.length + watch.length);
    assert.deepEqual(readdirSync(profile.history).sort(), [...kept, "2026-11-21.hist"].sort());

    files(profile.history, [...days, ...watch]);
    assert.deepEqual(prepare(profile, { history: 1, watch: 1 }), { stale: [], removed: [] });
    assert.deepEqual(prepare(profile, { history: 1, watch: 2 }).stale, ["watch"]);
    assert.ok(days.every((name) => existsSync(join(profile.history, name))));
    assert.ok(!watch.some((name) => existsSync(join(profile.history, name))));

    assert.throws(() => clear(profile, ["settings"]));
    const empty = environment();
    try {
      assert.deepEqual(clear(developmentProfile(identifier, empty, release), ["history"]), []);
    } finally {
      rmSync(empty.base, { recursive: true, force: true });
    }
  } finally {
    rmSync(env.base, { recursive: true, force: true });
  }
});
