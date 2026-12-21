import { Callout } from "fumadocs-ui/components/callout";
import { Card, Cards } from "fumadocs-ui/components/card";
import {
  DocsBody,
  DocsPage,
  EditOnGitHub,
  MarkdownCopyButton,
  ViewOptionsPopover,
} from "fumadocs-ui/layouts/spacious/page";
import defaultMdxComponents from "fumadocs-ui/mdx";
import { BookOpen, Code, Compass, Layers, Map, Palette, TriangleAlert } from "lucide-react";
import type { Metadata } from "next";
import { notFound } from "next/navigation";
import { Children, type ComponentProps, type FC, type ReactNode } from "react";
import { DocsBlockquote } from "@/components/docs-blockquote";
import {
  articleSchema,
  breadcrumbSchema,
  canonicalPath,
  editionOf,
  editionSummary,
  markdownUrl,
  pageDescription,
  pageTitle,
  resolveHref,
} from "@/lib/docs-en";
import { previewImage } from "@/lib/page";
import { development, englishDevelopment, englishStable, jsonLd, nexusPreview, origin, repo, stable } from "@/lib/site";
import { englishPathOf as pathOf, englishSource as source } from "@/lib/source-en";

type Props = { params: Promise<{ slug?: string[] }> };

const date = (value: string) => {
  const [year, month, day] = value.split("-").map(Number);
  return new Intl.DateTimeFormat("en", { dateStyle: "long", timeZone: "UTC" }).format(new Date(Date.UTC(year, month - 1, day)));
};

// The chapters of docs/README.md on the documentation home.
const chapters: Record<string, { icon: FC; text: string }> = {
  "Getting started": { icon: Compass, text: "Project background, setup, installation, updates, and a comparison with Windows Task Manager." },
  "User guide": { icon: BookOpen, text: "How to use each page, background mode, shortcuts, settings, and metric definitions." },
  "Development guide": { icon: Code, text: "Development setup, builds, performance measurement, releases, and code signing." },
  Architecture: { icon: Layers, text: "Responsibilities and boundaries of the collection layer, host, privileged service, and interface." },
  Design: { icon: Palette, text: "Design principles for charts, the window, and global shortcuts." },
};
const others: Record<string, FC> = { Roadmap: Map, "Known issues": TriangleAlert };
const Link = defaultMdxComponents.a;

// Headings, code blocks, tables, images and links are Fumadocs' own, as on
// fumadocs.dev (a copy of their markup measured no smaller and no faster).
const baseMdxComponents = {
  ...defaultMdxComponents,
  blockquote: DocsBlockquote,
  Callout,
  Card,
  Cards,
  // <picture> in the documents (source.ts): the image for the light
  // theme, then the one for the dark theme.
  Picture: ({ children }: { children?: ReactNode }) => {
    const [light, dark] = Children.toArray(children);
    return (
      <>
        <div className="dark:hidden">{light}</div>
        <div className="hidden dark:block">{dark}</div>
      </>
    );
  },
};

