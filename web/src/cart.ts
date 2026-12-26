// The cart as the shop holds it, shared by the number beside "Cart", the cart's
// page and the checkout, and what changes it.

import { computed, signal } from "@preact/signals";
import { claimAddress, loggedIn } from "./account";
import { shop, type Attributes } from "./catalog";
import type { Failure, Merged, Result } from "./shop/client";

export type Line = { sku: string; slug: string; name: string; price_cents: number; quantity: number; attributes: Attributes };
export type Cart = { items: Line[]; items_cents: number; delivery_cents: number; total_cents: number; vat_cents: number };

/** `undefined` until it has been read. */
export const cart = signal<Cart>();
export const count = computed(() => cart.value?.items.reduce((sum, item) => sum + item.quantity, 0) ?? 0);
/** The SKUs that an order was refused for: the shop has fewer than the cart asks for. */
export const short = signal<string[]>([]);
/** The names of the guest's items that did not fit at the login. */
export const dropped = signal<string[]>([]);

/** What was shown of a cart was the last session's. */
export function forget() {
  cart.value = undefined;
  short.value = dropped.value = [];
}

/**
 * One change or read at a time, in all tabs: two first items of a guest would
 * make two carts, and two additions of one item would count as one.
 */
const alone = <T>(work: () => Promise<T>): Promise<T> => (navigator.locks ? navigator.locks.request("shop-cart", work) : work());

const EMPTY: Cart = { items: [], items_cents: 0, delivery_cents: 0, total_cents: 0, vat_cents: 0 };

/** The cart as the shop holds it, or an empty one where there is none to ask for. */
async function load(): Promise<Result<Cart>> {
  // A login whose merge failed left the guest's token here.
  const token = await shop.guestToken();
  if (token && (await shop.loggedIn())) {
    const merged = await shop.request<Merged>("POST", "cart/merge", { token });
    if (merged.ok && merged.data.dropped.length) dropped.value = merged.data.dropped.map((item) => item.name);
  }
  // Before the cart is shown: the checkout's fields are drawn once it is.
  const owner = await shop.owner();
  if (owner) claimAddress(owner);
  let result: Result<Cart> = { ok: true, status: 200, data: EMPTY };
  if (await shop.hasCart()) {
    const answer = await shop.request<Cart>("GET", "cart");
    if (answer.ok || answer.code !== "cart_not_found") result = answer;
  }
  if (result.ok) cart.value = result.data;
  return result;
}

export const refresh = () => alone(load);

const put = (sku: string, quantity: number) => shop.request<Cart>("PUT", `cart/items/${encodeURIComponent(sku)}`, { quantity });

type Outcome = { ok: boolean; message: string };

/** A customer's session that has run out: a write now would go to a guest's cart. */
const lapsed = async (was: boolean | undefined) => was === true && !(await shop.loggedIn());

/** Says what came of it, in the shop's voice. */
export const add = (sku: string): Promise<Outcome> =>
  alone(async () => {
    const failed = { ok: false, message: "We could not reach your cart. Nothing was added; try again in a minute." };
    const lost = { ok: false, message: "Your session has ended. Nothing was added." };
    const was = loggedIn.value;
    const held = await load();
    if (!held.ok) return held.code === "unauthorized" ? lost : failed;
    if (await lapsed(was)) return lost;
    const quantity = (held.data.items.find((item) => item.sku === sku)?.quantity ?? 0) + 1;
    const result = await put(sku, quantity);
    if (result.ok) {
      cart.value = result.data;
      return { ok: true, message: `In your cart: ${quantity} of this item.` };
    }
    if (result.code === "unauthorized") return lost;
    if (result.code === "invalid_quantity") return { ok: false, message: "A cart takes at most 10 of one item. Your cart is as it was." };
    if (result.code === "out_of_stock") return { ok: false, message: "We do not have that many. Your cart is as it was." };
    if (result.code === "cart_full") return { ok: false, message: "Your cart holds 50 different items already. Nothing was added." };
    if (result.code !== "unreachable") return failed;
    await load();
    return { ok: false, message: "We could not tell whether it was added. The number beside Cart says what your cart holds; try again in a minute." };
  });

/** Sets the quantity of a line; 0 takes it out. The failure, if there is one. */
export const change = (sku: string, quantity: number): Promise<Failure | undefined> =>
  alone(async () => {
    if (await lapsed(loggedIn.value)) {
      await load();
      return { ok: false, status: 0, code: "unauthorized", message: "the session has ended" };
    }
    const result = quantity ? await put(sku, quantity) : await shop.request<Cart>("DELETE", `cart/items/${encodeURIComponent(sku)}`);
    if (!result.ok) {
      // The answer may be lost, or the cart gone: read what there is.
      await load();
      return result;
    }
    cart.value = result.data;
    short.value = short.value.filter((one) => one !== sku);
    return undefined;
  });
