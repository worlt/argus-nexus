import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { lstatSync } from "node:fs";
import { isAbsolute, join, parse, resolve, sep } from "node:path";
import { createInterface } from "node:readline";
import { testDirectories } from "./owned-test.mjs";

function plainFile(path) {
  let current = parse(resolve(path)).root;
  for (const part of resolve(path).slice(current.length).split(sep).filter(Boolean)) {
    current = join(current, part);
    const stat = lstatSync(current, { throwIfNoEntry: false });
    assert(stat, `settings lock target does not exist: ${current}`);
    assert(!stat.isSymbolicLink(), "settings lock paths cannot contain links");
    if (stat.isFile()) assert.equal(stat.nlink, 1, "settings lock target cannot be hard linked");
  }
  assert(lstatSync(path).isFile(), "settings lock target must be a regular file");
}

const LOCK_SCRIPT = [
  "$ErrorActionPreference = 'Stop'",
  "$fs = [System.IO.File]::Open($env:ARGUS_LOCK_TARGET, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::None)",
  "try {",
  "  [Console]::Out.WriteLine('locked')",
  "  [Console]::Out.Flush()",
  "  [void][Console]::In.ReadLine()",
  "} finally {",
  "  $fs.Dispose()",
  "}",
].join("; ");

/**
 * Holds an isolated test profile's own settings.json open with FILE_SHARE_NONE
 * on Windows so SettingsStore::load_waiting genuinely observes an unread file.
 */
export async function acquireSettingsLock(identifier, { environment = process.env } = {}) {
  assert.equal(process.platform, "win32", "exclusive settings lock helper requires Windows");
  const scratch = environment?.ARGUS_TEST_DATA_ROOT;
  assert(scratch && isAbsolute(scratch), "absolute explicit ARGUS_TEST_DATA_ROOT required for settings lock");
  const [config] = testDirectories(identifier, environment);
  const settingsPath = resolve(config, "settings.json");
  plainFile(settingsPath);

  const holder = spawn(
    "powershell.exe",
    ["-NoProfile", "-NonInteractive", "-Command", LOCK_SCRIPT],
    {
      windowsHide: true,
      stdio: ["pipe", "pipe", "pipe"],
      env: { ...environment, ARGUS_LOCK_TARGET: settingsPath },
    },
  );
  let stderr = "";
  let exited = false;
  holder.stderr.on("data", (chunk) => (stderr += chunk));
  const done = new Promise((resolveDone) => {
    holder.on("exit", (code) => {
      exited = true;
      resolveDone(code);
    });
    holder.on("error", (err) => {
      stderr += err.message;
      exited = true;
      resolveDone(-1);
    });
  });

  await new Promise((resolveLocked, rejectLocked) => {
    const timer = setTimeout(() => {
      holder.kill();
      rejectLocked(Error(`settings lock timed out: ${stderr.trim()}`));
    }, 10000);
    createInterface({ input: holder.stdout }).on("line", (line) => {
      if (line.trim() === "locked") {
        clearTimeout(timer);
        resolveLocked();
      }
    });
    done.then((code) => {
      clearTimeout(timer);
      rejectLocked(Error(`settings lock exited early (${code}): ${stderr.trim()}`));
    });
  });

  let released = false;
  return {
    path: settingsPath,
    async release() {
      if (released) return;
      released = true;
      if (!exited) {
        try {
          holder.stdin.end("\n");
        } catch {
          holder.kill();
        }
        const timer = setTimeout(() => {
          if (!exited) holder.kill();
        }, 5000);
        await done;
        clearTimeout(timer);
      }
    },
  };
}
