// The catalog as the pages read it, and what they make of it.

import { useEffect, useState } from "preact/hooks";
import { createShop, type Failure, type Result } from "./shop/client";

export const shop = createShop();

export const DEPARTMENTS = [
  { slug: "electronics", name: "Electronics", holds: "Screens and projectors: tablets, monitors, laptops and televisions." },
  { slug: "books", name: "Books", holds: "Atlases, almanacs, chronicles, stories and handbooks." },
  { slug: "clothing", name: "Clothing", holds: "Sweaters, shirts, trousers, jackets and parkas." },
  { slug: "home", name: "Home", holds: "Chairs, kettles, shelves, rugs and lamps." },
];

export type Attributes = Record<string, string | number>;
export type Variant = { sku: string; attributes: Attributes; stock: number };
export type Product = {
  slug: string;
  category: string;
  name: string;
  description: string;
  price_cents: number;
  attributes: Attributes;
  variants: Variant[];
};
export type List = { items: Product[]; total: number; page: number; per_page: number };
export type Category = { slug: string; name: string; filters: { name: string; values: (string | number)[] }[] };

export const price = (cents: number) => `${(cents / 100).toLocaleString("en-US", { minimumFractionDigits: 2 })} EUR`;

const SIZES = ["XS", "S", "M", "L", "XL", "XXL"];

export const bySize = (variants: Variant[]) =>
  [...variants].sort((a, b) => SIZES.indexOf(String(a.attributes.size)) - SIZES.indexOf(String(b.attributes.size)));

/** The variant a plate shows: the one searched by SKU, else the best match of the filters. */
export function shownVariant(variants: Variant[], params: URLSearchParams): Variant {
  const sorted = bySize(variants);
  const matches = sorted.filter((v) =>
    [...params].every(([name, value]) => {
      const own = name.startsWith("attr.") ? v.attributes[name.slice(5)] : undefined;
      return own === undefined || String(own) === value;
    }),
  );
  const q = params.get("q");
  return sorted.find((v) => v.sku === q) ?? matches.find((v) => v.stock > 0) ?? matches[0] ?? sorted[0];
}

/** `data` or `error` once the answer for `url` has come; `undefined` asks nothing. */
export function useLoad<T>(url: string | undefined): { data?: T; error?: Failure; retry: () => void } {
  const [attempt, setAttempt] = useState(0);
  const key = `${attempt} ${url}`;
  const [answer, setAnswer] = useState<{ key: string; result: Result<T> }>();
  useEffect(() => {
    let live = true;
    // An answer that comes after the address has changed is not this page's.
    if (url !== undefined) shop.request<T>("GET", url).then((result) => live && setAnswer({ key, result }));
    return () => void (live = false);
  }, [key]);
  const result = answer?.key === key ? answer.result : undefined;
  return {
    data: result?.ok ? result.data : undefined,
    error: result && !result.ok ? result : undefined,
    retry: () => setAttempt((n) => n + 1),
  };
}
