import "fake-indexeddb/auto";
import { render } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "../app";
import { loggedIn } from "../account";
import { path, search } from "../router";
import { remove, set } from "../shop/store";

const order = {
  id: "o1",
  status: "awaiting_payment",
  items: [{ sku: "OLD-1", slug: "", name: "Old item", price_cents: 100, quantity: 1, attributes: {} }],
  items_cents: 100,
  delivery_cents: 490,
  total_cents: 590,
  vat_cents: 100,
  payment_url: "https://pay.example/pay/p1",
  expires_at: new Date(Date.now() + 900_000).toISOString(),
  created_at: "2026-12-01T10:00:00Z",
  address: { recipient: "Ada", line1: "1 Street", city: "Riga", postcode: "LV-1010", country: "LV" },
};

/** What the shop answers for the order and for its cancel. */
let status: string;
let cancel: () => Response | Promise<Response>;
let cancels: number;
let expires: string;
let ahead: number;
/** How many asks for the order get no order. */
let down: number;
const json = (data: unknown, code = 200) => new Response(JSON.stringify(data), { status: code, headers: { date: new Date(Date.now() + ahead).toUTCString() } });

vi.stubGlobal("fetch", async (url: URL) => {
  const at = String(url).split("/api/v1/")[1]!;
  if (at === "orders/o1/cancel") return cancels++, cancel();
  if (at === "orders/o1" && down-- > 0) return json({ error: { code: "vault_unavailable", message: "" } }, 503);
  if (at === "orders/o1") return json({ ...order, status, expires_at: expires });
  return json({ items: [] });
});

let root: HTMLElement;
const has = (text: string, timeout = 1000) => vi.waitFor(() => expect(root.querySelector("main")!.textContent).toContain(text), { timeout });
const button = (text: string) => [...root.querySelectorAll("button")].find((one) => one.textContent === text)!;

/** Presses "Cancel order" and answers yes. */
async function confirmCancel() {
  await act(() => button("Cancel order").click());
  await act(() => button("Yes, cancel the order").click());
}

async function open() {
  status = "awaiting_payment";
  cancels = 0;
  const key = await crypto.subtle.generateKey({ name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  await set("session", { id: "s1", key, expiresAt: Date.now() + 60_000, owner: "a" });
  history.replaceState(null, "", "/orders/o1");
  root = document.createElement("div");
  document.body.append(root);
  await act(() => {
    path.value = "/orders/o1";
    search.value = "";
    render(<App />, root);
  });
}

beforeEach(() => {
  expires = order.expires_at;
  ahead = 0;
  down = 0;
});

afterEach(async () => {
  render(null, root);
  root.remove();
  loggedIn.value = undefined;
  await remove("session", "s1");
});

test("a card that is being checked keeps the order from being cancelled, until it is paid", async () => {
  cancel = () => json({ error: { code: "order_not_open", message: "" } }, 409);
  await open();
  await has("15 minutes left to pay");
  // An item of an old order names no product.
  expect([...root.querySelectorAll("main a")].map((a) => a.textContent)).not.toContain("Old item");
  await confirmCancel();
  await has("Your card was being checked, so the order was not cancelled.");
  expect(document.activeElement?.getAttribute("role")).toBe("alert");
  // The button that holds the focus leaves with the payment.
  button("Cancel order").focus();
  status = "paid";
  await has("Paid", 5000);
  expect(root.querySelector("main")!.textContent).not.toContain("Cancel order");
  expect(root.querySelector("main")!.textContent).toContain("it can no longer be");
  expect(document.activeElement?.tagName).toBe("H1");
});

test("a provider that does not answer leaves the order as it was", async () => {
  cancel = () => json({ error: { code: "payment_unavailable", message: "" } }, 503);
  await open();
  await has("Awaiting payment");
  await confirmCancel();
  await has("The payment provider does not answer. Your order is as it was.");
  expect(button("Cancel order").disabled).toBe(false);
  // Said of an order that waits only.
  status = "paid";
  await has("Paid", 5000);
  expect(root.querySelector("main")!.textContent).not.toContain("Your order is as it was");
});

test("a paid order is not said to be checked", async () => {
  cancel = () => json({ error: { code: "order_not_open", message: "" } }, 409);
  await open();
  await has("left to pay");
  status = "paid";
  await confirmCancel();
  await has("The order was not cancelled: it can no longer be.");
});

test("a vault that does not answer is not taken for a lost answer", async () => {
  cancel = () => json({ error: { code: "vault_unavailable", message: "" } }, 503);
  await open();
  await has("Awaiting payment");
  await confirmCancel();
  await has("We could not reach our vault. Your order is as it was.");
});

test("two presses send one cancel, and a reader who has left is not moved", async () => {
  let answer!: (response: Response) => void;
  cancel = () => new Promise((done) => (answer = done));
  await open();
  await has("Awaiting payment");
  await act(() => button("Cancel order").click());
  await act(() => {
    button("Yes, cancel the order").click();
    button("Cancelling…")?.click();
  });
  await vi.waitFor(() => expect(cancels).toBe(1));
  await act(() => {
    history.pushState(null, "", "/cart");
    path.value = "/cart";
  });
  answer(json({ ...order, status: "cancelled" }));
  await new Promise((done) => setTimeout(done, 50));
  expect(location.pathname).toBe("/cart");
  expect(cancels).toBe(1);
});

test("the time is the shop's, and a passed one takes the buttons away", async () => {
  ahead = 600_000;
  await open();
  await has("5 minutes left to pay.");
  expires = new Date(Date.now() - 1000).toISOString();
  await has("The time to pay is over.", 5000);
  expect(button("Cancel order")).toBeUndefined();
  expect(root.querySelector("main a.button")).toBeNull();
});

test("an order that cannot be read is asked for again, and the page says so", async () => {
  down = 1;
  await open();
  await has("If you have just paid, your payment is not lost. This page asks again by itself.");
  await has("Awaiting payment", 5000);
});

test("one press asks first, and keeping the order sends nothing", async () => {
  await open();
  await has("Awaiting payment");
  await act(() => button("Cancel order").click());
  await has("The items do not go back to your cart");
  expect(document.activeElement).toBe(button("Keep the order"));
  await act(() => button("Keep the order").click());
  expect(cancels).toBe(0);
  expect(document.activeElement).toBe(button("Cancel order"));
  expect(root.querySelector("main")!.textContent).not.toContain("do not go back");
});

test("a cancel is said on the list it leads to", async () => {
  cancel = () => json({ ...order, status: "cancelled" });
  await open();
  await has("Awaiting payment");
  await confirmCancel();
  await has("Your order was cancelled.");
  expect(location.pathname).toBe("/orders");
});

test("an awaiting order says what a declined card means, and names the country", async () => {
  await open();
  await has("If your card was declined, nothing was charged");
  await has("Latvia");
  expect(root.querySelector("main")!.textContent).not.toContain("in a moment");
  expect(root.querySelector("main")!.textContent).not.toContain("We write to");
});

test("a paid order is confirmed in words", async () => {
  await open();
  await has("Awaiting payment");
  status = "paid";
  await has("We write to the email address of your account when an order is paid.", 5000);
});
