import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { lstatSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, parse, relative, resolve, sep } from "node:path";
import { testDirectories } from "./owned-test.mjs";

// Inspect only an explicitly supplied scratch root, never the ambient user roots.
function plainPath(path) {
  let current = parse(resolve(path)).root;
  for (const part of resolve(path).slice(current.length).split(sep).filter(Boolean)) {
    current = join(current, part);
    const stat = lstatSync(current, { throwIfNoEntry: false });
    assert(!stat?.isSymbolicLink(), "evidence paths cannot contain links");
    if (stat?.isFile()) assert.equal(stat.nlink, 1, "evidence files cannot be hard linked");
  }
}

function inside(root, path) {
  const suffix = relative(root, path);
  return suffix && suffix !== ".." && !suffix.startsWith(`..${sep}`) && !isAbsolute(suffix);
}

function snapshot(root) {
  plainPath(root);
  const files = [];
  let bytes = 0;
  function visit(path) {
    plainPath(path);
    const stat = lstatSync(path, { throwIfNoEntry: false });
    if (!stat) return;
    if (stat.isDirectory()) {
      files.push({ path: relative(root, path).replaceAll("\\", "/"), directory: true });
      assert(files.length <= 4096, "evidence entry limit exceeded");
      for (const name of readdirSync(path).sort()) visit(join(path, name));
    } else {
      assert(stat.isFile(), "only plain evidence files are supported");
      bytes += stat.size;
      assert(bytes <= 64 * 1024 * 1024 && files.length < 4096, "evidence size limit exceeded");
      const data = readFileSync(path);
      files.push({ path: relative(root, path).replaceAll("\\", "/"), bytes: data.length, sha256: createHash("sha256").update(data).digest("hex"), data });
    }
  }
  visit(root);
  return files;
}

const manifest = (files) => files.map(({ data, ...entry }) => entry);

export function prepareProfileEvidence(identifier, { environment, output, sentinels = [] }) {
  const scratch = environment?.ARGUS_TEST_DATA_ROOT;
  assert(scratch && isAbsolute(scratch), "absolute explicit ARGUS_TEST_DATA_ROOT required for evidence");
  const root = resolve(scratch);
  plainPath(root);
  assert(lstatSync(root).isDirectory(), "scratch root must already exist");
  const directories = testDirectories(identifier, environment);
  const destination = resolve(output);
  assert(destination !== root && !inside(root, destination) && !inside(destination, root), "evidence output must be outside the scratch root");
  plainPath(destination);
  assert(!lstatSync(destination, { throwIfNoEntry: false }), "evidence output already exists");
  const paths = sentinels.map((name) => {
    assert(typeof name === "string" && !isAbsolute(name), "sentinels must be relative scratch paths");
    const path = resolve(root, name);
    assert(inside(root, path), "sentinel escaped scratch root");
    for (const own of directories) assert(path !== own && !inside(own, path) && !inside(path, own), "sentinel overlaps the owned profile");
    plainPath(path);
    assert(lstatSync(path, { throwIfNoEntry: false }), "sentinel must exist before launch");
    return path;
  });
  const before = paths.map((path) => manifest(snapshot(path)));
  mkdirSync(destination, { recursive: true });
  writeFileSync(join(destination, "before.json"), JSON.stringify({ identifier, sentinels, before }, null, 2), { flag: "wx" });
  return ({ identifier: actual, directories: actualDirectories }) => {
    assert.equal(actual, identifier);
    assert.deepEqual(actualDirectories, directories);
    plainPath(destination);
    const after = paths.map((path) => manifest(snapshot(path)));
    const profiles = directories.map(snapshot);
    const unchanged = JSON.stringify(before) === JSON.stringify(after);
    for (const [index, files] of profiles.entries()) {
      for (const entry of files) {
        if (!entry.data) continue;
        const target = join(destination, String(index), entry.path);
        assert(inside(destination, target));
        plainPath(target);
        mkdirSync(dirname(target), { recursive: true });
        writeFileSync(target, entry.data, { flag: "wx" });
      }
    }
    writeFileSync(join(destination, "before-cleanup.json"), JSON.stringify({ identifier, directories, sentinels, before, after, unchanged, profiles: profiles.map(manifest), scope: "scratch profiles only; no real installation protection claim" }, null, 2), { flag: "wx" });
    assert(unchanged, "scratch sentinel changed; profiles preserved");
  };
}
