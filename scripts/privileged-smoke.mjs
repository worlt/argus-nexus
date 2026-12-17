// The privileged service and the task manager replacement end to end, on a
// disposable machine as an administrator: install the service for this
// account, update it, repair it after its authorization record is lost,
// replace Task Manager and open taskmgr.exe, restore Task Manager, and remove
// the service through the uninstaller's command. Runs in the nightly workflow
// and in lab VMs only (scripts/lib/machine-smoke.mjs).
//
//   node scripts/privileged-smoke.mjs <installed argus.exe> [--output <folder>]
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join, resolve } from "node:path";
import {
  IFEO_KEY,
  currentSid,
  dataFolders,
  elevated,
  privilegedProduct,
  registryValue,
  requireDisposable,
  run,
  runningImages,
  serviceState,
  sleep,
  waitFor,
} from "./lib/machine-smoke.mjs";

const argv = process.argv.slice(2);
const option = (name, fallback) => (argv.includes(name) ? argv[argv.indexOf(name) + 1] : fallback);
const exe = argv[0] && resolve(argv[0]);
assert(exe && existsSync(exe), "usage: node scripts/privileged-smoke.mjs <installed argus.exe> [--output O]");
requireDisposable();
assert(elevated(), "run as an administrator");

const root = resolve(import.meta.dirname, "..");
const output = resolve(option("--output", join(root, "target", "nightly", "privileged")));
mkdirSync(output, { recursive: true });
const { serviceName: SERVICE, protectedDirectory } = privilegedProduct();
const folder = join(process.env.ProgramFiles, protectedDirectory);
const sid = currentSid();
const report = { sid: "current account", steps: [] };
const step = (name, details = {}) => {
  report.steps.push({ name, ...details });
  console.log(`${name}${Object.keys(details).length ? ` ${JSON.stringify(details)}` : ""}`);
};
const listing = () => (existsSync(folder) ? readdirSync(folder).sort() : null);

function helper(args, label) {
  const result = run(exe, args, { timeout: 180000 });
  step(label, { exitCode: result.status });
  assert.equal(result.status, 0, `${label}: exit code ${result.status} ${result.stdout}${result.stderr}`);
}

function helperResult(args, label) {
  const result = run(exe, args, { timeout: 180000 });
  step(label, { exitCode: result.status });
  return result;
}

function setDebugger(value) {
  const result = run("reg.exe", ["add", IFEO_KEY, "/v", "Debugger", "/t", "REG_SZ", "/d", value, "/f"]);
  assert.equal(result.status, 0, `could not set the disposable runner's IFEO test value: ${result.stderr}`);
}

