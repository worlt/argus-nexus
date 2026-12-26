import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { renderInstaller, validateBuildInfo } from "../bundle.mjs";
import { parseArchFlag, resolveWindowsTarget, verifyPeArchitecture } from "../lib/windows-target.mjs";
test("installer escapes paths and carries native updater restart flags", () => {
  const text = renderInstaller(
    {
      productName: "Argus",
      publisher: "Test",
      installationDirectory: "Argus",
      uninstallKey: String.raw`Software\Microsoft\Windows\CurrentVersion\Uninstall\Argus`,
      manufacturerRootKey: String.raw`Software\Test`,
      manufacturerKey: String.raw`Software\Test\Argus`,
      version: "1.2.3-beta.1",
      homepage: "https://example.com",
      identifier: "dev.argus.test",
      identityKind: "upstream",
      copyright: "Test",
    },
    {
      binary: "C:\\a $b\\argus.exe",
      output: "C:\\out\\setup.exe",
      icon: "C:\\app.ico",
      hooks: "C:\\hooks.nsh",
      sizeKiB: 10,
    },
  );
  assert.ok(text.includes("C:\\a $$b\\argus.exe"));
  assert.ok(text.includes('!define VERSIONWITHBUILD "1.2.3.0"'));
  assert.ok(text.includes('!define NEXUSIDENTITY "false"'));
  assert.ok(text.includes("--argus-launch-installed $R0"));
  assert.ok(!text.includes("WebView"));
  assert.ok(!text.includes("{{"));
  const nexus = renderInstaller({ productName: "Argus Nexus", publisher: "Nexus", installationDirectory: "Argus Nexus", uninstallKey: "Software\\Nexus", manufacturerRootKey: "Software\\Nexus", manufacturerKey: "Software\\Nexus\\Argus Nexus", version: "1.2.3", homepage: "", identifier: "dev.worlt.argusnexus", identityKind: "nexus", copyright: "Test" }, { binary: "C:/app/argus.exe", output: "C:/setup.exe", icon: "C:/app.ico", hooks: "C:/hooks.nsh", sizeKiB: 10 });
  assert.ok(nexus.includes('!define MAINBINARYNAME "ArgusNexus"'));
  assert.ok(nexus.includes('!define LEGACYBINARYNAME ""'));
});

test("installer keeps artifact metadata visible and package precedence separate", () => {
  const build = { version: "1.2.3", build: "1.2.3+672.g1234567", buildKind: "test", fileVersion: "1.2.3.672" };
  assert.equal(validateBuildInfo(build, "1.2.3"), build);
  const text = renderInstaller({ productName: "Argus", publisher: "Test", installationDirectory: "Argus", uninstallKey: String.raw`Software\Microsoft\Windows\CurrentVersion\Uninstall\Argus`, manufacturerRootKey: String.raw`Software\Test`, manufacturerKey: String.raw`Software\Test\Argus`, version: "1.2.3", homepage: "https://example.com", identifier: "dev.argus.test", identityKind: "upstream", copyright: "Test" },
    { build, binary: "C:/test/argus.exe", output: "C:/test/setup.exe", icon: "C:/test/icon.ico", hooks: "C:/test/hooks.nsh", sizeKiB: 10 });
  assert.ok(text.includes('!define VERSION "1.2.3"'));
  assert.ok(text.includes('!define UNINSTKEY "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Argus"'));
  assert.ok(text.includes('!define MANUPRODUCTKEY "Software\\Test\\Argus"'));
  assert.ok(text.includes('!define INSTALLDIRECTORY "Argus"'));
  assert.ok(text.includes('!define DISPLAYVERSION "1.2.3+672.g1234567"'));
  assert.ok(text.includes('!define VERSIONWITHBUILD "1.2.3.672"'));
  assert.ok(text.includes('"ProductVersion" "${DISPLAYVERSION}"'));
  assert.ok(text.includes('"DisplayVersion" "${VERSION}"'));
  for (const change of [{version:"1.2.4"}, {buildKind:"development"}, {buildKind:"stable"}, {build:"1.2.3+../escape"}, {build:"1.2.3+a..b"}, {fileVersion:"1.2.3.65536"}, {fileVersion:"1.2.4.672"}])
    assert.throws(() => validateBuildInfo({...build,...change}, "1.2.3"));
  validateBuildInfo({version:"1.2.3",build:"1.2.3",buildKind:"stable",fileVersion:"1.2.3.0"}, "1.2.3");
  validateBuildInfo({version:"1.2.4-beta.1",build:"1.2.4-beta.1",buildKind:"test",fileVersion:"1.2.4.0"}, "1.2.4-beta.1");
});

