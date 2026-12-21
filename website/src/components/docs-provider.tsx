"use client";
import { RootProvider } from "fumadocs-ui/provider/next";
import { useEffect, type ReactNode } from "react";
import { chineseDocsLabels } from "@/lib/document-labels";
import { DocsProseDelegate } from "./docs-prose-delegate";
import { useSiteSearch } from "./provider";
import DocsSearch from "./search-dialog";
import { DocsLink } from "./site/DocsLink";

const DOCS_THEME = {
  attribute: ["class", "data-theme"] as ["class", "data-theme"],
  storageKey: "argus-theme",
  defaultTheme: "system",
  enableSystem: true,
  disableTransitionOnChange: false,
  hotKey: false as const,
};
// Mount DocsSearch directly inside /docs/** (where @base-ui/react and fumadocs-ui
// are already loaded) so Base UI's `dialogHandle` is always bound to `<Dialog.Root>`
// and clicking the sidebar "搜索文档" trigger opens the dialog immediately.
const DOCS_SEARCH = { SearchDialog: DocsSearch };
const DOCS_COMPONENTS = { Link: DocsLink };
const englishDocsLabels: Record<string, string> = {
  "Back to Home(404 not found page)": "Back to Home",
  "Close Search(search dialog)(aria-label)": "Close search",
  "Close Sidebar(aria-label)": "Close sidebar",
  "Close Sidebar(sidebar)(aria-label)": "Close sidebar",
  "Close(image zoom)(aria-label)": "Close",
  "Collapse Sidebar(sidebar)(aria-label)": "Collapse sidebar",
  "Copied Anchor Link(heading anchor)(aria-label)": "Heading link copied",
  "Copied Markdown(page actions)": "Markdown copied",
  "Copied Text(code block)(aria-label)": "Copied",
  "Copy Anchor Link(heading anchor)(aria-label)": "Copy heading link",
  "Copy Markdown(page actions)": "Copy Markdown",
  "Copy Text(code block)(aria-label)": "Copy code",
  "Dark(theme switcher)(aria-label)": "Dark",
  "Edit on GitHub(edit page)": "Edit on GitHub",
  "Hide Sidebar(sidebar)": "Hide sidebar",
  "Last updated on(page footer)": "Last updated on",
  "Light(theme switcher)(aria-label)": "Light",
  "Next Page(pagination)": "Next page",
  "No Headings(table of contents)": "No headings",
  "No results found(search dialog)": "No results found",
  "On this page(table of contents)": "On this page",
  "Open Search(search trigger)(aria-label)": "Search documentation",
  "Open Sidebar(aria-label)": "Open sidebar",
  "Open Sidebar(sidebar)(aria-label)": "Open sidebar",
  "Open in GitHub(page actions)": "View on GitHub",
  "Open(page actions)": "Open",
  "Options(aria-label)": "Options",
  "Page Not Found(404 not found page)": "Page not found",
  "Previous Page(pagination)": "Previous page",
  "Search failed(search dialog)": "Search failed",
  "Search(search dialog)(placeholder)": "Search documentation",
  "Search... (search dialog)(placeholder)": "Search documentation...",
};

// Mounts Fumadocs' RootProvider strictly inside /docs/** so marketing pages
// never download @base-ui/react or fumadocs-ui on initial load.
export function DocsProvider({ children, lang = "zh" }: { children: ReactNode; lang?: "zh" | "en" }) {
  const { setDocsOwned } = useSiteSearch();
  useEffect(() => {
    setDocsOwned(true);
    return () => setDocsOwned(false);
  }, [setDocsOwned]);
  return (
    <RootProvider theme={DOCS_THEME} search={DOCS_SEARCH} components={DOCS_COMPONENTS} i18n={lang === "en" ? { locale: "en", translations: englishDocsLabels } : { locale: "zh", translations: chineseDocsLabels }}>
      <DocsProseDelegate />
      {children}
    </RootProvider>
  );
}
