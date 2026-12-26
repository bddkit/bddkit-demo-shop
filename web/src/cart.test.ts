import "fake-indexeddb/auto";
import { expect, test, vi } from "vitest";
import { add, count } from "./cart";

// Node has no Web Locks: one queue, as a browser holds one for all its tabs.
let queue: Promise<unknown> = Promise.resolve();
vi.stubGlobal("navigator", { locks: { request: (_name: string, work: () => Promise<unknown>) => (queue = queue.then(work, work)) } });

test("two first items of a guest, added at once, go into one cart", async () => {
  const carts = new Map<string, Map<string, number>>();
  vi.stubGlobal("fetch", async (url: URL, init: RequestInit) => {
    let token = new Headers(init.headers).get("x-cart-token");
    const headers: Record<string, string> = {};
    if (init.method === "PUT") {
      if (!token) headers["x-cart-token"] = token = `t${carts.size}`;
      const items = carts.get(token) ?? carts.set(token, new Map()).get(token)!;
      items.set(url.pathname.split("/").at(-1)!, JSON.parse(init.body as string).quantity);
    }
    const items = [...(carts.get(token ?? "") ?? [])].map(([sku, quantity]) => ({ sku, quantity }));
    return new Response(JSON.stringify({ items }), { headers });
  });
  const added = await Promise.all([add("A"), add("B"), add("A")]);
  expect(added.map((one) => one.ok)).toEqual([true, true, true]);
  expect(carts.size).toBe(1);
  expect([...carts.values()][0]).toEqual(new Map([["A", 2], ["B", 1]]));
  expect(count.value).toBe(3);
});

test.each([
  ["invalid_quantity", "at most 10 of one item"],
  ["cart_full", "50 different items already"],
])("%s has its own words", async (code, words) => {
  vi.stubGlobal("fetch", async (_url: URL, init: RequestInit) => (init.method === "PUT" ? new Response(JSON.stringify({ error: { code, message: code } }), { status: 422 }) : new Response(JSON.stringify({ items: [] }))));
  expect(await add("Z")).toEqual({ ok: false, message: expect.stringContaining(words) });
});
