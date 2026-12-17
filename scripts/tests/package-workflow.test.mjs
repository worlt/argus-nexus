import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const packageWorkflow = readFileSync(new URL("../../.github/workflows/package.yml", import.meta.url), "utf8");
const releaseWorkflow = readFileSync(new URL("../../.github/workflows/release.yml", import.meta.url), "utf8");

test("manual unsigned packages can be built for testing without enabling distribution", () => {
  assert.match(
    packageWorkflow,
    /if:\s*\$\{\{\s*github\.event_name\s*==\s*'workflow_dispatch'\s*\|\|\s*vars\.NEXUS_DISTRIBUTION_ENABLED\s*==\s*'true'\s*\}\}/,
  );
  assert.match(packageWorkflow, /Install and uninstall silently/);
  assert.match(packageWorkflow, /argus-portable\.exe/);
  assert.match(packageWorkflow, /upload-artifact/);
});

test("public Release remains disabled until Nexus distribution is enabled", () => {
  assert.match(releaseWorkflow, /if:\s*\$\{\{\s*vars\.NEXUS_DISTRIBUTION_ENABLED\s*==\s*'true'\s*\}\}/);
});
