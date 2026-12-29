import "fake-indexeddb/auto";
import { render } from "preact";
import { act } from "preact/test-utils";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "../app";
import { ended, loggedIn } from "../account";
import { change, forget } from "../cart";
import { path, search } from "../router";
import { get, remove, set } from "../shop/store";

type Line = { sku: string; slug: string; name: string; price_cents: number; quantity: number; attributes: object };
const line = (sku: string): Line => ({ sku, slug: "amber-jacket", name: `Item ${sku}`, price_cents: 100, quantity: 2, attributes: {} });
const held = (items: Line[]) => {
  const items_cents = items.reduce((sum, item) => sum + item.price_cents * item.quantity, 0);
  return { items, items_cents, delivery_cents: 490, total_cents: items_cents + 490, vat_cents: 100 };
};

/** The customer's lines, what `POST orders` answers, and what was sent. */
let lines: Line[];
let order: () => Response;
let sent: { method: string; path: string; body?: string; signal?: AbortSignal | null }[];
const json = (data: unknown, status = 200) => new Response(JSON.stringify(data), { status });
const refusal = (status: number, code: string, skus?: string[]) => () => json({ error: { code, message: code, skus } }, status);

vi.stubGlobal("fetch", async (url: URL, init: RequestInit) => {
  const at = String(url).split("/api/v1/")[1]!;
  sent.push({ method: init.method!, path: at, body: init.body as string, signal: init.signal });
  if (at === "orders") return order();
  if (at === "cart/merge") return json({ ...held(lines), dropped: [] });
  if (init.method === "DELETE") lines = lines.filter((one) => !at.endsWith(one.sku));
  if (init.method === "PUT") lines = lines.map((one) => (at.endsWith(one.sku) ? { ...one, quantity: JSON.parse(init.body as string).quantity } : one));
  return json(held(lines));
});

