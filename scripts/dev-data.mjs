// Development profiles only. A data format or protocol changes its version number at
// most once between releases; a later incompatible change in the same cycle keeps the
// number, and the files development builds wrote before it are removed here, never by
// the application. Raise the kind's revision in dev-data.json in the same commit: the
// development launcher clears that kind before it starts the next build.
//
//   node scripts/dev-data.mjs                   apply dev-data.json to this checkout's profile
//   node scripts/dev-data.mjs clear <kind>...   clear these kinds now (Argus must not be running)
//   --identifier <id>                           this checkout's exact development profile
import assert from "node:assert/strict";
import { lstatSync, mkdirSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { t } from "./lib/console-language.mjs";
import {
  activeIdentity,
  developmentIdentifier as deriveDevelopmentIdentifier,
  isActiveTestIdentifier,
} from "./lib/nexus-identity.mjs";

const workspace = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const STAMP = "dev-data.json";
const ownedProfiles = new WeakMap();

// The files each kind owns, all direct children of the history folder.
export const KINDS = {
  history: /^\d{4}-\d{2}-\d{2}\.(?:hist|proc|roll|idx|measure|merge-tmp)$/,
  watch: /^(?:process-watch\.jsonl|program-watch\.v\d+\.bin)$/,
};

export function releaseIdentifier(root = workspace) {
  return activeIdentity(root).identifier;
}

// Mirrors argus_app::config::development_identifier for the checkout's src-gpui.
export function developmentIdentifier(root = workspace, release = releaseIdentifier(root)) {
  return deriveDevelopmentIdentifier(root, release);
}

// The profile a launch with these arguments runs under.
export function launchIdentifier(args, root = workspace) {
  const at = args.indexOf("--identifier");
  const identifier = at >= 0 && args[at + 1] ? args[at + 1] : developmentIdentifier(root);
  assert(
    identifier === developmentIdentifier(root) || isActiveTestIdentifier(identifier, root),
    "launcher identifier must belong to this workspace or its active product test profile",
  );
  return identifier;
}

function assertNoSymbolicComponents(base, target) {
  const root = resolve(base);
  const destination = resolve(target);
  const suffix = relative(root, destination);
  assert(suffix && suffix !== ".." && !suffix.startsWith(`..${sep}`) && !isAbsolute(suffix), "path escaped its profile root");
  let current = root;
  for (const component of suffix.split(sep)) {
    current = join(current, component);
    const stat = lstatSync(current, { throwIfNoEntry: false });
    assert(!stat?.isSymbolicLink(), `profile paths cannot contain links: ${current}`);
  }
}

function historyDirectory(identifier, environment) {
  const fallback = join(environment.LOCALAPPDATA, identifier, "history");
  const settings = join(environment.APPDATA, identifier, "settings.json");
  assertNoSymbolicComponents(environment.APPDATA, settings);
  let data;
  try {
    data = JSON.parse(readFileSync(settings, "utf8"));
  } catch (error) {
    if (error.code === "ENOENT") return fallback;
    throw error;
  }
  const configured = data?.historyDir;
  if (configured == null) return fallback;
  assert(typeof configured === "string" && isAbsolute(configured), `invalid history directory for ${identifier}`);
  return resolve(configured);
}

function sameDirectory(a, b) {
  const real = (path) => {
    try {
      return realpathSync.native(path);
    } catch {
      return resolve(path);
    }
  };
  return real(a).toLowerCase() === real(b).toLowerCase();
}

// A development build's history folder and the record of the revisions cleared there.
function resolveDevelopmentProfile(identifier, environment, release) {
  assert(environment.APPDATA && environment.LOCALAPPDATA, "APPDATA and LOCALAPPDATA required");
  assert(isAbsolute(environment.APPDATA) && isAbsolute(environment.LOCALAPPDATA), "application data roots must be absolute");
  assert.equal(release, releaseIdentifier(), "development cleanup must use the active product identity");
  const expected = developmentIdentifier(workspace, release);
  assert.equal(identifier, expected, `development cleanup is limited to this workspace: ${expected}`);
  const history = historyDirectory(identifier, environment);
  const expectedHistory = join(environment.LOCALAPPDATA, identifier, "history");
  assert(sameDirectory(history, expectedHistory), `custom development history is not eligible for cleanup: ${history}`);
  assertNoSymbolicComponents(environment.LOCALAPPDATA, expectedHistory);
  // The installed application's records are never a development build's to clear.
  for (const dir of [join(environment.LOCALAPPDATA, release, "history"), historyDirectory(release, environment)])
    assert(!sameDirectory(dir, history), `history folder shared with the installed application: ${history}`);
  return { identifier, history, stamp: join(environment.LOCALAPPDATA, identifier, STAMP) };
}

export function developmentProfile(identifier, environment = process.env, release = releaseIdentifier()) {
  const profile = Object.freeze(resolveDevelopmentProfile(identifier, environment, release));
  ownedProfiles.set(profile, { environment, release });
  return profile;
}

function validateProfile(profile) {
  const ownership = ownedProfiles.get(profile);
  assert(ownership, "development profile must be created by developmentProfile");
  const current = resolveDevelopmentProfile(
    profile.identifier,
    ownership.environment,
    ownership.release,
  );
  assert.equal(profile.history, current.history, "development history path changed");
  assert.equal(profile.stamp, current.stamp, "development revision path changed");
  const stampStat = lstatSync(profile.stamp, { throwIfNoEntry: false });
  assert(!stampStat?.isSymbolicLink(), "development revision file cannot be a link");
  assert(!stampStat || stampStat.isFile(), "development revision path must be a file");
}

export function readRevisions(path = join(workspace, "scripts", "dev-data.json")) {
  const revisions = JSON.parse(readFileSync(path, "utf8"));
  for (const [kind, revision] of Object.entries(revisions))
    assert(Object.hasOwn(KINDS, kind) && Number.isSafeInteger(revision), `invalid revision: ${kind}`);
  return revisions;
}

// Removes the files of these kinds; a file that is still open fails the call.
export function clear(profile, kinds) {
  validateProfile(profile);
  for (const kind of kinds) assert(Object.hasOwn(KINDS, kind), `unknown kind: ${kind}`);
  let entries;
  try {
    entries = readdirSync(profile.history, { withFileTypes: true });
  } catch (error) {
    if (error.code === "ENOENT") return [];
    throw error;
  }
  const removed = [];
  for (const entry of entries) {
    if (!entry.isFile() || !kinds.some((kind) => KINDS[kind].test(entry.name))) continue;
    validateProfile(profile);
    const path = join(profile.history, entry.name);
    rmSync(path);
    removed.push(path);
  }
  return removed;
}

// Clears every kind whose revision differs from the profile's record, then records them.
// A profile without a record predates it: everything listed is cleared once.
export function prepare(profile, revisions = readRevisions()) {
  validateProfile(profile);
  let cleared = {};
  try {
    cleared = JSON.parse(readFileSync(profile.stamp, "utf8")) ?? {};
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  const stale = Object.keys(revisions).filter((kind) => cleared[kind] !== revisions[kind]);
  const removed = stale.length ? clear(profile, stale) : [];
  validateProfile(profile);
  mkdirSync(dirname(profile.stamp), { recursive: true });
  writeFileSync(profile.stamp, `${JSON.stringify(revisions)}\n`);
  return { stale, removed };
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const args = process.argv.slice(2);
  const at = args.indexOf("--identifier");
  const positional = at >= 0 ? args.filter((_, i) => i !== at && i !== at + 1) : args;
  const profile = developmentProfile(launchIdentifier(args));
  if (positional[0] === "clear") {
    const kinds = positional.slice(1);
    assert(kinds.length, `name the kinds to clear: ${Object.keys(KINDS).join(", ")}`);
    const removed = clear(profile, kinds).length;
    console.log(t(`已从 ${profile.history} 删除 ${removed} 个文件。`, `Deleted ${removed} files from ${profile.history}.`));
  } else {
    assert(!positional.length, `unknown arguments: ${positional.join(" ")}`);
    const { stale, removed } = prepare(profile);
    console.log(
      stale.length
        ? t(
            `已清除 ${stale.join("、")}：从 ${profile.history} 删除 ${removed.length} 个文件。`,
            `Cleared ${stale.join(", ")}: deleted ${removed.length} files from ${profile.history}.`,
          )
        : t("开发数据与当前格式一致，无需清除。", "Development data matches the current formats; nothing to clear."),
    );
  }
}
