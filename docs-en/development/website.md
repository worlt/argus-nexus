# Website and releases

This page describes the Argus Nexus website's content sources, static build, local preview, and checks. The site source is in [`website/`](../../website/) and uses Next.js static export with Fumadocs documentation components. It presents the Nexus GitHub repository and releases. Upstream Argus domains, contact routes, release manifests, and Cloudflare projects must not be reused as Nexus services.

## Pages and content sources

| Content | Source |
| --- | --- |
| Localized home, download, changelog, and policy pages | `website/src/` and `website/src/locales/` |
| Stable Chinese documentation at `/docs/` | `docs/` from the current stable tag |
| Development Chinese documentation at `/docs/dev/` | The local worktree, pinned to a selected commit in CI with `ARGUS_DOCS_DEV_REF` |
| English documentation at `/en/docs/` and `/en/docs/dev/` | English translation drafts in `docs-en/`; historical English translations are not present in release tags |
| Release version, download URLs, sizes, and SHA-256 hashes | GitHub Releases and `SHA256SUMS.txt` in `worlt/argus-nexus` |
| Home-page interaction timing and conditions | `website/src/data/`; confirm the tested product and date are applicable to Nexus before presenting results |

The build reads the stable update manifest from Nexus GitHub Releases and links installers directly to their release assets. When the network is unavailable, it uses `website/src/data/release-fallback.json` and prints a warning. Verify the public release version, asset names, sizes, and SHA-256 values before updating that snapshot.

The home-page demo uses fictional processes and readings. Do not describe demo values as live collection. Performance comparisons must show the measurement date, app version, test device, and timing conditions. Historical measurements of upstream Argus do not establish current Nexus performance.

The English stable documentation is a translation draft generated from the current `docs-en/` snapshot. It can contain material newer than the stable Chinese edition. The page calls this out, and the draft should not be presented as a release-matched translation until historical English sources are reviewed and maintained.

## Product name

Use Argus Nexus for current product descriptions, instructions, and demo window text. Keep Argus when referring to the upstream project, historical releases, or imported data, including Argus v0.8.0, Argus 0.3.4, and Argus data import.

Commands, filenames, paths, configuration keys, and protocol names must match the implementation. Preserve technical identifiers such as `argus-core`, `ARGUS_*`, `ArgusPrivileged`, and `Argus Privileged`. When demo copy changes, update `replica/i18n/en.ts`, `replica/i18n/catalog-map.json`, and the seven `src/locales/` catalogs together.

## Local development and build

On Windows, run `start-website.bat` from the repository root. The default development address is `http://localhost:4321`. After editing pages, components, styles, or Markdown under `docs/` or `docs-en/`, check the affected pages and viewport sizes. The dev server maps worktree documentation to the development routes.

From the repository root, run:

```powershell
pnpm install --frozen-lockfile
pnpm site:build
pnpm site:check
```

Or from the website package:

```powershell
pnpm --dir website build
pnpm --dir website check
pnpm --dir website check:vercel
```

Build output is in `target/official-web/dist/`. Both checks validate TypeScript, website locales, and download tests against a static build. `check:vercel` does not verify a live deployment.

Run `pnpm --dir website check:browser http://127.0.0.1:4321` to inspect home-page interactions, theme and language memory, document navigation, and search in a separate headless browser. Screenshots are saved to `target/official-web/review/`. Set `CHROME_PATH` to an independently installed Chrome or Edge when needed. After changing shared layout, navigation, theme, or responsive behavior, review the screenshots and record the result.

## Download verification

Website checks read installer and portable download URLs, sizes, and SHA-256 values from Nexus GitHub Release metadata, and validate signature fields in the stable and beta manifests. Download URLs must point to release assets for `worlt/argus-nexus`. Static checks cover generated HTML, internal links, and anchors. Public download-byte verification in `website/scripts/verify-downloads.mjs` requires network access.

Do not add empty download redirect rules, invent mirror assets, or change expected release values just to pass a static check. When the release asset or manifest format changes, verify it against the GitHub Release and the app's update client, then add matching fixtures and tests.

## Deployment boundaries

Production deployment must use Nexus hosting resources that have been configured and verified for this project. `.github/workflows/website.yml` still contains a multi-service Cloudflare deployment path, and `website/cloudflare/` includes upstream Argus domains and service identifiers. That path is not a verified Nexus production configuration and must not be enabled or run until a separate domain, Cloudflare project, token permissions, and service names are confirmed.

The website GitHub Actions job is controlled by the `NEXUS_WEBSITE_ENABLED` repository variable and requires corresponding credentials. A successful local build or static check does not prove a live deployment. Follow the repository and `.github/AGENTS.md` instructions before pushing, releasing, or deploying.

## Search and machine-readable content

The build generates `sitemap.xml`, documentation search indexes by language and edition, `llms.txt`, `llms-full.txt`, and Markdown copies of document pages. English Markdown and full-document outputs use the English drafts. Keep page text, links, canonical addresses, and update dates consistent with the source. When adding an interactive section, check its Markdown output so simulated interface state is not described as a real product capability.

## Contact and package feeds

The Nexus website does not publish upstream Argus contact addresses or package feeds. Public feedback uses Nexus GitHub Issues and Discussions, and security reports use the repository's GitHub Security Advisories. Verify Nexus-specific services and hosting before adding email addresses, package feeds, or mirrors.
