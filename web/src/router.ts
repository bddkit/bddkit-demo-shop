import { batch, signal } from "@preact/signals";
import { useLayoutEffect } from "preact/hooks";

/** The path of the page that is shown, and its query: the filters and the page. */
export const path = signal(location.pathname);
export const search = signal(location.search);

/** Where a move to another page leaves the reader, once that page is there. */
let due: { y: number } | undefined;
/** The address that is shown, to tell a move from a change of filters. */
let shown = "";

/** Another path or another page of a list; other filters stay where they are. */
const place = () => `${location.pathname} ${new URLSearchParams(location.search).get("page") ?? "1"}`;

function read(y: number) {
  const next = place();
  if (next !== shown) due = { y };
  shown = next;
  batch(() => {
    path.value = location.pathname;
    search.value = location.search;
  });
}

/** Shows another address of the shop without a load. With `replace`, Back skips the one left. */
export function navigate(url: string, replace = false) {
  // The browser cannot restore a position in a page that is not drawn yet.
  history.replaceState({ y: scrollY }, "");
  history[replace ? "replaceState" : "pushState"](null, "", url);
  read(0);
}

/** A page calls this once what it shows is there: its heading takes the focus. */
export function useSettled(ready: boolean) {
  useLayoutEffect(() => {
    const heading = document.querySelector<HTMLElement>("main h1");
    if (!ready || !due || !heading) return;
    heading.tabIndex = -1;
    heading.focus({ preventScroll: true });
    scrollTo(0, due.y);
    due = undefined;
  });
}

/** Follows links of the shop without a load. The result stops that. */
export function start(): () => void {
  const popped = () => read(history.state?.y ?? 0);
  const follow = (event: MouseEvent) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const link = (event.target as Element).closest("a");
    if (!link || link.target || link.hasAttribute("download") || link.origin !== location.origin) return;
    if (link.hash && link.pathname === location.pathname) return;
    event.preventDefault();
    navigate(link.href);
  };
  // Where the reader is, for Back, Forward and a reload. Not while a page is still on its way.
  const keep = () => {
    if (!due) history.replaceState({ y: scrollY }, "");
  };
  history.scrollRestoration = "manual";
  shown = place();
  due = history.state?.y ? { y: history.state.y } : undefined;
  path.value = location.pathname;
  search.value = location.search;
  addEventListener("popstate", popped);
  addEventListener("click", follow);
  addEventListener("scrollend", keep);
  return () => {
    removeEventListener("popstate", popped);
    removeEventListener("click", follow);
    removeEventListener("scrollend", keep);
  };
}
