// The privileged service and the task manager replacement end to end, on a
// disposable machine as an administrator: install the service for this
// account, update it, repair it after its authorization record is lost,
// replace Task Manager and open taskmgr.exe, restore Task Manager, and remove
// the service through the uninstaller's command. Runs in the nightly workflow
// and in lab VMs only (scripts/lib/machine-smoke.mjs).
//
//   node scripts/privileged-smoke.mjs <installed argus.exe> [--output <folder>]
import assert from "node:assert/strict";
import { createHash, randomBytes, randomUUID } from "node:crypto";
import { spawn } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { basename, join, resolve } from "node:path";
import {
  IFEO_KEY,
  IDENTIFIER,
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

function injectIfeoRestoreFailure() {
  const subKey = IFEO_KEY.slice("HKLM\\".length);
  const executable = exe.replaceAll("'", "''");
  const script = [
    "$ErrorActionPreference = 'Stop'",
    "$rights = [System.Security.AccessControl.RegistryRights]::ReadPermissions -bor [System.Security.AccessControl.RegistryRights]::ChangePermissions -bor [System.Security.AccessControl.RegistryRights]::SetValue",
    `$key = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey('${subKey}', [Microsoft.Win32.RegistryKeyPermissionCheck]::ReadWriteSubTree, $rights)`,
    "if (-not $key) { throw 'The disposable IFEO key could not be opened for failure injection' }",
    "$sections = [System.Security.AccessControl.AccessControlSections]::Access",
    `$sid = [System.Security.Principal.SecurityIdentifier]::new('${sid}')`,
    "$rule = [System.Security.AccessControl.RegistryAccessRule]::new($sid, [System.Security.AccessControl.RegistryRights]::SetValue, [System.Security.AccessControl.AccessControlType]::Deny)",
    "$original = $key.GetAccessControl($sections).GetSecurityDescriptorSddlForm($sections)",
    "$restoreExitCode = -1",
    `try { $acl = $key.GetAccessControl($sections); [void]$acl.AddAccessRule($rule); $key.SetAccessControl($acl); $key.Flush(); $restoreProcess = Start-Process -FilePath '${executable}' -ArgumentList @('--argus-taskmgr-manage', 'restore', '${sid}') -WindowStyle Hidden -Wait -PassThru; $restoreExitCode = $restoreProcess.ExitCode } finally { $acl = $key.GetAccessControl($sections); $acl.SetSecurityDescriptorSddlForm($original, $sections); $key.SetAccessControl($acl); $key.Flush(); $key.Close() }`,
    "Write-Output \"NEXUS_RESTORE_EXIT=$restoreExitCode\"",
    "exit 0",
  ].join("; ");
  const result = run("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script]);
  assert.equal(result.status, 0, `IFEO failure injection or DACL restoration failed: ${result.stderr}`);
  const match = /NEXUS_RESTORE_EXIT=(\d+)/.exec(result.stdout);
  assert(match, `PowerShell did not report the restore exit code: ${result.stdout}${result.stderr}`);
  return Number(match[1]);
}

const running = () => serviceState(SERVICE) === "RUNNING";
let caller;
let nexusDebugger;
let injectedDebugger;
let referenceUser;
let referenceDirectory;

try {
  assert.equal(serviceState(SERVICE), null, "the service is already installed: start from a clean machine");
  assert.equal(registryValue(IFEO_KEY, "Debugger"), null, "the disposable runner already has a Task Manager IFEO Debugger");

  helper(["--argus-service-manage", "install", sid], "service installed");
  assert(await waitFor(running, 30000), `service state ${serviceState(SERVICE)} after install`);
  step("service running", { files: listing() });
  assert(listing()?.includes("owner.sid"), "no authorization record in the service folder");

  helper(["--argus-service-manage", "update", sid], "service updated");
  assert(await waitFor(running, 30000), `service state ${serviceState(SERVICE)} after update`);

  // Force a real SCM start failure during an in-place service update. The
  // disposable runner's service is disabled only while the transaction runs.
  const serviceImage = join(folder, "argus-service.exe");
  const originalImageHash = createHash("sha256").update(readFileSync(serviceImage)).digest("hex");
  const originalImageFileId = statSync(serviceImage).ino;
  assert(originalImageFileId, "the service image has no file identity for rollback verification");
  const serviceInfo = run("powershell.exe", [
    "-NoProfile",
    "-NonInteractive",
    "-Command",
    `(Get-CimInstance Win32_Service -Filter \"Name='${SERVICE}'\").StartMode`,
  ]);
  assert.equal(serviceInfo.status, 0, `could not read the disposable service start mode: ${serviceInfo.stderr}`);
  const originalStartMode = serviceInfo.stdout.trim().toLowerCase();
  const startModeArgument = { auto: "auto", manual: "demand", disabled: "disabled" }[originalStartMode];
  assert(startModeArgument && originalStartMode !== "disabled", `unexpected original service start mode ${originalStartMode}`);
  const disableService = run("sc.exe", ["config", SERVICE, "start=", "disabled"]);
  assert.equal(disableService.status, 0, `could not inject a service-start failure: ${disableService.stderr}`);
  let failedUpdate;
  try {
    failedUpdate = helperResult(["--argus-service-manage", "update", sid], "service update rejected after injected SCM start failure");
    assert.notEqual(failedUpdate.status, 0, "service update unexpectedly succeeded while the service was disabled");
    assert.equal(serviceState(SERVICE), "STOPPED", "failed update left the service in an unexpected state");
    assert.equal(createHash("sha256").update(readFileSync(serviceImage)).digest("hex"), originalImageHash, "failed update did not restore the previous service image");
    assert.equal(statSync(serviceImage).ino, originalImageFileId, "failed update replaced the original service image instead of restoring it");
    assert(existsSync(join(folder, "owner.sid")), "failed update removed the service authorization record");
  } finally {
    const restoreMode = run("sc.exe", ["config", SERVICE, "start=", startModeArgument]);
    assert.equal(restoreMode.status, 0, `could not restore the service start mode: ${restoreMode.stderr}`);
    const start = run("sc.exe", ["start", SERVICE]);
    assert(start.status === 0 || /already running/i.test(start.stdout + start.stderr), `could not restart the service after failure injection: ${start.stderr}`);
  }
  assert(await waitFor(running, 30000), `service did not recover after failed update (${serviceState(SERVICE)})`);
  step("service update failure restored the previous image and recovered", {
    updateExitCode: failedUpdate.status,
    previousImageRestored: true,
    recoveredState: serviceState(SERVICE),
  });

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
  await waitFor(() => !runningImages().has(basename(exe).toLowerCase()), 15000);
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
  try {
    const failedRestoreExitCode = injectIfeoRestoreFailure();
    step("system IFEO restore denied by registry ACL", { exitCode: failedRestoreExitCode });
    assert.notEqual(failedRestoreExitCode, 0, "restore unexpectedly succeeded while IFEO writes were denied");
    assert.equal(registryValue(IFEO_KEY, "Debugger"), nexusDebugger, "failed restore changed the live IFEO value");
    const failurePath = join(folder, "taskmgr-error.json");
    assert(existsSync(failurePath), "failed restore did not leave a structured recovery report");
    const failure = JSON.parse(readFileSync(failurePath, "utf8"));
    assert.equal(failure.step, "restore", "the structured report did not identify the restore step");
    const failedJournal = JSON.parse(readFileSync(join(folder, "taskmgr-recovery.json"), "utf8"));
    assert.equal(failedJournal.phase, "restoring", "failed IFEO restore did not retain its in-progress journal");
    const retained = ["taskmgr-recovery.json", "argus-taskmgr-recover.exe", "argus-taskmgr-launcher.exe"];
    for (const name of retained) assert(existsSync(join(folder, name)), `failed restore removed recovery file ${name}`);
    step("system IFEO restore failure preserved value and recovery files", {
      preservedValue: true,
      structuredFailure: true,
      recoveryFilesRetained: retained,
    });
  } finally {
    helper(["--argus-taskmgr-manage", "restore", sid], "task manager recovered after restoring IFEO permissions");
    assert.equal(registryValue(IFEO_KEY, "Debugger"), null, "IFEO value remained after recovery retry");
    const recoveredJournal = JSON.parse(readFileSync(join(folder, "taskmgr-recovery.json"), "utf8"));
    assert.equal(recoveredJournal.phase, "restored", "successful retry did not settle the recovery journal");
    assert(!existsSync(join(folder, "taskmgr-error.json")), "successful retry left a stale restore error report");
    nexusDebugger = undefined;
  }
  if (caller && caller.exitCode === null) caller.kill();
  caller = undefined;

  // Keep a second account's valid Nexus runtime reference through the real
  // uninstall-preparation entry point, then prove the final reference can be
  // removed without deleting the service prematurely.
  referenceUser = `argus-ref-${randomUUID().replaceAll("-", "").slice(0, 8)}`;
  let accountPassword = `${randomBytes(32).toString("base64")}!aA9`;
  const createAccount = run("pwsh.exe", [
    "-NoProfile",
    "-NonInteractive",
    "-Command",
    `$ErrorActionPreference = 'Stop'; try { $secure = ConvertTo-SecureString $env:NEXUS_TEMP_ACCOUNT_PASSWORD -AsPlainText -Force; New-LocalUser -Name '${referenceUser}' -Password $secure -AccountNeverExpires -ErrorAction Stop | Out-Null; $env:NEXUS_TEMP_ACCOUNT_PASSWORD = $null; $secure.Dispose(); $sid = (Get-LocalUser -Name '${referenceUser}' -ErrorAction Stop).SID; Write-Output ('NEXUS_SID=' + $sid); exit 0 } catch { [Console]::Error.WriteLine($_.ToString()); exit 1 }`,
  ], { env: { ...process.env, NEXUS_TEMP_ACCOUNT_PASSWORD: accountPassword } });
  accountPassword = null;
  assert.equal(createAccount.status, 0, `could not create a disposable second account: ${createAccount.stderr}${createAccount.stdout}`);
  const referenceSid = /NEXUS_SID=(S-1-5-21-(?:\d+-){3}\d+)/.exec(createAccount.stdout)?.[1];
  assert(/^S-1-5-21-(\d+-){3}\d+$/.test(referenceSid), `invalid temporary account SID ${referenceSid}`);
  const runtimeRoot = join(process.env.ProgramFiles, protectedDirectory, "runtime", IDENTIFIER);
  referenceDirectory = join(runtimeRoot, referenceSid);
  assert(!existsSync(referenceDirectory), `temporary account runtime already exists at ${referenceDirectory}`);
  mkdirSync(referenceDirectory, { recursive: true });
  const accountRecord = JSON.stringify({
    owner: { identifier: IDENTIFIER, sid: referenceSid },
    image: "argus-admin.exe",
    source: exe,
  });
  writeFileSync(join(referenceDirectory, "grant.json"), accountRecord);
  writeFileSync(join(referenceDirectory, "launch.json"), accountRecord);
  const otherAccountMarker = join(referenceDirectory, "argus-admin.exe");
  writeFileSync(otherAccountMarker, "second account runtime fixture");

  const firstPrepare = helperResult(["--argus-nexus-uninstall-prepare"], "uninstall preparation preserved another account reference");
  assert.equal(firstPrepare.status, 0x20000021, `uninstall preparation returned unexpected shared-reference result ${firstPrepare.status}`);
  assert(existsSync(join(referenceDirectory, "grant.json")), "uninstall preparation deleted the other account grant");
  assert(existsSync(otherAccountMarker), "uninstall preparation deleted the other account runtime");
  assert.notEqual(serviceState(SERVICE), null, "uninstall preparation removed the shared privileged service");
  step("other account grant retained and shared service kept", { otherAccountSid: referenceSid, serviceState: serviceState(SERVICE) });

  rmSync(referenceDirectory, { recursive: true, force: true });
  referenceDirectory = undefined;
  const removeAccount = run("pwsh.exe", ["-NoProfile", "-NonInteractive", "-Command", `Remove-LocalUser -Name '${referenceUser}' -ErrorAction Stop`]);
  assert.equal(removeAccount.status, 0, `could not remove the temporary second account: ${removeAccount.stderr}`);
  referenceUser = undefined;
  const finalPrepare = helperResult(["--argus-nexus-uninstall-prepare"], "uninstall preparation completed after the last account reference was removed");
  assert.equal(finalPrepare.status, 0, `uninstall preparation still reported a shared reference (${finalPrepare.status})`);
  assert.notEqual(serviceState(SERVICE), null, "uninstall preparation unexpectedly removed the service before the uninstaller step");
  step("uninstall preparation released the final account reference", { result: "no other account references" });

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
  if (referenceDirectory && existsSync(referenceDirectory)) rmSync(referenceDirectory, { recursive: true, force: true });
  if (referenceUser) run("pwsh.exe", ["-NoProfile", "-NonInteractive", "-Command", `Remove-LocalUser -Name '${referenceUser}' -ErrorAction SilentlyContinue`]);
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