const session = async (owner: string, expiresAt = Date.now() + 60_000) => {
  const key = await crypto.subtle.generateKey({ name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  await set("session", { id: "s1", key, expiresAt, owner });
};

let root: HTMLElement;
const main = () => root.querySelector("main")!;
const has = (text: string) => vi.waitFor(() => expect(main().textContent).toContain(text));
const button = (text: string) => [...main().querySelectorAll("button")].find((one) => one.textContent === text)!;
const field = (id: string) => main().querySelector<HTMLInputElement>(`#${id}`)!;

async function open(at: string) {
  history.replaceState(null, "", at);
  root = document.createElement("div");
  document.body.append(root);
  await act(() => {
    path.value = at;
    search.value = "";
    render(<App />, root);
  });
}

async function placeOrder() {
  await act(() => {
    main().querySelectorAll("input").forEach((input) => (input.value ||= "LV"));
    const country = main().querySelector<HTMLSelectElement>("#country")!;
    country.value ||= "LV";
    main().querySelector("form")!.requestSubmit();
  });
}

// jsdom has no locks; a browser does, and sends one change of the cart at a time.
let queue: Promise<unknown> = Promise.resolve();
Object.defineProperty(navigator, "locks", { value: { request: (_: string, work: () => Promise<unknown>) => (queue = queue.then(work, work)) } });

beforeEach(async () => {
  lines = [line("A"), line("B")];
  sent = [];
  order = refusal(503, "payment_unavailable");
  await session("salt-a");
});

afterEach(async () => {
  render(null, root);
  root.remove();
  await remove("session");
  loggedIn.value = undefined;
  // The pages' state outlives a test, as it does a move between pages.
  forget();
});

test("a stock refusal for a line this page did not hold yet shows it", async () => {
  await open("/checkout");
  await has("Place order and pay");
  order = () => {
    lines.push(line("C"));
    return refusal(409, "out_of_stock", ["C"])();
  };
  await placeOrder();
  await has("Not enough in stock");
  await has("There is not enough in stock");
  await has("Item C");
});

test.each([
  [502, "unavailable"],
  [500, "internal"],
])("an order answered with %i %s may have been placed, and the page says so", async (status, code) => {
  await open("/checkout");
  await has("Place order and pay");
  order = refusal(status, code);
  await placeOrder();
  await has("We could not tell whether your order was placed");
});

test("every refusal takes the focus, and a stock mark goes with the next answer", async () => {
  await open("/checkout");
  await has("Place order and pay");
  const alert = () => main().querySelector<HTMLElement>('[role="alert"]')!;
  order = refusal(409, "out_of_stock", ["A"]);
  await placeOrder();
  await vi.waitFor(() => expect(document.activeElement).toBe(alert()));
  button("Place order and pay").focus();
  await placeOrder();
  await vi.waitFor(() => expect(document.activeElement).toBe(alert()));
  order = refusal(503, "payment_unavailable");
  await placeOrder();
  await has("The payment provider does not answer");
  expect(main().textContent).not.toContain("not enough in stock");
});

test("the lines stay after the short one is lowered", async () => {
  await open("/checkout");
  await has("Place order and pay");
  order = refusal(409, "out_of_stock", ["A"]);
  await placeOrder();
  await has("Not enough in stock");
  const select = main().querySelector<HTMLSelectElement>("#quantity-A")!;
  select.focus();
  await act(() => {
    select.value = "1";
    select.dispatchEvent(new Event("change", { bubbles: true }));
  });
  await vi.waitFor(() => expect(main().textContent).not.toContain("Not enough in stock"));
  expect(document.activeElement).toBe(main().querySelector("#quantity-A"));
});

const said = () => root.querySelector('main + [role="status"]')!.textContent;
const quantity = async (sku: string, value: string) => {
  const select = main().querySelector<HTMLSelectElement>(`#quantity-${sku}`)!;
  await act(() => {
    select.value = value;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  });
};

test("a removal is said, and the focus goes to the line that took its place", async () => {
  await open("/cart");
  await has("Item A");
  expect(said()).toBe("");
  await act(() => button("Remove Item A").click());
  await vi.waitFor(() => expect(said()).toBe("Item A was removed from your cart."));
  expect(document.activeElement).toBe(main().querySelector("#item-B"));
  // As on a page that was loaded, not moved to.
  main().querySelector("h1")!.removeAttribute("tabindex");
  (document.activeElement as HTMLElement).blur();
  await act(() => button("Remove Item B").click());
  await vi.waitFor(() => expect(said()).toBe("Item B was removed from your cart."));
  expect(document.activeElement).toBe(main().querySelector("h1"));
});

test("a second removal before the first answer leaves the focus on a line", async () => {
  lines = ["A", "B", "C"].map(line);
  await open("/cart");
  await has("Item C");
  await act(() => {
    button("Remove Item C").click();
    button("Remove Item B").click();
  });
  await vi.waitFor(() => expect(said()).toBe("Item B was removed from your cart."));
  expect(document.activeElement).toBe(main().querySelector("#item-A"));
});

test("a line that another tab removed takes no focus from the rest", async () => {
  lines = ["A", "B", "C"].map(line);
  await open("/cart");
  await has("Item C");
  lines = lines.filter((one) => one.sku !== "B");
  await act(() => button("Remove Item A").click());
  await vi.waitFor(() => expect(document.activeElement).toBe(main().querySelector("#item-C")));
});

test("the total above a long cart stays while its lines are removed", async () => {
  lines = ["A", "B", "C", "D"].map(line);
  await open("/cart");
  await has("Item D");
  await act(() => button("Remove Item D").click());
  await vi.waitFor(() => expect(main().querySelector("#item-D")).toBeNull());
  expect(main().querySelector(".top")).not.toBeNull();
});

test("a changed quantity is said, with a label that names the line", async () => {
  await open("/cart");
  await has("Item A");
  expect(main().querySelector('label[for="quantity-A"]')!.textContent).toBe("Quantity of Item A");
  await quantity("A", "3");
  await vi.waitFor(() => expect(said()).toBe("Quantity of Item A is now 3."));
});

test("only a long cart has the total and Check out above its lines", async () => {
  await open("/cart");
  await has("Item A");
  const links = () => [...main().querySelectorAll("a.button")].map((a) => a.textContent);
  expect(links()).toEqual(["Check out"]);
  await act(() => render(null, root));
  lines = ["A", "B", "C", "D"].map(line);
  forget();
  await act(() => render(<App />, root));
  await has("Item D");
  expect(links()).toEqual(["Check out", "Check out"]);
  const top = main().querySelector(".top")!;
  expect(top.textContent).toBe("Total 12.90 EURCheck out");
  expect(top.compareDocumentPosition(main().querySelector("table")!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

test.each([
  ["the same customer", "salt-a", "Alice Home"],
  ["another customer", "salt-b", ""],
])("after a session that ended, %s finds the address %o", async (_who, owner, kept) => {
  await open("/checkout");
  await has("Delivery address");
  field("recipient").value = "Alice Home";
  await act(() => void field("recipient").dispatchEvent(new Event("input", { bubbles: true })));
  field("country").value = "DE";
  await act(() => void field("country").dispatchEvent(new Event("change", { bubbles: true })));
  const tabs = new BroadcastChannel("shop-session");
  await remove("session");
  tabs.postMessage("ended");
  await has("Log in");
  await vi.waitFor(() => expect(main().querySelector("#recipient")).toBeNull());
  await session(owner);
  tabs.postMessage("in");
  await has("Delivery address");
  expect(field("recipient").value).toBe(kept);
  expect(field("country").value).toBe(kept && "DE");
  tabs.close();
});

test("a session that ran out does not turn a change into a guest's", async () => {
  await session("salt-a", 0);
  loggedIn.value = true;
  root = document.createElement("div");
  expect(await change("A", 1)).toMatchObject({ code: "unauthorized" });
  expect(sent.filter((one) => one.method !== "GET")).toEqual([]);
  expect(await get("session")).toBeUndefined();
});

test("a request has a limit of time, so that one that hangs does not hold the cart", async () => {
  await open("/cart");
  await has("Item A");
  expect(sent[0]!.signal).toBeInstanceOf(AbortSignal);
});

test("a merge that failed at the login is tried again with the next read", async () => {
  await set("guest", "t1");
  await open("/cart");
  await has("Item A");
  expect(sent[0]).toMatchObject({ method: "POST", path: "cart/merge" });
  await remove("guest");
});

test("a change that the shop refuses is said, and the line shows what the cart holds", async () => {
  await open("/cart");
  await has("Item A");
  const select = main().querySelector<HTMLSelectElement>("#quantity-A")!;
  lines = [{ ...line("A"), quantity: 2 }];
  const real = globalThis.fetch;
  vi.stubGlobal("fetch", async (url: URL, init: RequestInit) => (init.method === "PUT" ? json({ error: { code: "internal", message: "" } }, 500) : real(url, init)));
  await act(() => {
    select.value = "5";
    select.dispatchEvent(new Event("change", { bubbles: true }));
  });
  await has("We could not change your cart");
  expect(select.value).toBe("2");
  vi.stubGlobal("fetch", real);
});

test("the country is picked by its name and sent as its two letters", async () => {
  await open("/checkout");
  await has("Place order and pay");
  const country = main().querySelector<HTMLSelectElement>("#country")!;
  expect(country.getAttribute("autocomplete")).toBe("country");
  expect(country.required).toBe(true);
  expect(country.value).toBe("");
  const germany = [...country.options].find((option) => option.textContent === "Germany")!;
  // No event: what was picked stays through a redraw, heard of or not.
  country.value = germany.value;
  await placeOrder();
  await has("The payment provider does not answer");
  expect(JSON.parse(sent.find((one) => one.path === "orders")!.body!).address.country).toBe("DE");
  expect(country.value).toBe("DE");
});

test("the checkout lists what is ordered, and leads to the cart to change it", async () => {
  await open("/checkout");
  await has("Place order and pay");
  expect([...main().querySelectorAll(".summary li")].map((item) => item.textContent)).toEqual(["2 × Item A2.00 EUR", "2 × Item B2.00 EUR"]);
  expect(main().querySelector('a[href="/cart"]')!.textContent).toBe("Edit cart");
});

test("a guest at the checkout is told why the login, and that the cart is kept", async () => {
  await remove("session");
  // A session that ended elsewhere has no message at this login.
  ended.value = { at: "/account", name: "your account" };
  await open("/checkout");
  await has("Log in to check out. Your cart is kept.");
  // Its own has one, which is enough.
  await act(() => void (ended.value = { at: "/checkout", name: "your checkout" }));
  await has("Log in again to return to your checkout");
  expect(main().textContent).not.toContain("Your cart is kept");
  ended.value = undefined;
});
