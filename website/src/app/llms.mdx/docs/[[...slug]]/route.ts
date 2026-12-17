import { notFound } from "next/navigation";
import { markdownBody } from "@/lib/docs";
import { source } from "@/lib/source";
import { nexusPreview } from "@/lib/site";

export const revalidate = false;

// The Markdown of each document, for "Copy Markdown" and "View as Markdown".
export async function GET(_request: Request, { params }: { params: Promise<{ slug?: string[] }> }) {
  // The last segment is the appended "content.md".
  const slug = (await params).slug?.slice(0, -1);
  const page = source.getPage(slug);
  if (!page) notFound();
  if (nexusPreview) return new Response(
    "# Argus Nexus upstream materials\n\nThe inherited Argus documentation is retained in the repository and is not published as Nexus guidance until reviewed. See the repository's UPSTREAM.md and LICENSE for source and license notices. No Nexus application has been released.\n",
    { headers: { "Content-Type": "text/markdown; charset=utf-8" } },
  );
  return new Response("# " + page.data.heading + "\n\n" + (await markdownBody(page)), {
    headers: { "Content-Type": "text/markdown; charset=utf-8" },
  });
}

export function generateStaticParams() {
  return source.getPages().map((page) => ({ slug: [...page.slugs, "content.md"] }));
}
