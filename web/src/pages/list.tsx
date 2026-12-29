// A category and the search. All that is chosen is in the address, so that Back
// and a shared link bring the same list.

import { useLayoutEffect, useRef, useState } from "preact/hooks";
import { DEPARTMENTS, useLoad, type Category, type List } from "../catalog";
import { navigate, useSettled } from "../router";
import { Loading, Message, NotFound, Plates, title, Unavailable } from "./parts";

const NO_FILTERS: Category["filters"] = [];

/** Fills two and three columns. */
const PER_PAGE = 18;

const SORTS = [
  ["name", "Name"],
  ["price", "Price, low first"],
  ["-price", "Price, high first"],
];

const LABELS: Record<string, string> = {
  author: "Author",
  brand: "Brand",
  color: "Colour",
  language: "Language",
  material: "Material",
  screen_size: "Screen size",
  size: "Size",
  warranty: "Warranty",
};

const PRICES = [
  ["price_min", "Price from, EUR"],
  ["price_max", "Price to, EUR"],
];

/** What the shop's API knows, out of the address: a shared link may carry more. */
function known(query: string) {
  return new URLSearchParams([...new URLSearchParams(query)].filter(([name, value]) => value && /^(q|sort|page|price_min|price_max|attr\..+)$/.test(name)));
}

const address = (base: string, params: URLSearchParams) => (params.size ? `${base}?${params}` : base);

function Filters({ base, params, filters }: { base: string; params: URLSearchParams; filters: Category["filters"] }) {
  const form = useRef<HTMLFormElement>(null);
  const summary = useRef<HTMLElement>(null);
  const isWide = () => globalThis.matchMedia?.("(min-width: 820px)").matches ?? true;
  const [wide] = useState(isWide);
  // What the panel has chosen, and the address without it.
  const chosen = [...params.keys()].filter((name) => /^(attr\.|price_)/.test(name));
  const without = new URLSearchParams([...params].filter(([name]) => name === "q" || name === "sort"));
  // The fields follow the address, also after Back.
  useLayoutEffect(() => {
    for (const field of form.current!.elements as unknown as HTMLInputElement[]) {
      const value = params.get(field.name);
      if (field.name) field.value = value && field.type === "number" ? String(Number(value) / 100) : (value ?? "");
    }
  }, [params.toString(), filters]);

  const apply = (event: Event) => {
    event.preventDefault();
    const next = new URLSearchParams(without);
    for (const [name, value] of new FormData(form.current!)) {
      const text = String(value);
      if (text) next.set(name, name.startsWith("price_") ? String(Math.round(Number(text) * 100)) : text);
    }
    next.sort();
    navigate(address(base, next));
    // A phone puts the panel away: the reader is left at it, above the list.
    if (isWide()) return;
    form.current!.closest("details")!.open = false;
    summary.current!.focus();
  };

  // The link goes away with what it cleared, so the focus goes to the panel first:
  // the button above the link, or the summary where the panel is closed or has one.
  const clearing = () => {
    const open = form.current!.closest("details")!.open;
    (open && isWide() ? form.current!.querySelector("button")! : summary.current!).focus();
  };

  return (
    <div class="filters">
      <details open={wide}>
        <summary ref={summary}>{chosen.length ? `Filters (${chosen.length})` : "Filters"}</summary>
        <form ref={form} onSubmit={apply} aria-label="Filters">
          {filters.map(({ name, values }) => (
            <label key={name}>
              {LABELS[name] ?? name}
              <select name={`attr.${name}`}>
                <option value="">Any</option>
                {values.map((value) => (
                  <option value={String(value)}>{value}</option>
                ))}
              </select>
            </label>
          ))}
          {PRICES.map(([name, label]) => (
            <label key={name}>
              {label}
              <input name={name} type="number" min="0" step="0.01" />
            </label>
          ))}
          <button>Show results</button>
        </form>
      </details>
      {chosen.length > 0 && (
        <p class="clear">
          <a href={address(base, without)} onClick={clearing}>
            Clear the filters
          </a>
        </p>
      )}
    </div>
  );
}

/** A category by its slug, or the search across all of them. */
export function Listing({ category, query }: { category?: string; query: string }) {
  const params = known(query);
  const base = category ? `/category/${category}` : "/search";
  const categories = useLoad<{ items: Category[] }>(category && "categories");
  const found = categories.data?.items.find((c) => c.slug === category);
  const q = params.get("q");
  const heading = category ? (found?.name ?? "") : q ? `Search: ${q}` : "Search";

  const asked = new URLSearchParams(params);
  if (category) asked.set("category", category);
  asked.set("per_page", String(PER_PAGE));
  const list = useLoad<List>(`products?${asked}`);

  const unknown = categories.data && !found;
  const error = categories.error ?? list.error;
  // A filter the shop cannot read, from an address typed by hand, matches nothing.
  const refused = error?.code === "invalid_filter";
  const data = refused ? { items: [], total: 0, page: 1 } : list.data;
  const ready = Boolean((!category || found) && data);
  useSettled(ready);

  if (unknown) return <NotFound />;
  if (error && !refused)
    return (
      <Unavailable
        retry={() => {
          categories.retry();
          list.retry();
        }}
      />
    );
  // After `NotFound` and `Unavailable`, which name the page themselves.
  title(heading || (DEPARTMENTS.find((d) => d.slug === category)?.name ?? "Loading"));
  if (category && !found) return <Loading />;

  const page = Number(params.get("page") ?? 1);
  const to = (name: string, value: string) => {
    const next = new URLSearchParams(params);
    if (name === "sort") next.delete("page");
    next.set(name, value);
    next.sort();
    return address(base, next);
  };
  const pages = data ? Math.ceil(data.total / PER_PAGE) : 0;
  const clear = q && !category ? "/search" : base;

  return (
    <>
      <h1>{heading}</h1>
      <p role="status">{data ? `${data.total} ${data.total === 1 ? "product" : "products"}` : "\u00a0"}</p>
      <div class="listing">
        <Filters base={base} params={params} filters={found?.filters ?? NO_FILTERS} />
        <div>
          <p class="sort">
            Sort by{" "}
            {SORTS.map(([value, label]) => (
              <a key={value} href={to("sort", value)} aria-current={(params.get("sort") ?? "name") === value ? "true" : undefined}>
                {label}
              </a>
            ))}
          </p>
          {!data ? (
            <Loading />
          ) : data.items.length ? (
            <Plates items={data.items} params={params} heading="h2" />
          ) : data.total ? (
            <Message heading="Nothing on this page" level="h2">
              <a href={to("page", "1")}>Go to the first page</a>
            </Message>
          ) : (
            <Message heading="Nothing found" level="h2">
              {params.size ? (
                <p>
                  <a href={clear}>{category ? "Clear the filters" : "Clear the search"}</a>
                </p>
              ) : (
                <p>
                  <a href="/">Go to the home page</a>
                </p>
              )}
            </Message>
          )}
          {pages > 1 && page <= pages && (
            <nav class="pages" aria-label="Pages">
              {page > 1 && <a href={to("page", String(page - 1))}>Previous page</a>}
              <span>
                Page {page} of {pages}
              </span>
              {page < pages && <a href={to("page", String(page + 1))}>Next page</a>}
            </nav>
          )}
        </div>
      </div>
    </>
  );
}
