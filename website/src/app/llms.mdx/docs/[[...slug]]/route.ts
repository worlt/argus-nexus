import { notFound } from "next/navigation";
import { markdownBody } from "@/lib/docs";
import { source } from "@/lib/source";
import { englishSource } from "@/lib/source-en";
import { markdownBody as englishMarkdownBody } from "@/lib/docs-en";

export const revalidate = false;

// The Markdown of each document, for "Copy Markdown" and "View as Markdown".
export async function GET(_request: Request, { params }: { params: Promise<{ slug?: string[] }> }) {
  // The last segment is the appended "content.md".
  const requested = (await params).slug?.slice(0, -1) ?? [];
  const english = requested[0] === "en";
  const slug = english ? requested.slice(1) : requested;
  const page = english ? englishSource.getPage(slug) : source.getPage(slug);
  if (!page) notFound();
  return new Response("# " + page.data.heading + "\n\n" + (english ? await englishMarkdownBody(page) : await markdownBody(page)), {
    headers: { "Content-Type": "text/markdown; charset=utf-8" },
  });
}

export function generateStaticParams() {
  return [
    ...source.getPages().map((page) => ({ slug: [...page.slugs, "content.md"] })),
    ...englishSource.getPages().map((page) => ({ slug: ["en", ...page.slugs, "content.md"] })),
  ];
}
