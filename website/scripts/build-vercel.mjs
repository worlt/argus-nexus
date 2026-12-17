// Vercel preview build with no upstream release, signing, mirror, or Cloudflare dependency.
process.env.NEXUS_WEBSITE_PREVIEW = "1";
await import("./build.mjs");
