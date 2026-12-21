import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const packageWorkflow = readFileSync(new URL("../../.github/workflows/package.yml", import.meta.url), "utf8");
const releaseWorkflow = readFileSync(new URL("../../.github/workflows/release.yml", import.meta.url), "utf8");
const signPathWorkflow = readFileSync(new URL("../../.github/workflows/signpath-test.yml", import.meta.url), "utf8");
const nightlyWorkflow = readFileSync(new URL("../../.github/workflows/nightly.yml", import.meta.url), "utf8");

test("manual unsigned packages can be built for testing without enabling distribution", () => {
  assert.match(
    packageWorkflow,
    /if:\s*\$\{\{\s*github\.event_name\s*==\s*'workflow_dispatch'\s*\|\|\s*vars\.NEXUS_DISTRIBUTION_ENABLED\s*==\s*'true'\s*\}\}/,
  );
  assert.match(packageWorkflow, /Install and uninstall silently/);
  assert.match(packageWorkflow, /argus-portable\.exe/);
  assert.match(packageWorkflow, /upload-artifact/);
  assert.match(packageWorkflow, /Build previous Nexus filename layout for migration test/);
  assert.match(packageWorkflow, /Upgrade the previous argus\.exe layout to ArgusNexus\.exe/);
  assert.match(packageWorkflow, /legacy-name-setup/);
  assert.match(packageWorkflow, /installerMetadata\(\)/);
  assert.match(packageWorkflow, /\$meta\.mainBinaryName/);
  assert.match(packageWorkflow, /\$meta\.legacyBinaryName/);
});

test("public Release remains disabled until Nexus distribution is enabled", () => {
  assert.match(releaseWorkflow, /if:\s*\$\{\{\s*vars\.NEXUS_DISTRIBUTION_ENABLED\s*==\s*'true'\s*\}\}/);
  assert.match(releaseWorkflow, /MAIN_BINARY_NAME/);
  assert.match(releaseWorkflow, /LEGACY_BINARY_NAME/);
  assert.match(releaseWorkflow, /cp \"\$x64_setup\" publication\/assets\//);
  assert.match(releaseWorkflow, /cp \"\$arm64_setup\" publication\/assets\//);
});

test("service and signing workflows follow the active installed executable name", () => {
  assert.match(nightlyWorkflow, /\$meta\.mainBinaryName/);
  assert.match(signPathWorkflow, /MAIN_BINARY_NAME/);
  assert.match(signPathWorkflow, /LEGACY_BINARY_NAME/);
  assert.match(signPathWorkflow, /expectedName = if/);
});
