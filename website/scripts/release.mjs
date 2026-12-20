// Build release metadata from published Argus Nexus GitHub Releases.
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { websiteRoot } from "./paths.mjs";

export const repo = "https://github.com/worlt/argus-nexus";
export const repoSlug = "worlt/argus-nexus";
export const origin = process.env.NEXUS_WEBSITE_ORIGIN
  ? process.env.NEXUS_WEBSITE_ORIGIN
  : process.env.VERCEL_PROJECT_PRODUCTION_URL
    ? "https://" + process.env.VERCEL_PROJECT_PRODUCTION_URL
    : process.env.VERCEL_URL
      ? "https://" + process.env.VERCEL_URL
      : "http://localhost:4321";
export const downloadOrigin = "";
export const feedOrigin = "";
export const assetLimit = 25 * 1024 * 1024;
const versionPattern =
  /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-[0-9A-Za-z]+(?:[.-][0-9A-Za-z]+)*)?$/;

const normalizeAssetName = (name) => name.replace(/ /g, ".");

export function filenames(version, hasArm64 = false) {
  if (!versionPattern.test(version))
    throw Error(`Invalid release version: ${version}`);
  const base = {
    installer: `Argus.Nexus_${version}_x64-setup.exe`,
    portable: `Argus.Nexus_${version}_x64.exe`,
  };
  if (!hasArm64) return base;
  return {
    ...base,
    installerArm64: `Argus.Nexus_${version}_arm64-setup.exe`,
    portableArm64: `Argus.Nexus_${version}_arm64.exe`,
  };
}

export function readChecksums(text, names) {
  const checksums = new Map();
  for (const line of text.trim().split(/\r?\n/)) {
    const match = /^([a-f0-9]{64}) [ *]([^/\\]+)$/i.exec(line);
    if (!match) throw Error("Invalid release checksum");
    const raw = match[2];
    const normalized = normalizeAssetName(raw);
    if (checksums.has(normalized))
      throw Error("Duplicate release checksum");
    checksums.set(raw, match[1].toLowerCase());
    checksums.set(normalized, match[1].toLowerCase());
  }
  for (const name of names) {
    if (!checksums.has(name) && !checksums.has(normalizeAssetName(name)))
      throw Error(`Missing checksum for ${name}`);
  }
  return checksums;
}

async function response(url) {
  for (let attempt = 0; attempt < 3; attempt++) {
    let res;
    try {
      res = await fetch(url, {
        headers: {
          "user-agent": "argus-nexus website builder",
          ...(new URL(url).origin === "https://api.github.com" && process.env.GITHUB_TOKEN
            ? { authorization: `Bearer ${process.env.GITHUB_TOKEN}` }
            : {}),
        },
        signal: AbortSignal.timeout(30000),
      });
    } catch (error) {
      if (attempt === 2)
        throw Error(`Network error fetching ${url}`, { cause: error });
    }
    if (res?.ok) return res;
    if (res) {
      await res.body?.cancel();
      if (attempt === 2 || (res.status !== 429 && res.status < 500))
        throw Error(`${res.status} fetching ${url}`);
    }
    await delay(500 * 2 ** attempt);
  }
}

async function smallText(url) {
  const res = await response(url);
  const parts = [];
  let length = 0;
  for await (const part of res.body) {
    length += part.length;
    if (length > 2 * 1024 * 1024) throw Error(`Metadata exceeds 2 MiB: ${url}`);
    parts.push(part);
  }
  return Buffer.concat(parts).toString("utf8");
}

