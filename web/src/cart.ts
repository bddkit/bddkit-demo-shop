// The number beside "Cart", and one more of an item. The cart's own page comes later.

import { signal } from "@preact/signals";
import { shop } from "./catalog";

type Cart = { items: { sku: string; quantity: number }[] };

export const count = signal(0);

const counted = (cart: Cart) => {
  count.value = cart.items.reduce((sum, item) => sum + item.quantity, 0);
};

/** The cart as the shop holds it, or an empty one where there is none to ask for. */
async function load() {
  const empty = { ok: true, status: 200, data: { items: [] } as Cart } as const;
  if (!(await shop.hasCart())) return empty;
  const result = await shop.request<Cart>("GET", "cart");
  return !result.ok && result.code === "cart_not_found" ? empty : result;
}

export async function refresh() {
  const result = await load();
  if (result.ok) counted(result.data);
}

/** Says what came of it, in the shop's voice. */
export async function add(sku: string): Promise<{ ok: boolean; message: string }> {
  const failed = { ok: false, message: "We could not reach your cart. Nothing was added; try again in a minute." };
  const lost = { ok: false, message: "Your session has ended. Nothing was added." };
  const cart = await load();
  if (!cart.ok) return cart.code === "unauthorized" ? lost : failed;
  const quantity = (cart.data.items.find((item) => item.sku === sku)?.quantity ?? 0) + 1;
  const result = await shop.request<Cart>("PUT", `cart/items/${encodeURIComponent(sku)}`, { quantity });
  if (result.ok) {
    counted(result.data);
    return { ok: true, message: `In your cart: ${quantity} of this item.` };
  }
  if (result.code === "unauthorized") return lost;
  if (result.code === "invalid_quantity") return { ok: false, message: "A cart takes at most 10 of one item. Your cart is as it was." };
  if (result.code === "out_of_stock") return { ok: false, message: "We do not have that many. Your cart is as it was." };
  if (result.code === "cart_full") return { ok: false, message: "Your cart holds 50 different items already. Nothing was added." };
  if (result.code !== "unreachable") return failed;
  void refresh();
  return { ok: false, message: "We could not tell whether it was added. The number beside Cart says what your cart holds; try again in a minute." };
}
