import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { test } from "node:test";
import {
  activeIdentity,
  deriveNexusPaths,
  developmentNexusIdentity,
  formalNexusIdentity,
  isActiveTestIdentifier,
  installerMetadata,
  nexusIdentityForIdentifier,
  readIdentityContract,
  runtimeIdentifierIsValid,
  testIdentifier,
  testNexusIdentity,
} from "../lib/nexus-identity.mjs";

const contract = readIdentityContract();

test("the active product stays on the upstream manifest while Nexus remains separate", () => {
  const upstream = JSON.parse(readFileSync("resources/app.json", "utf8"));
  assert.equal(contract.activeIdentitySource, "upstreamManifest");
  assert.equal(activeIdentity().kind, "upstream");
  assert.equal(activeIdentity().identifier, upstream.identifier);
  assert.equal(activeIdentity().productName, upstream.productName);
  assert.deepEqual(contract.reservedIdentifierPrefixes, [upstream.identifier]);
  assert.equal(formalNexusIdentity(contract).identifier, "dev.worlt.argusnexus");
});

test("installer metadata follows the active identity without enabling Nexus", () => {
  const metadata = installerMetadata();
  const manifest = JSON.parse(readFileSync("resources/app.json", "utf8"));
  assert.equal(metadata.productName, manifest.productName);
  assert.equal(metadata.identityKind, "upstream");
  assert.equal(metadata.publisher, manifest.publisher);
  assert.equal(metadata.installationDirectory, manifest.productName);
  assert.equal(metadata.artifactPrefix, manifest.productName);
  assert.match(metadata.uninstallKey, /\\Argus$/u);
  assert.equal(contract.activeIdentitySource, "upstreamManifest");
});

