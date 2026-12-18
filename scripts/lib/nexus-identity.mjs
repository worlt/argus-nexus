import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const workspace = resolve(dirname(fileURLToPath(import.meta.url)), "../..");

export function readIdentityContract(root = workspace) {
  const path = join(root, "resources", "nexus-identity.json");
  const contract = JSON.parse(readFileSync(path, "utf8"));
  assert.equal(contract.schemaVersion, 1, "unsupported identity schema");
  assert.equal(contract.workspaceHash.algorithm, "sha256", "unsupported workspace hash");
  assert.ok(contract.workspaceHash.hexLength > 0 && contract.workspaceHash.hexLength <= 64);
  assert.ok(["upstreamManifest", "nexus"].includes(contract.activeIdentitySource));
  assert.ok(validIdentifier(contract.formalIdentifier), "invalid Nexus formal identifier");
  assert.ok(!isReservedIdentifier(contract.formalIdentifier, contract), "Nexus formal identifier is reserved");
  return contract;
}

export function activeIdentity(root = workspace) {
  const contract = readIdentityContract(root);
  if (contract.activeIdentitySource === "nexus") {
    return {
      kind: "nexus",
      identifier: contract.formalIdentifier,
      productName: contract.productName,
    };
  }

  const manifest = JSON.parse(readFileSync(join(root, "resources", "app.json"), "utf8"));
  return {
    kind: "upstream",
    identifier: manifest.identifier,
    productName: manifest.productName,
  };
}

export function installerMetadata(root = workspace) {
  const contract = readIdentityContract(root);
  const manifest = JSON.parse(readFileSync(join(root, "resources", "app.json"), "utf8"));
  const active = activeIdentity(root);
  const mainBinaryName = active.kind === "nexus" ? "ArgusNexus.exe" : "argus.exe";
  const legacyBinaryName = active.kind === "nexus" ? "argus.exe" : null;
  if (active.kind === "nexus") {
    return {
      ...manifest,
      identityKind: active.kind,
      productName: contract.productName,
      publisher: contract.publisher,
      identifier: contract.formalIdentifier,
      installationDirectory: contract.installationDirectory,
      uninstallKey: "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\" + contract.productName,
      manufacturerRootKey: "Software\\" + contract.publisher,
      manufacturerKey: "Software\\" + contract.publisher + "\\" + contract.productName,
      artifactPrefix: contract.productName,
      mainBinaryName,
      legacyBinaryName,
    };
  }
  return {
    ...manifest,
    identityKind: active.kind,
    installationDirectory: manifest.productName,
    uninstallKey: "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\" + manifest.productName,
    manufacturerRootKey: "Software\\" + manifest.publisher,
    manufacturerKey: "Software\\" + manifest.publisher + "\\" + manifest.productName,
    artifactPrefix: manifest.productName,
    mainBinaryName,
    legacyBinaryName,
  };
}

export function workspaceHash(path, contract = readIdentityContract()) {
  const normalized = contract.workspaceHash.normalizeWindowsPaths ? path.replaceAll("\\", "/").toLowerCase() : path;
  return createHash("sha256")
    .update(normalized)
    .digest("hex")
    .slice(0, contract.workspaceHash.hexLength);
}

export function developmentIdentifier(root = workspace, release = activeIdentity(root).identifier, contract = readIdentityContract()) {
  const sourceDirectory = join(resolve(root), "src-gpui").replaceAll("\\", "/").toLowerCase();
  return `${release}.${contract.developmentMarker}.${workspaceHash(sourceDirectory, contract)}`;
}

export function validIdentifier(identifier) {
  return (
    identifier.length <= 128 &&
    identifier.includes(".") &&
    identifier.split(".").every((part) => part.length > 0 && /^[A-Za-z0-9_-]+$/.test(part))
  );
}

function isReservedIdentifier(identifier, contract) {
  const normalized = identifier.toLowerCase();
  return contract.reservedIdentifierPrefixes.some((prefix) => {
    const reserved = prefix.toLowerCase();
    return normalized === reserved || normalized.startsWith(`${reserved}.`);
  });
}

function hasProfileSuffix(identifier, baseIdentifier, marker) {
  const prefix = `${baseIdentifier}.${marker}.`;
  return identifier.toLowerCase().startsWith(prefix.toLowerCase()) ? identifier.slice(prefix.length) : null;
}

function validWorkspaceHash(hash, contract) {
  return hash.length === contract.workspaceHash.hexLength && /^[a-f0-9]+$/i.test(hash);
}

function validTestTag(tag, contract) {
  return (
    tag.length > 0 &&
    tag
      .split(".")
      .every((part) => part.length > 0 && [...part].every((character) => contract.testTagCharacters.includes(character)))
  );
}