function getIfeoSecurityDescriptor() {
  const subKey = IFEO_KEY.slice("HKLM\\".length);
  const script = [
    "$ErrorActionPreference = 'Stop'",
    `$key = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('${subKey}', [System.Security.AccessControl.RegistryRights]::ReadPermissions)`,
    "if (-not $key) { throw 'The disposable IFEO key could not be opened for its DACL' }",
    "try { $acl = $key.GetAccessControl([System.Security.AccessControl.AccessControlSections]::Access); Write-Output $acl.GetSecurityDescriptorSddlForm([System.Security.AccessControl.AccessControlSections]::Access) } finally { $key.Close() }",
  ].join("; ");
  const result = run("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script]);
  assert.equal(result.status, 0, `could not read the disposable IFEO test key permissions: ${result.stderr}`);
  const descriptor = result.stdout.trim();
  assert(descriptor.startsWith("D:"), "PowerShell did not return the original IFEO DACL");
  return descriptor;
}

function setIfeoWriteDenied() {
  const subKey = IFEO_KEY.slice("HKLM\\".length);
  const script = [
    "$ErrorActionPreference = 'Stop'",
    `$key = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('${subKey}', ([System.Security.AccessControl.RegistryRights]::ReadPermissions -bor [System.Security.AccessControl.RegistryRights]::ChangePermissions))`,
    "if (-not $key) { throw 'The disposable IFEO key could not be opened to set its DACL' }",
    `$sid = [System.Security.Principal.SecurityIdentifier]::new('${sid}')`,
    "$rule = [System.Security.AccessControl.RegistryAccessRule]::new($sid, [System.Security.AccessControl.RegistryRights]::SetValue, [System.Security.AccessControl.AccessControlType]::Deny)",
    "try { $acl = $key.GetAccessControl([System.Security.AccessControl.AccessControlSections]::Access); [void]$acl.AddAccessRule($rule); $key.SetAccessControl($acl); $key.Flush() } finally { $key.Close() }",
  ].join("; ");
  const result = run("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script]);
  assert.equal(result.status, 0, `could not deny writes to the disposable IFEO test key: ${result.stderr}`);
}

function restoreIfeoSecurityDescriptor(descriptor) {
  const subKey = IFEO_KEY.slice("HKLM\\".length);
  const script = [
    "$ErrorActionPreference = 'Stop'",
    `$key = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('${subKey}', ([System.Security.AccessControl.RegistryRights]::ReadPermissions -bor [System.Security.AccessControl.RegistryRights]::ChangePermissions))`,
    "if (-not $key) { throw 'The disposable IFEO key could not be opened to restore its DACL' }",
    `$descriptor = '${descriptor}'`,
    "try { $acl = $key.GetAccessControl([System.Security.AccessControl.AccessControlSections]::Access); $acl.SetSecurityDescriptorSddlForm($descriptor, [System.Security.AccessControl.AccessControlSections]::Access); $key.SetAccessControl($acl); $key.Flush() } finally { $key.Close() }",
  ].join("; ");
  const result = run("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script]);
  assert.equal(result.status, 0, `could not restore the disposable IFEO test key permissions: ${result.stderr}`);
}

const running = () => serviceState(SERVICE) === "RUNNING";
let caller;
let nexusDebugger;
let injectedDebugger;

try {
  assert.equal(serviceState(SERVICE), null, "the service is already installed: start from a clean machine");
  assert.equal(registryValue(IFEO_KEY, "Debugger"), null, "the disposable runner already has a Task Manager IFEO Debugger");

  helper(["--argus-service-manage", "install", sid], "service installed");
  assert(await waitFor(running, 30000), `service state ${serviceState(SERVICE)} after install`);
  step("service running", { files: listing() });
  assert(listing()?.includes("owner.sid"), "no authorization record in the service folder");

  helper(["--argus-service-manage", "update", sid], "service updated");
  assert(await waitFor(running, 30000), `service state ${serviceState(SERVICE)} after update`);

  // A lost authorization record makes the service "broken"; repair writes it again.
  rmSync(join(folder, "owner.sid"));
  helper(["--argus-service-manage", "repair", sid], "service repaired after losing its authorization record");
  assert(existsSync(join(folder, "owner.sid")), "repair did not write the authorization record");
  assert(await waitFor(running, 30000), `service state ${serviceState(SERVICE)} after repair`);

  // The replacement helper checks that a running Argus of this account asked for it.
  caller = spawn(exe, ["--hidden", "--stop-after", "240"], { windowsHide: true, stdio: "ignore" });
  await sleep(8000);
  const created = run("powershell.exe", ["-NoProfile", "-Command", `(Get-Process -Id ${caller.pid}).StartTime.ToFileTimeUtc()`]).stdout.trim();
  assert(/^\d+$/.test(created), `no start time for the calling instance (${created})`);
  const foreignDebugger = '"C:\\Task-1-21-foreign\\taskmgr-helper.exe"';
  injectedDebugger = foreignDebugger;
  try {
    setDebugger(foreignDebugger);
    const foreignEnable = helperResult(["--argus-taskmgr-manage", "enable", sid, String(caller.pid), created], "foreign IFEO owner refused during enable");
    assert.notEqual(foreignEnable.status, 0, "enable unexpectedly replaced a foreign IFEO value");
    assert.equal(registryValue(IFEO_KEY, "Debugger"), foreignDebugger, "enable changed the foreign IFEO value");
    step("initial foreign IFEO value preserved", { preserved: true });
  } finally {
    const deleted = run("reg.exe", ["delete", IFEO_KEY, "/v", "Debugger", "/f"]);
    assert.equal(deleted.status, 0, `could not clear the disposable runner's foreign IFEO fixture: ${deleted.stderr}`);
    injectedDebugger = undefined;
  }
  helper(["--argus-taskmgr-manage", "enable", sid, String(caller.pid), created], "task manager replaced");
  const debuggerValue = registryValue(IFEO_KEY, "Debugger");
  nexusDebugger = debuggerValue;
  step("taskmgr.exe redirected", { debugger: debuggerValue });
  assert(debuggerValue?.toLowerCase().includes("argus-taskmgr-launcher.exe"), `IFEO Debugger is ${debuggerValue}`);

  // With the caller still open, the replacement would hand the request over to it.
  caller.kill();
  await waitFor(() => caller.exitCode !== null || caller.signalCode !== null, 15000);
  await waitFor(() => !runningImages().has("argus.exe"), 15000);
  const { local } = dataFolders();
  const taskmgrLog = join(local, "logs", "diagnostics", "taskmgr.log");
  const logOffset = existsSync(taskmgrLog) ? readFileSync(taskmgrLog, "utf8").length : 0;
  spawn("taskmgr.exe", [], { windowsHide: true, stdio: "ignore", detached: true }).unref();
  const ready = await waitFor(() => {
    if (!existsSync(taskmgrLog)) return false;
    const freshLog = readFileSync(taskmgrLog, "utf8").slice(logOffset);
    return freshLog.includes("interface activation complete: readiness handshake acknowledged");
  }, 45000);
  const freshLog = existsSync(taskmgrLog) ? readFileSync(taskmgrLog, "utf8").slice(logOffset) : "";
  step("taskmgr.exe opened a ready Argus interface", { ready: Boolean(ready) });
  assert(ready, `taskmgr.exe did not complete the Argus UI readiness handshake; ${freshLog.trim()}`);
  run("taskkill.exe", ["/IM", "argus-taskmgr-ui.exe", "/F"]);

  // A value written by another program after enable belongs to that program.
  injectedDebugger = foreignDebugger;
  try {
    setDebugger(foreignDebugger);
    const foreignRestore = helperResult(["--argus-taskmgr-manage", "restore", sid], "foreign IFEO change refused during restore");
    assert.equal(registryValue(IFEO_KEY, "Debugger"), foreignDebugger, "the later foreign IFEO value was changed");
    step("later foreign IFEO value preserved", { preserved: true, restoreExitCode: foreignRestore.status });
  } finally {
    // Put back exactly the value Nexus owns so the normal journaled recovery can finish.
    setDebugger(debuggerValue);
    injectedDebugger = undefined;
    helper(["--argus-taskmgr-manage", "restore", sid], "task manager restored after foreign-value test");
  }

  const restored = registryValue(IFEO_KEY, "Debugger");
  step("taskmgr.exe no longer redirected", { debugger: restored });
  assert(restored === null || !restored.toLowerCase().includes("argus"), `IFEO Debugger is still ${restored}`);

  // Deny only this disposable runner account's SetValue access to the one IFEO
  // test key. Recovery must retain its journal and helpers until access returns.
  caller = spawn(exe, ["--hidden", "--stop-after", "240"], { windowsHide: true, stdio: "ignore" });
  await sleep(3000);
  const recoveryCreated = run("powershell.exe", ["-NoProfile", "-Command", `(Get-Process -Id ${caller.pid}).StartTime.ToFileTimeUtc()`]).stdout.trim();
  assert(/^\d+$/.test(recoveryCreated), `no start time for the recovery test caller (${recoveryCreated})`);
  helper(["--argus-taskmgr-manage", "enable", sid, String(caller.pid), recoveryCreated], "task manager enabled for system restore failure test");
  nexusDebugger = registryValue(IFEO_KEY, "Debugger");
  assert(nexusDebugger?.toLowerCase().includes("argus-taskmgr-launcher.exe"), "the recovery test did not install the Nexus IFEO value");
  let originalSecurityDescriptor;
  try {
    originalSecurityDescriptor = getIfeoSecurityDescriptor();
    setIfeoWriteDenied();
    const failedRestore = helperResult(["--argus-taskmgr-manage", "restore", sid], "system IFEO restore denied by registry ACL");
    assert.notEqual(failedRestore.status, 0, "restore unexpectedly succeeded while IFEO writes were denied");
    assert.equal(registryValue(IFEO_KEY, "Debugger"), nexusDebugger, "failed restore changed the live IFEO value");
    const failurePath = join(folder, "taskmgr-error.json");
    assert(existsSync(failurePath), "failed restore did not leave a structured recovery report");
    const failure = JSON.parse(readFileSync(failurePath, "utf8"));
    assert.equal(failure.step, "restore", "the structured report did not identify the restore step");
    const failedJournal = JSON.parse(readFileSync(join(folder, "taskmgr-recovery.json"), "utf8"));
    assert.equal(failedJournal.phase, "restoring", "failed IFEO restore did not retain its in-progress journal");
    const retained = ["taskmgr-recovery.json", "taskmgr-recover.exe", "argus-taskmgr-launcher.exe"];
    for (const name of retained) assert(existsSync(join(folder, name)), `failed restore removed recovery file ${name}`);
    step("system IFEO restore failure preserved value and recovery files", {
      preservedValue: true,
      structuredFailure: true,
      recoveryFilesRetained: retained,
    });
  } finally {
    if (originalSecurityDescriptor) restoreIfeoSecurityDescriptor(originalSecurityDescriptor);
    helper(["--argus-taskmgr-manage", "restore", sid], "task manager recovered after restoring IFEO permissions");
    assert.equal(registryValue(IFEO_KEY, "Debugger"), null, "IFEO value remained after recovery retry");
    const recoveredJournal = JSON.parse(readFileSync(join(folder, "taskmgr-recovery.json"), "utf8"));
    assert.equal(recoveredJournal.phase, "restored", "successful retry did not settle the recovery journal");
    assert(!existsSync(join(folder, "taskmgr-error.json")), "successful retry left a stale restore error report");
    nexusDebugger = undefined;
  }
  if (caller && caller.exitCode === null) caller.kill();
  caller = undefined;

  // What the NSIS uninstaller runs once the user agrees to remove the service.
  helper(["--argus-service-remove"], "service removed");
  const gone = await waitFor(() => serviceState(SERVICE) === null, 30000);
  step("service registration gone", { state: serviceState(SERVICE), files: listing() });
  assert(gone, `service still registered (${serviceState(SERVICE)})`);
  const left = (listing() ?? []).filter((name) => /^argus-service|^owner\.sid$/i.test(name));
  assert.deepEqual(left, [], `service files left: ${left.join(", ")}`);
  report.passed = true;
} catch (error) {
  report.passed = false;
  report.error = String(error?.message ?? error);
  console.error(report.error);
  process.exitCode = 1;
} finally {
  if (nexusDebugger) {
    try {
      const currentDebugger = registryValue(IFEO_KEY, "Debugger");
      if (currentDebugger === nexusDebugger) {
        helper(["--argus-taskmgr-manage", "restore", sid], "final IFEO cleanup");
      } else if (currentDebugger === injectedDebugger) {
        setDebugger(nexusDebugger);
        helper(["--argus-taskmgr-manage", "restore", sid], "final IFEO cleanup after test injection");
      } else if (currentDebugger !== null) {
        step("final IFEO cleanup preserved foreign value", { preserved: true });
      }
    } catch (error) {
      report.passed = false;
      report.cleanupError = String(error?.message ?? error);
      console.error(`final IFEO cleanup failed: ${report.cleanupError}`);
      process.exitCode = 1;
    }
  }
  if (caller && caller.exitCode === null) caller.kill();
  // Logs of the interface and of each helper, for the artifact.
  const { local } = dataFolders();
  const logs = join(local, "logs", "diagnostics");
  if (existsSync(logs))
    for (const name of readdirSync(logs)) if (name.endsWith(".log")) copyFileSync(join(logs, name), join(output, name));
  for (const name of ["taskmgr-error.json", "service-error.json"])
    if (existsSync(join(folder, name))) copyFileSync(join(folder, name), join(output, name));
  report.diagnostics = ["argus.log", "taskmgr.log"].map((name) => ({
    name,
    present: existsSync(join(logs, name)),
    archived: existsSync(join(output, name)),
  }));
  report.folder = listing();
  writeFileSync(join(output, "report.json"), JSON.stringify(report, null, 2));
  console.log(`report: ${join(output, "report.json")}`);
}
