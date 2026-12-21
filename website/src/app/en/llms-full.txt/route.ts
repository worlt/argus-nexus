import { markdownBody } from "@/lib/docs-en";
import { chapterPages, englishStable, origin } from "@/lib/site";
import { englishPathOf, englishSource } from "@/lib/source-en";

export const dynamic = "force-static";

export async function GET() {
  const pages = new Map(
    englishSource.getPages().filter((page) => page.slugs[0] !== "dev").map((page) => [page.data.source, page]),
  );
  const parts = [
    "# Argus Nexus documentation in English\n\n> English translation draft based on the current documentation. The stable section may contain changes newer than the latest release.",
  ];
  for (const item of englishStable.nav.flatMap((group) => chapterPages(group.items))) {
    const page = pages.get(item.file);
    if (page) parts.push(`# ${page.data.heading}\n\n${origin + englishPathOf(page)}\n\n${(await markdownBody(page)).trim()}`);
  }
  return new Response(parts.join("\n\n---\n\n") + "\n", {
    headers: { "Content-Type": "text/plain; charset=utf-8" },
  });
}
