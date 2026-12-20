import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import test from "node:test";
import { filenames, repo } from "../../website/scripts/release.mjs";
import { verifyLocalDownloads, verifyOnlineDownloads } from "../../website/scripts/verify-downloads.mjs";

const digest = (body) => createHash("sha256").update(body).digest("hex");

function fixture() {
  const version = "0.8.1";
  const files = Object.fromEntries(Object.entries(filenames(version, true)).map(([kind, name]) => {
    const body = Buffer.from(`Argus Nexus ${version} ${kind}`);
    const url = `${repo}/releases/download/v${version}/${name}`;
    return [kind, { name, size: body.length, sha256: digest(body), url, upstream: url, body }];
  }));
  const platforms = {};
  for (const [key, kind] of Object.entries({
    "windows-x86_64": "installer",
    "windows-x86_64-nsis": "installer",
    "windows-aarch64": "installerArm64",
    "windows-aarch64-nsis": "installerArm64",
  })) {
    platforms[key] = {
      url: files[kind].url,
      signature: "fixture-ed25519-signature",
      pqSignature: "fixture-ml-dsa-signature",
    };
  }
  const manifest = { version, platforms };
  return {
    release: {
      version,
      beta: version,
      tag: `v${version}`,
      files,
      downloads: [{ version, files }],
      channels: { latest: manifest, beta: manifest },
    },
  };
}

const quiet = { wait: async () => {}, report() {} };

test("direct GitHub release metadata and signed update manifests pass local verification without a mirror directory", async () => {
  const { release } = fixture();
  await verifyLocalDownloads("unused", release);
});

test("download verification checks every direct release asset against its SHA-256 and size", async () => {
  const { release } = fixture();
  const checked = [];
  await verifyOnlineDownloads(release, {
    ...quiet,
    request: async (url) => {
      const file = Object.values(release.files).find((item) => item.url === url);
      assert(file);
      checked.push(url);
      const response = new Response(file.body, { status: 200 });
      Object.defineProperty(response, "url", { value: url });
      return response;
    },
  });
  assert.equal(checked.length, Object.keys(release.files).length);
});

test("local verification rejects incomplete hashes, invalid routes, and missing signature metadata", async () => {
  const hashCase = fixture();
  hashCase.release.files.installer.sha256 = "invalid";
  await assert.rejects(verifyLocalDownloads("unused", hashCase.release), /Invalid checksum metadata/);

  const routeCase = fixture();
  routeCase.release.files.portable.url = "https://downloads.example.invalid/file.exe";
  await assert.rejects(verifyLocalDownloads("unused", routeCase.release), /Invalid GitHub release URL/);

  const signatureCase = fixture();
  delete signatureCase.release.channels.beta.platforms["windows-x86_64"].signature;
  await assert.rejects(verifyLocalDownloads("unused", signatureCase.release), /Missing (?:latest|beta) signature/);
});

test("offline fallback metadata still receives checksum and direct URL validation", async () => {
  const { release } = fixture();
  release.fallback = true;
  delete release.channels;
  await verifyLocalDownloads("unused", release);
});
