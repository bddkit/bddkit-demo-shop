import { signal } from "@preact/signals";

/** The path of the page that is shown. */
export const path = signal(location.pathname);

/** Follows links of the shop without a load. The result stops that. */
export function start(): () => void {
  const read = () => {
    path.value = location.pathname;
  };
  const follow = (event: MouseEvent) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const link = (event.target as Element).closest("a");
    if (!link || link.target || link.hasAttribute("download") || link.origin !== location.origin) return;
    if (link.hash && link.pathname === location.pathname) return;
    event.preventDefault();
    history.pushState(null, "", link.href);
    read();
  };
  read();
  addEventListener("popstate", read);
  addEventListener("click", follow);
  return () => {
    removeEventListener("popstate", read);
    removeEventListener("click", follow);
  };
}