// Public figures of the repository for the home page: stars, forks, published
// releases and how often their executables were downloaded from GitHub.
export async function repositoryStats() {
  const [info, releases] = await Promise.all(
    ["", "/releases?per_page=100"].map(async (path) =>
      JSON.parse(await smallText(`https://api.github.com/repos/${repoSlug}` + path)),
    ),
  );
  const published = releases.filter((r) => !r.draft);
  const stats = {
    stars: info.stargazers_count,
    forks: info.forks_count,
    releases: published.filter((r) => !r.prerelease).length,
    downloads: published
      .flatMap((r) => r.assets)
      .filter((a) => a.name.endsWith(".exe"))
      .reduce((sum, a) => sum + a.download_count, 0),
    checked: new Date().toISOString(),
  };
  if (Object.values(stats).some((v) => v === undefined || Number.isNaN(v)))
    throw Error("Unexpected GitHub repository data");
  return stats;
}

async function fallbackRelease() {
  const release = JSON.parse(
    await readFile(join(websiteRoot, "src/data/release-fallback.json"), "utf8"),
  );
  release.fallback = true;
  release.downloads = [{ version: release.version, files: release.files }];
  return release;
}

// Fetch the latest published Argus Nexus release directly from GitHub Releases,
// falling back to the checked-in snapshot when offline or rate-limited.
export async function fetchNexusRelease() {
  try {
    const release = JSON.parse(
      await smallText(`https://api.github.com/repos/${repoSlug}/releases/latest`),
    );
    const tag = release.tag_name;
    const version = tag?.slice(1);
    if (
      !tag?.startsWith("v") ||
      !versionPattern.test(version) ||
      tag.includes("-") ||
      release.draft ||
      release.prerelease
    ) {
      throw Error("Invalid latest stable release");
    }
    const assets = new Map(
      (release.assets ?? []).map((asset) => [normalizeAssetName(asset.name), asset]),
    );
    const manifestAssets = Object.fromEntries(
      await Promise.all(
        ["latest", "beta"].map(async (channel) => {
          const asset = assets.get(`${channel}.json`);
          if (!asset) throw Error(`Missing ${channel} update manifest`);
          const manifest = JSON.parse(await smallText(asset.browser_download_url));
          if (manifest.version !== version)
            throw Error(`${channel} update manifest does not match ${tag}`);
          for (const [platform, item] of Object.entries(manifest.platforms ?? {})) {
            if (!item?.url || !item.signature)
              throw Error(`Incomplete ${channel} signature metadata for ${platform}`);
            if (item.pqSignature !== undefined && typeof item.pqSignature !== "string")
              throw Error(`Invalid ${channel} post-quantum signature for ${platform}`);
          }
          return [channel, manifest];
        }),
      ),
    );
    const hasArm64 =
      assets.has(normalizeAssetName(`Argus.Nexus_${version}_arm64-setup.exe`)) &&
      assets.has(normalizeAssetName(`Argus.Nexus_${version}_arm64.exe`));
    const names = filenames(version, hasArm64);
    const sumsAsset = assets.get("SHA256SUMS.txt");
    const checksums = sumsAsset
      ? readChecksums(
          await smallText(sumsAsset.browser_download_url),
          Object.values(names),
        )
      : new Map();
    const files = Object.fromEntries(
      Object.entries(names).map(([kind, expectedName]) => {
        const asset = assets.get(normalizeAssetName(expectedName));
        if (!asset) throw Error(`Missing release asset: ${expectedName}`);
        const sha256 = checksums.get(asset.name) ?? checksums.get(normalizeAssetName(expectedName)) ?? asset.digest?.replace(/^sha256:/i, "") ?? "";
        if (!/^[0-9a-f]{64}$/i.test(sha256))
          throw Error(`Missing SHA-256 metadata for ${asset.name}`);
        return [
          kind,
          {
            name: asset.name,
            size: asset.size,
            sha256,
            url: asset.browser_download_url,
            upstream: asset.browser_download_url,
          },
        ];
      }),
    );
    return {
      available: true,
      version,
      tag,
      published: release.published_at,
      beta: version,
      files,
      downloads: [{ version, files }],
      channels: manifestAssets,
      fallback: false,
    };
  } catch (error) {
    console.warn(
      `[website] Falling back to checked-in Nexus release metadata: ${error.message}`,
    );
    return fallbackRelease();
  }
}

export const buildRelease = fetchNexusRelease;