export default async function Page({ params }: Props) {
  const page = source.getPage((await params).slug);
  if (!page) notFound();
  const edition = editionOf(page);
  const home = page.data.source === "docs/README.md";
  // The documentation index renders chapter cards rather than the compiled MDX body.
  const loaded = home ? null : await page.data.load();
  const MDX = loaded?.body;
  const toc = loaded?.toc ?? [];
  // Load @base-ui/react/accordion only on the 6 pages that actually contain <details>.
  const disclosures =
    !home && page.data.disclosures ? await import("fumadocs-ui/components/accordion") : null;

  return (
    <DocsPage toc={toc} className={toc.length > 0 ? "layout:[--fd-toc-width:--spacing(76)]" : undefined}>
      <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: jsonLd(breadcrumbSchema(page)) }} />
      {!home && (
        <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: jsonLd(articleSchema(page)) }} />
      )}
      {/* Earlier links to the page used GitHub's fragment for the title. */}
      <span id={page.data.anchor} />
      <h1 className="text-[1.75em] font-semibold">
          {home ? "Argus Nexus Documentation" : page.data.heading}
      </h1>
      {home && (
        <p className="mb-2 text-lg text-fd-muted-foreground">
          {editionSummary(edition)}
        </p>
      )}
      {!home && (
        <div className="mb-6 flex flex-row flex-wrap items-center gap-2 border-b pb-6">
          <MarkdownCopyButton markdownUrl={markdownUrl(page)} />
          <ViewOptionsPopover
            markdownUrl={markdownUrl(page)}
            githubUrl={repo + "/blob/" + edition.ref + "/" + page.data.source}
            pageUrl={origin + pathOf(page)}
          />
        </div>
      )}
      <DocsBody className="docs-prose flex-1 text-fd-foreground/90">
        {/* The home's introduction only names the chapters the cards show. */}
        {!home && MDX && (
          <MDX
            components={{
              ...baseMdxComponents,
              a: (props: ComponentProps<"a">) => (
                <Link {...props} href={resolveHref(edition, page.data.source, props.href)} />
              ),
              ...(disclosures && { Accordion: disclosures.Accordion, Accordions: disclosures.Accordions }),
            }}
          />
        )}
        {home && (
          <>
            {/* Fumadocs' cards title themselves with h3: a heading for each
                group, for screen readers only, keeps the outline from jumping
                from the page's h1 while the page looks as on fumadocs.dev. */}
            <h2 className="sr-only">Documentation chapters</h2>
            <Cards>
              {edition.nav
                .filter((group) => group.label in chapters)
                .map((group) => {
                  const Icon = chapters[group.label].icon;
                  return (
                    <Card key={group.label} icon={<Icon />} title={group.label} href={group.items[0].path}>
                      {chapters[group.label].text}
                    </Card>
                  );
                })}
            </Cards>
            <Callout title={edition === development ? "You are reading the English development draft" : "English translation draft"}>
              {edition === development ? (
                <>
                  This draft follows the main branch and may include unreleased changes. For the released software, see the
                  <Link href="/docs/"> Simplified Chinese documentation</Link>.
                </>
              ) : (
                <>
                  This translation is based on the current English draft. It may include changes newer than the stable release. For current development changes, see
                  <Link href={development.base}> the English development draft</Link>. Upstream attribution and licensing are in
                  <Link href={repo + "/blob/main/NOTICE.md"}> NOTICE.md</Link>.
                </>
              )}
            </Callout>
            <h2 className="sr-only">More pages</h2>
            <Cards>
              {edition.nav
                .filter((group) => !(group.label in chapters))
                .flatMap((group) => group.items)
                .map((item) => {
                  const Icon = others[item.label] ?? Map;
                  return <Card key={item.path} icon={<Icon />} title={item.label} href={item.path} />;
                })}
            </Cards>
          </>
        )}
      </DocsBody>
      <div className="flex flex-row flex-wrap items-center justify-between gap-4 empty:hidden">
        {page.data.updated && (
          <p className="text-sm text-fd-muted-foreground">Last updated {date(page.data.updated)}</p>
        )}
        {edition === development && <EditOnGitHub href={repo + "/edit/main/" + page.data.source} />}
      </div>
    </DocsPage>
  );
}

export function generateStaticParams() {
  return source.generateParams();
}

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const page = source.getPage((await params).slug);
  if (!page) notFound();
  const edition = editionOf(page);
  const chineseEdition = edition === englishDevelopment ? development : stable;
  const home = page.data.source === "docs/README.md";
  const title = pageTitle(page);
  const description = pageDescription(page);
  return {
    title: { absolute: title },
    description,
    alternates: {
      canonical: origin + canonicalPath(page),
      languages: {
        "en-US": origin + pathOf(page),
        "zh-CN": origin + (chineseEdition.routes[page.data.source] || chineseEdition.base),
      },
      // The same page as Markdown, for language models and other tools.
      types: home ? undefined : { "text/markdown": origin + markdownUrl(page) },
    },
    // A page's openGraph replaces the layout's, so the shared fields repeat here.
    openGraph: {
      type: home ? "website" : "article",
      siteName: "Argus Nexus",
      title,
      description,
      url: origin + pathOf(page),
    images: previewImage("en"),
    locale: "en_US",
      ...(!home && page.data.updated && { modifiedTime: page.data.updated }),
    },
  };
}