test("Nexus installer runs identity-scoped maintenance and reports deferred repair", () => {
  const metadata = {
    productName: "Argus Nexus",
    publisher: "Argus Nexus contributors",
    installationDirectory: "Argus Nexus",
    uninstallKey: String.raw`Software\Microsoft\Windows\CurrentVersion\Uninstall\Argus Nexus`,
    manufacturerRootKey: String.raw`Software\Argus Nexus contributors`,
    manufacturerKey: String.raw`Software\Argus Nexus contributors\Argus Nexus`,
    version: "1.2.3",
    homepage: "",
    identifier: "dev.worlt.argusnexus",
    identityKind: "nexus",
    copyright: "Test",
  };
  const text = renderInstaller(metadata, {
    binary: "C:/test/argus.exe",
    output: "C:/test/setup.exe",
    icon: "C:/test/icon.ico",
    hooks: "C:/test/hooks.nsh",
    sizeKiB: 10,
  });
  const hooks = fs.readFileSync(path.resolve(import.meta.dirname, "../../packaging/windows/installer-hooks.nsh"), "utf8");
  const template = fs.readFileSync(path.resolve(import.meta.dirname, "../../packaging/windows/installer-template.nsi"), "utf8");
  const maintenanceStart = hooks.indexOf('!if "${NEXUSIDENTITY}" == "true"');
  const maintenanceEnd = hooks.indexOf("!endif", maintenanceStart);
  const maintenance = hooks.slice(maintenanceStart, maintenanceEnd);

  assert.ok(text.includes('!define NEXUSIDENTITY "true"'));
  assert.ok(text.includes('!define MAINBINARYNAME "ArgusNexus"'));
  assert.ok(text.includes('!define LEGACYBINARYNAME ""'));
  assert.ok(text.includes('Delete "$INSTDIR\\argus.exe"'));
  assert.ok(template.includes('!insertmacro ARGUS_COPY_BINARY "${LEGACYBINARYNAME}"'));
  assert.ok(template.includes('!insertmacro ARGUS_COPY_BINARY "${MAINBINARYNAME}.exe"'));
  assert.ok(template.includes('CheckIfAppIsRunning "$INSTDIR\\${LEGACYBINARYNAME}"'));
  assert.ok(text.includes('Delete "$INSTDIR\\${LEGACYBINARYNAME}"'));
  assert.notEqual(maintenanceStart, -1);
  assert.notEqual(maintenanceEnd, -1);
  assert.ok(maintenance.includes("--argus-admin-refresh"));
  assert.ok(maintenance.includes("--argus-service-refresh"));
  assert.ok(maintenance.includes("ArgusMaintenancePending"));
  assert.ok(!maintenance.includes("ReadRegStr"));
  const legacyName = renderInstaller(metadata, {
    binary: "C:/test/argus.exe", output: "C:/test/legacy.exe", icon: "C:/test/icon.ico",
    hooks: "C:/test/hooks.nsh", sizeKiB: 10, legacyNexusName: true,
  });
  assert.ok(legacyName.includes('!define MAINBINARYNAME "argus"'));
  assert.ok(legacyName.includes('!define LEGACYBINARYNAME ""'));
  assert.throws(() => renderInstaller({ ...metadata, identityKind: undefined }, {}), /active product source/);
});