test("installer metadata derives all registration identities from the active Nexus contract", () => {
  const root = fs.mkdtempSync(join(os.tmpdir(), "nexus-installer-identity-"));
  try {
    fs.mkdirSync(join(root, "resources"), { recursive: true });
    fs.copyFileSync("resources/app.json", join(root, "resources/app.json"));
    const nexusContract = {
      ...contract,
      activeIdentitySource: "nexus",
      productName: "Argus Nexus",
      publisher: "Argus Nexus contributors",
      formalIdentifier: "dev.worlt.argusnexus",
      installationDirectory: "Argus Nexus",
    };
    fs.writeFileSync(join(root, "resources/nexus-identity.json"), JSON.stringify(nexusContract));
    const metadata = installerMetadata(root);
    assert.equal(metadata.productName, "Argus Nexus");
    assert.equal(metadata.identityKind, "nexus");
    assert.equal(metadata.publisher, "Argus Nexus contributors");
    assert.equal(metadata.identifier, "dev.worlt.argusnexus");
    assert.equal(metadata.installationDirectory, "Argus Nexus");
    assert.equal(metadata.uninstallKey, "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Argus Nexus");
    assert.equal(metadata.manufacturerRootKey, "Software\\Argus Nexus contributors");
    assert.equal(metadata.manufacturerKey, "Software\\Argus Nexus contributors\\Argus Nexus");
    assert.equal(metadata.artifactPrefix, "Argus Nexus");
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("formal, development and test profiles derive distinct identities and capabilities", () => {
  const formal = formalNexusIdentity(contract);
  const development = developmentNexusIdentity("D:/Projects/Argus/src-gpui", contract);
  const testProfile = testNexusIdentity("fixture-1", contract);

  assert.equal(formal.kind, "formal");
  assert.equal(formal.serviceName, "ArgusNexusPrivileged");
  assert.equal(formal.servicePipe, String.raw`\\.\pipe\ArgusNexus.Privileged.v1`);
  assert.equal(formal.installationDirectory, "Argus Nexus");
  assert.deepEqual(formal.protectedRootComponents, ["Argus Nexus Privileged"]);

  assert.equal(development.identifier, "dev.worlt.argusnexus.devbuild.2d4d646ed1c5");
  assert.equal(development.serviceName, "ArgusNexusPrivilegedDev.2d4d646ed1c5");
  assert.equal(
    development.servicePipe,
    String.raw`\\.\pipe\ArgusNexus.Privileged.Dev.2d4d646ed1c5.v1`,
  );
  assert.equal(development.installationDirectory, null);
  assert.deepEqual(development.protectedRootComponents, ["Argus Nexus Privileged Dev", "2d4d646ed1c5"]);

  assert.equal(testProfile.identifier, "dev.worlt.argusnexus.test.fixture-1");
  assert.equal(testProfile.serviceName, null);
  assert.equal(testProfile.servicePipe, null);
  assert.equal(testProfile.installationDirectory, null);
  assert.equal(testProfile.protectedRootComponents, null);
});

test("Node test identities use only the active product prefix", () => {
  const active = activeIdentity().identifier;
  const identifier = testIdentifier("ui.fixture");
  const otherProduct = active === contract.formalIdentifier
    ? contract.reservedIdentifierPrefixes[0]
    : contract.formalIdentifier;
  assert.equal(identifier, `${active}.test.ui.fixture`);
  assert.equal(isActiveTestIdentifier(identifier), true);
  assert.equal(isActiveTestIdentifier(`${active.toUpperCase()}.test.ui.fixture`), false);
  assert.equal(isActiveTestIdentifier(`${otherProduct}.test.ui.fixture`), false);
});

test("profile paths use only the supplied fictional roots", () => {
  const roots = {
    roaming: "C:/Fixtures/Roaming",
    local: "C:/Fixtures/Local",
    programFiles: "C:/Fixtures/Program Files",
    testDataRoot: "C:/Fixtures/Test Root",
  };

  const formal = deriveNexusPaths("dev.worlt.argusnexus", roots, contract);
  assert.equal(formal.roaming, join(resolve(roots.roaming), "dev.worlt.argusnexus"));
  assert.equal(formal.local, join(resolve(roots.local), "dev.worlt.argusnexus"));
  assert.equal(formal.history, join(resolve(roots.local), "dev.worlt.argusnexus", "history"));
  assert.equal(formal.installation, join(resolve(roots.programFiles), "Argus Nexus"));
  assert.equal(formal.protectedRoot, join(resolve(roots.programFiles), "Argus Nexus Privileged"));

  const development = deriveNexusPaths(
    "dev.worlt.argusnexus.devbuild.2d4d646ed1c5",
    roots,
    contract,
  );
  assert.equal(development.installation, null);
  assert.equal(
    development.protectedRoot,
    join(resolve(roots.programFiles), "Argus Nexus Privileged Dev", "2d4d646ed1c5"),
  );

  const testProfile = deriveNexusPaths("dev.worlt.argusnexus.test.fixture-1", roots, contract);
  assert.equal(
    testProfile.roaming,
    join(resolve(roots.testDataRoot), "APPDATA", "dev.worlt.argusnexus.test.fixture-1"),
  );
  assert.equal(
    testProfile.local,
    join(resolve(roots.testDataRoot), "LOCALAPPDATA", "dev.worlt.argusnexus.test.fixture-1"),
  );
  assert.equal(testProfile.installation, null);
  assert.equal(testProfile.protectedRoot, null);
});

test("Nexus identity parsing rejects Argus identities and malformed profile overrides", () => {
  for (const identifier of [
    "dev.argus.taskmanager",
    "dev.argus.taskmanager.devbuild.2d4d646ed1c5",
    "dev.argus.taskmanager.test.fixture-1",
    "dev.worlt.argusnexus.devbuild.short",
    "dev.worlt.argusnexus.test.bad_tag",
    "dev.worlt.otherproduct.test.fixture-1",
  ]) {
    assert.equal(nexusIdentityForIdentifier(identifier, contract), null);
  }
  assert.equal(testNexusIdentity("fixture/1", contract), null);
  assert.equal(testNexusIdentity("", contract), null);
  assert.equal(testNexusIdentity("startup.abcdef12", contract).kind, "test");
});

test("runtime overrides remain within the active product and test profile", () => {
  const active = "dev.argus.taskmanager";
  assert.equal(
    runtimeIdentifierIsValid(
      "dev.argus.taskmanager.devbuild.2d4d646ed1c5",
      active,
      { testMode: false, developmentBuild: true },
      contract,
    ),
    true,
  );
  assert.equal(
    runtimeIdentifierIsValid(
      "dev.argus.taskmanager.test.fixture-1",
      active,
      { testMode: true, developmentBuild: false },
      contract,
    ),
    true,
  );
  assert.equal(
    runtimeIdentifierIsValid(
      "dev.worlt.argusnexus",
      active,
      { testMode: false, developmentBuild: true },
      contract,
    ),
    false,
  );
  assert.equal(
    runtimeIdentifierIsValid(
      "dev.argus.taskmanager",
      active,
      { testMode: false, developmentBuild: true },
      contract,
    ),
    false,
  );
  assert.equal(
    runtimeIdentifierIsValid(
      "dev.argus.taskmanager.devbuild.2d4d646ed1c5",
      active,
      { testMode: true, developmentBuild: true },
      contract,
    ),
    false,
  );
});
