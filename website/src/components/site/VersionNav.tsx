"use client";
import { useEffect, useRef, useState, type MouseEvent } from "react";
import { landOn } from "./HashLanding";

// The changelog's version index: it follows the release being read, the last
// one whose top has passed the upper third of the window.
export function VersionNav({
  label,
  versions,
}: {
  label: string;
  versions: { id: string; version: string; date: string; note?: string; kinds: string; source: "argus" | "nexus"; sourceLabel: string }[];
}) {
  const [current, setCurrent] = useState(versions[0]?.id);
  const going = useRef<string | null>(null);
  const cleanupGoing = useRef<(() => void) | null>(null);

  useEffect(() => {
    let frame = 0;
    const nodes: [string, HTMLElement][] = [];
    for (const v of versions) {
      const el = document.getElementById(v.id);
      if (el) nodes.push([v.id, el]);
    }
    nodes.sort((a, b) => (a[1].compareDocumentPosition(b[1]) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1));
    const update = () => {
      frame = 0;
      if (going.current) return;
      const line = innerHeight / 3;
      let reading: string | undefined;
      for (const [id, el] of nodes) {
        if (el.hidden) continue;
        reading ??= id;
        if (el.getBoundingClientRect().top <= line) reading = id;
        else break;
      }
      if (reading) setCurrent(reading);
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(update);
    };
    update();
    addEventListener("scroll", schedule, { passive: true });
    addEventListener("resize", schedule, { passive: true });
    addEventListener("changelog-filter", schedule);
    return () => {
      cancelAnimationFrame(frame);
      removeEventListener("scroll", schedule);
      removeEventListener("resize", schedule);
      removeEventListener("changelog-filter", schedule);
      cleanupGoing.current?.();
    };
  }, [versions]);

  const go = (event: MouseEvent<HTMLAnchorElement>, id: string) => {
    const target = document.getElementById(id);
    if (!target || event.button || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    history.pushState(history.state, "", "#" + id);
    cleanupGoing.current?.();
    setCurrent(id);
    going.current = id;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    target.classList.remove("is-arrived");
    void target.offsetWidth;
    target.classList.add("is-arrived");
    // Older releases render only as they come into view (content-visibility in
    // pages.css), so the target moves while the page scrolls to it: landOn keeps
    // aiming until it rests in place. The index holds the chosen release until then.
    const done = () => {
      if (cleanupGoing.current === cancel) cleanupGoing.current = null;
      if (going.current === id) going.current = null;
    };
    const stop = landOn(target, still ? "auto" : "smooth", done);
    const cancel = () => {
      stop();
      done();
    };
    cleanupGoing.current = cancel;
  };
  const at = versions.findIndex((v) => v.id === current);
  const entry = (v: (typeof versions)[number], i: number) => (
    <li key={v.id} data-kinds={v.kinds} data-source={v.source}>
      <a
        href={"#" + v.id}
        aria-current={v.id === current ? "true" : undefined}
        data-read={i < at ? "" : undefined}
        onClick={(event) => go(event, v.id)}
      >
        <span className="cl-nav-version"><b className="figures">v{v.version}</b><small className="cl-nav-source">{v.sourceLabel}</small></span>
        <span className="cl-nav-date">{v.date}</span>
        {v.note && <small className="cl-nav-note">{v.note}</small>}
      </a>
    </li>
  );
  return (
    <nav className="cl-nav" aria-label={label}>
      <strong className="cl-nav-label">{label}</strong>
      <ol>
        {versions.map(entry)}
      </ol>
    </nav>
  );
}