export function nexusIdentityForIdentifier(identifier, contract = readIdentityContract()) {
  if (!validIdentifier(identifier) || isReservedIdentifier(identifier, contract)) return null;

  if (identifier.toLowerCase() === contract.formalIdentifier.toLowerCase()) {
    return {
      kind: "formal",
      identifier,
      serviceName: contract.service.formalName,
      servicePipe: contract.service.formalPipe,
      installationDirectory: contract.installationDirectory,
      protectedRootComponents: [contract.protectedRoot.formalDirectory],
    };
  }

  const workspaceHashValue = hasProfileSuffix(
    identifier,
    contract.formalIdentifier,
    contract.developmentMarker,
  );
  if (workspaceHashValue && validWorkspaceHash(workspaceHashValue, contract)) {
    return {
      kind: "development",
      identifier,
      workspaceHash: workspaceHashValue.toLowerCase(),
      serviceName: `${contract.service.developmentNamePrefix}${workspaceHashValue.toLowerCase()}`,
      servicePipe: `${contract.service.developmentPipePrefix}${workspaceHashValue.toLowerCase()}.${contract.service.pipeVersion}`,
      installationDirectory: null,
      protectedRootComponents: [contract.protectedRoot.developmentDirectoryPrefix, workspaceHashValue.toLowerCase()],
    };
  }

  const tag = hasProfileSuffix(identifier, contract.formalIdentifier, contract.testMarker);
  if (tag && validTestTag(tag, contract)) {
    return {
      kind: "test",
      identifier,
      testTag: tag,
      serviceName: null,
      servicePipe: null,
      installationDirectory: null,
      protectedRootComponents: null,
    };
  }

  return null;
}

export function formalNexusIdentity(contract = readIdentityContract()) {
  return nexusIdentityForIdentifier(contract.formalIdentifier, contract);
}

export function developmentNexusIdentity(workspacePath, contract = readIdentityContract()) {
  const identifier = `${contract.formalIdentifier}.${contract.developmentMarker}.${workspaceHash(workspacePath, contract)}`;
  return nexusIdentityForIdentifier(identifier, contract);
}

export function testNexusIdentity(tag, contract = readIdentityContract()) {
  if (!validTestTag(tag, contract)) return null;
  return nexusIdentityForIdentifier(`${contract.formalIdentifier}.${contract.testMarker}.${tag}`, contract);
}

export function testIdentifier(tag, root = workspace) {
  const contract = readIdentityContract(root);
  assert(validTestTag(tag, contract), "invalid test tag");
  return `${activeIdentity(root).identifier}.${contract.testMarker}.${tag}`;
}

export function isActiveTestIdentifier(identifier, root = workspace) {
  if (typeof identifier !== "string" || !validIdentifier(identifier)) return false;
  const contract = readIdentityContract(root);
  const active = activeIdentity(root);
  const tag = hasProfileSuffix(identifier, active.identifier, contract.testMarker);
  return tag !== null && validTestTag(tag, contract) && identifier === `${active.identifier}.${contract.testMarker}.${tag}`;
}

export function deriveNexusPaths(identifier, roots, contract = readIdentityContract()) {
  const identity = nexusIdentityForIdentifier(identifier, contract);
  assert(identity, "a valid Nexus identity is required");

  const roamingBase = identity.kind === "test" && roots.testDataRoot
    ? join(resolve(roots.testDataRoot), contract.testDataDirectories.roaming)
    : resolve(roots.roaming);
  const localBase = identity.kind === "test" && roots.testDataRoot
    ? join(resolve(roots.testDataRoot), contract.testDataDirectories.local)
    : resolve(roots.local);
  const roaming = join(roamingBase, identity.identifier);
  const local = join(localBase, identity.identifier);
  const history = join(local, contract.historyDirectory);
  const installation = identity.installationDirectory
    ? join(resolve(roots.programFiles), identity.installationDirectory)
    : null;
  const protectedRoot = identity.protectedRootComponents
    ? identity.protectedRootComponents.reduce((path, component) => join(path, component), resolve(roots.programFiles))
    : null;

  return { roaming, local, history, installation, protectedRoot };
}

export function runtimeIdentifierIsValid(identifier, baseIdentifier, { testMode, developmentBuild }, contract = readIdentityContract()) {
  if (!validIdentifier(identifier)) return false;
  if (testMode) {
    const tag = hasProfileSuffix(identifier, baseIdentifier, contract.testMarker);
    return tag !== null && validTestTag(tag, contract);
  }
  if (developmentBuild) {
    const hash = hasProfileSuffix(identifier, baseIdentifier, contract.developmentMarker);
    const tag = hasProfileSuffix(identifier, baseIdentifier, contract.testMarker);
    return (hash !== null && validWorkspaceHash(hash, contract)) || (tag !== null && validTestTag(tag, contract));
  }
  return identifier.toLowerCase() === baseIdentifier.toLowerCase();
}