test("Nexus uninstaller uses its own prompts and scoped cleanup helpers", () => {
  const hooks = fs.readFileSync(path.resolve(import.meta.dirname, "../../packaging/windows/installer-hooks.nsh"), "utf8");
  const template = fs.readFileSync(path.resolve(import.meta.dirname, "../../packaging/windows/installer-template.nsi"), "utf8");
  const ui = fs.readFileSync(path.resolve(import.meta.dirname, "../../packaging/windows/installer-ui.nsh"), "utf8");
  const preUninstall = hooks.indexOf("!macro NSIS_HOOK_PREUNINSTALL");
  const nexusUninstall = hooks.indexOf('!if "${NEXUSIDENTITY}" == "true"', preUninstall);
  const nexusEnd = hooks.indexOf("!endif", nexusUninstall);
  const uninstallHook = hooks.slice(nexusUninstall, nexusEnd);
  const confirmStart = ui.indexOf("Function un.ArgusPageConfirm");
  const confirmEnd = ui.indexOf("Function un.ArgusPageConfirmLeave", confirmStart);
  const confirmPage = ui.slice(confirmStart, confirmEnd);

  assert.notEqual(nexusUninstall, -1);
  assert.notEqual(nexusEnd, -1);
  assert.ok(uninstallHook.includes("--argus-nexus-uninstall-prepare"));
  assert.ok(uninstallHook.includes("--argus-service-remove"));
  assert.ok(uninstallHook.includes("--argus-nexus-data-remove"));
  assert.ok(uninstallHook.includes("$APPDATA\\${BUNDLEID}"));
  assert.ok(uninstallHook.includes("$LOCALAPPDATA\\${BUNDLEID}"));
  assert.ok(confirmPage.includes("$(ArgusNexusUninstallTitle)"));
  assert.ok(confirmPage.includes("$(ArgusNexusUninstallText)"));
  assert.ok(confirmPage.includes("$(ArgusNexusDeleteData)"));
  assert.match(confirmPage, /ArgusCheck \$1 185 "\$\(ArgusNexusDeleteData\)" 0/u);
  assert.match(ui.slice(confirmEnd), /SendMessage \$ArgusCheckBox \$\{BM_GETCHECK\} 0 0 \$DeleteAppDataCheckboxState/u);
  assert.match(uninstallHook, /\$UpdateMode <> 1[\s\S]*?\$DeleteAppDataCheckboxState = 1[\s\S]*?--argus-nexus-data-remove/u);
  assert.ok(ui.includes('Push "$(ArgusNexusUninstalling)"'));
  assert.ok(ui.includes('"$(ArgusNexusUninstalledText)"'));
  assert.match(template, /!if "\$\{NEXUSIDENTITY\}" != "true"[\s\S]*?RmDir \/r "\$APPDATA\\\$\{BUNDLEID\}"/u);
  assert.match(template, /!if "\$\{NEXUSIDENTITY\}" != "true"[\s\S]*?DeleteRegValue HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Run" "\$\{PRODUCTNAME\}"/u);
});

test("installer supports native arm64 target metadata and PE machine checks", () => {
  assert.deepEqual(parseArchFlag(["--installer", "--arch", "arm64"]), { arch: "arm64", rest: ["--installer"] });
  assert.deepEqual(resolveWindowsTarget("arm64", "x64"), {
    arch: "arm64",
    rustTarget: "aarch64-pc-windows-msvc",
    peMachine: 0xaa64,
    hostArch: "x64",
    cross: true,
  });
  assert.deepEqual(resolveWindowsTarget(null, "arm64"), {
    arch: "arm64",
    rustTarget: "aarch64-pc-windows-msvc",
    peMachine: 0xaa64,
    hostArch: "arm64",
    cross: false,
  });
  const text = renderInstaller(
    { productName: "Argus", publisher: "Test", installationDirectory: "Argus", uninstallKey: String.raw`Software\Microsoft\Windows\CurrentVersion\Uninstall\Argus`, manufacturerRootKey: String.raw`Software\Test`, manufacturerKey: String.raw`Software\Test\Argus`, version: "1.2.3", homepage: "https://example.com", identifier: "dev.argus.test", identityKind: "upstream", copyright: "Test" },
    { arch: "arm64", binary: "C:/test/argus.exe", output: "C:/test/Argus_1.2.3_arm64-setup.exe", icon: "C:/test/icon.ico", hooks: "C:/test/hooks.nsh", sizeKiB: 10 },
  );
  assert.ok(text.includes('!define ARCH "arm64"'));
  assert.ok(text.includes("${IfNot} ${IsNativeARM64}"));
  assert.ok(text.includes("${IfNot} ${IsNativeAMD64}"));
  assert.ok(text.includes("ArgusWrongArchArm64"));
  const pe = Buffer.alloc(0x100);
  pe.writeUInt16LE(0x5a4d, 0);
  pe.writeUInt32LE(0x80, 0x3c);
  pe.writeUInt32LE(0x4550, 0x80);
  pe.writeUInt16LE(0xaa64, 0x84);
  verifyPeArchitecture(pe, "arm64");
  assert.throws(() => verifyPeArchitecture(pe, "x64"));
});
