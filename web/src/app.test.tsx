import "fake-indexeddb/auto";
import { render } from "preact";
import { act } from "preact/test-utils";
import { beforeEach, expect, test, vi } from "vitest";
import { loggedIn } from "./account";
import { App } from "./app";
import { path, search } from "./router";

// The shop that never answers, unless a test says what it answers.
let answer: (url: string) => Promise<Response>;
vi.stubGlobal("fetch", (url: URL) => answer(String(url)));
beforeEach(() => {
  answer = () => new Promise(() => {});
});

test.each([
  ["/", "bddkit demo shop", "bddkit demo shop"],
  ["/cart", "Cart", "Cart - bddkit demo shop"],
  ["/no-such-page", "Page not found", "Page not found - bddkit demo shop"],
  ["/constructor", "Page not found", "Page not found - bddkit demo shop"],
])("%s shows its heading and title", (address, heading, title) => {
  const root = document.createElement("div");
  act(() => {
    path.value = address;
    render(<App />, root);
  });
  expect(root.querySelector("main h1")?.textContent).toBe(heading);
  expect(document.title).toBe(title);
  render(null, root);
});

const json = (data: unknown, status = 200) => Promise.resolve(new Response(JSON.stringify(data), { status }));
const refusal = (status: number, code: string) => json({ error: { code, message: code } }, status);

const garment = {
  slug: "amber-jacket",
  category: "clothing",
  name: "Amber Jacket",
  description: "A jacket.",
  price_cents: 189900,
  attributes: { brand: "Osterly" },
  variants: [
    { sku: "A-L", attributes: { size: "L", color: "black" }, stock: 0 },
    { sku: "A-S", attributes: { size: "S", color: "blue" }, stock: 1 },
    { sku: "A-XL", attributes: { size: "XL", color: "black" }, stock: 1 },
  ],
};

async function show(address: string) {
  const root = document.createElement("div");
  document.body.append(root);
  const [at, query = ""] = address.split("?");
  await act(() => {
    path.value = at;
    search.value = query && `?${query}`;
    render(<App />, root);
  });
  return {
    root,
    has: (text: string) => vi.waitFor(() => expect(root.querySelector("main")!.textContent).toContain(text)),
    close: () => {
      render(null, root);
      root.remove();
    },
  };
}

test("a page that waits says that it is loading", async () => {
  const page = await show("/category/clothing");
  expect(page.root.querySelector('[aria-busy="true"] [role="status"]')?.textContent).toBe("Loading");
  page.close();
});

test.each([
  ["no answer", () => Promise.reject(new TypeError("offline"))],
  ["a shop without its database", () => refusal(503, "unavailable")],
])("%s is said to be an unreachable catalog, and can be asked again", async (_name, down) => {
  answer = down;
  const page = await show("/product/amber-jacket");
  await page.has("We could not reach our catalog");
  answer = () => json(garment);
  await act(() => page.root.querySelector<HTMLButtonElement>("main button")!.click());
  await page.has("1,899.00 EUR");
  page.close();
});

test("an unknown product is said to be unknown", async () => {
  answer = () => refusal(404, "not_found");
  const page = await show("/product/nothing");
  await page.has("No such product");
  page.close();
});

test("a filter the shop cannot read finds nothing, with a way out", async () => {
  answer = (url) => (url.endsWith("/categories") ? json({ items: [{ slug: "clothing", name: "Clothing", filters: [] }] }) : refusal(422, "invalid_filter"));
  const page = await show("/category/clothing?page=x");
  await page.has("Nothing found");
  expect(page.root.querySelector("main .message a")?.getAttribute("href")).toBe("/category/clothing");
  page.close();
});

test.each([
  ["/category/clothing?sort=x", "/category/clothing"],
  ["/category/clothing?q=zzz", "/category/clothing"],
  ["/search?sort=x", "/search"],
])("%s finds nothing, with a way to another address", async (address, out) => {
  answer = (url) => (url.endsWith("/categories") ? json(clothing) : refusal(422, "invalid_filter"));
  const page = await show(address);
  await page.has("Nothing found");
  expect(page.root.querySelector("main .message a")?.getAttribute("href")).toBe(out);
  page.close();
});

test("only what the shop knows is asked for", async () => {
  const asked: string[] = [];
  answer = (url) => (asked.push(url), new Promise(() => {}));
  const page = await show("/search?q=a&utm_source=letter&price_max=");
  await vi.waitFor(() => expect(asked.filter((url) => url.includes("products"))).toEqual([expect.stringMatching(/products\?q=a&per_page=18$/)]));
  page.close();
});

test("a sold-out size cannot be chosen, and the other choice follows where it must", async () => {
  answer = () => json(garment);
  const page = await show("/product/amber-jacket");
  await page.has("No. A-S, shown in blue");
  const radio = (value: string) => page.root.querySelector<HTMLInputElement>(`input[value="${value}"]`)!;
  expect([radio("L").disabled, radio("S").checked, radio("XL").disabled]).toEqual([true, true, false]);
  expect([...page.root.querySelectorAll('input[name="size"]')].map((input) => (input as HTMLInputElement).value)).toEqual(["S", "L", "XL"]);
  await act(() => radio("XL").click());
  await page.has("No. A-XL, shown in black");
  await act(() => radio("blue").click());
  await page.has("No. A-S, shown in blue");
  page.close();
});

test("a list draws and names the variant that the filters ask for", async () => {
  answer = (url) => (url.endsWith("/categories") ? json({ items: [{ slug: "clothing", name: "Clothing", filters: [] }] }) : json({ items: [garment], total: 1, page: 1, per_page: 18 }));
  const page = await show("/category/clothing?attr.color=black");
  await page.has("No. A-XL");
  expect(page.root.querySelector("main .plate a")?.getAttribute("href")).toBe("/product/amber-jacket?sku=A-XL");
  expect(page.root.querySelector("main svg")?.getAttribute("aria-label")).toContain("black");
  page.close();
});

test("a late answer to an earlier address does not take the list away", async () => {
  const late: ((response: Response) => void)[] = [];
  answer = (url) => (url.includes("sort=price") ? new Promise((resolve) => late.push(resolve)) : json({ items: [garment], total: 1, page: 1, per_page: 18 }));
  const page = await show("/search?sort=price");
  await vi.waitFor(() => expect(late).toHaveLength(1));
  await act(() => void (search.value = ""));
  await page.has("Amber Jacket");
  await act(() => late[0]!(new Response(JSON.stringify({ items: [], total: 0, page: 1, per_page: 18 }))));
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(page.root.querySelector("main")!.textContent).toContain("Amber Jacket");
  page.close();
});

test("a plate that names a sold-out variant says so, and its page opens on it", async () => {
  answer = (url) => (url.includes("products/") ? json(garment) : json({ items: [garment], total: 1, page: 1, per_page: 18 }));
  const list = await show("/search?q=A-L");
  await list.has("No. A-L");
  expect(list.root.querySelector("main .plate")!.textContent).toContain("Sold out");
  list.close();
  const page = await show("/product/amber-jacket?sku=A-L");
  await page.has("No. A-L, shown in black");
  expect(page.root.querySelector<HTMLButtonElement>("main .product button")!.disabled).toBe(true);
  page.close();
});

test.each([
  ["/category/books", "Books"],
  ["/product/amber-jacket", "Loading"],
  ["/account", "Your account"],
  ["/orders", "Your orders"],
  ["/orders/1", "Your order"],
  ["/checkout", "Checkout"],
])("%s is named while it loads", (address, name) => {
  document.title = "the page before";
  loggedIn.value = undefined;
  const root = document.createElement("div");
  act(() => {
    path.value = address;
    render(<App />, root);
  });
  expect(document.title).toBe(`${name} - bddkit demo shop`);
  render(null, root);
});

test("a page keeps its title when the number beside Cart arrives", async () => {
  let cart!: (response: Response) => void;
  answer = (url) => (url.endsWith("/cart") ? new Promise((resolve) => (cart = resolve)) : json(garment));
  await (await sessions()).set("guest", "t1");
  const page = await show("/product/amber-jacket");
  await page.has("No. A-S");
  await vi.waitFor(() => expect(cart).toBeDefined());
  await act(() => cart(new Response(JSON.stringify({ items: [{ quantity: 1 }] }))));
  await vi.waitFor(() => expect(page.root.querySelector("header")!.textContent).toContain("Cart (1)"));
  expect(document.title).toBe("Amber Jacket - bddkit demo shop");
  page.close();
  await (await sessions()).remove("guest");
});

test("a catalog that cannot be reached names the page, and the department does again", async () => {
  answer = () => refusal(503, "unavailable");
  const page = await show("/category/books");
  await page.has("We could not reach our catalog");
  expect(document.title).toBe("We could not reach our catalog - bddkit demo shop");
  answer = (url) => (url.endsWith("/categories") ? json({ items: [{ slug: "books", name: "Books", filters: [] }] }) : json({ items: [garment], total: 1, page: 1, per_page: 18 }));
  await act(() => page.root.querySelector<HTMLButtonElement>("main button")!.click());
  await page.has("Amber Jacket");
  expect(document.title).toBe("Books - bddkit demo shop");
  page.close();
});

test("a colour that a size changes is said, and only then", async () => {
  answer = () => json({ ...garment, variants: [...garment.variants, { sku: "A-M", attributes: { size: "M", color: "blue" }, stock: 1 }] });
  const page = await show("/product/amber-jacket");
  await page.has("No. A-S");
  const said = () => page.root.querySelector('main .moved[role="status"]')!.textContent;
  const radio = (value: string) => page.root.querySelector<HTMLInputElement>(`input[value="${value}"]`)!;
  expect(said()).toBe("");
  await act(() => radio("XL").click());
  expect(said()).toBe("We have no XL in blue. The colour is now black.");
  await act(() => radio("blue").click());
  expect(said()).toBe("We have no blue in XL. The size is now S.");
  // Blue comes in M too: nothing but the pick changes.
  await act(() => radio("M").click());
  expect(said()).toBe("");
  page.close();
});

test("the button stays usable while it adds, sends once, and leads to the cart", async () => {
  const puts: ((response: Response) => void)[] = [];
  const line = { sku: "A-S", quantity: 1 };
  answer = (url) => (url.includes("cart/items") ? new Promise((resolve) => puts.push(resolve)) : json(url.includes("products/") ? garment : { items: [] }));
  const page = await show("/product/amber-jacket");
  await page.has("No. A-S");
  const button = page.root.querySelector<HTMLButtonElement>("main .product button")!;
  const link = () => page.root.querySelector('main .note a[href="/cart"]');
  button.focus();
  await act(() => {
    button.click();
    button.click();
  });
  await vi.waitFor(() => expect(puts).toHaveLength(1));
  expect([button.disabled, button.getAttribute("aria-disabled"), link()]).toEqual([false, "true", null]);
  await act(() => puts[0]!(new Response(JSON.stringify({ items: [line] }))));
  await vi.waitFor(() => expect(link()?.textContent).toBe("Go to cart"));
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(puts).toHaveLength(1);
  expect(document.activeElement).toBe(button);
  page.close();
  await (await sessions()).remove("guest");
});

const sessions = () => import("./shop/store");

test("a session that ran out is said on a public page, which stays", async () => {
  history.replaceState(null, "", "/product/amber-jacket");
  answer = () => json(garment);
  await (await sessions()).set("session", { id: "s1", expiresAt: 0 });
  const page = await show("/product/amber-jacket");
  await page.has("Your session has ended. Log in again to return to");
  await page.has("No. A-S");
  expect(location.pathname).toBe("/product/amber-jacket");
  expect([...page.root.querySelectorAll("main a")].map((a) => a.getAttribute("href"))).toContain("/login?next=%2Fproduct%2Famber-jacket");
  page.close();
  history.replaceState(null, "", "/");
});

test("a login in another tab leaves the login form for where it leads", async () => {
  history.replaceState(null, "", "/login?next=%2Fcart");
  const page = await show("/login?next=%2Fcart");
  await page.has("New here?");
  const other = new BroadcastChannel("shop-session");
  other.postMessage("in");
  await vi.waitFor(() => expect(location.pathname).toBe("/cart"));
  other.close();
  page.close();
  history.replaceState(null, "", "/");
});

test("two presses of the order button send one order", async () => {
  const key = await crypto.subtle.generateKey({ name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  await (await sessions()).set("session", { id: "s1", key, expiresAt: Date.now() + 60_000 });
  const cart = { items: [{ sku: "A-S", slug: "amber-jacket", name: "Amber Jacket", price_cents: 100, quantity: 1, attributes: {} }], items_cents: 100, delivery_cents: 490, total_cents: 590, vat_cents: 102 };
  const orders: string[] = [];
  answer = (url) => (url.endsWith("/orders") ? (orders.push(url), new Promise(() => {})) : json(cart));
  history.replaceState(null, "", "/checkout");
  const page = await show("/checkout");
  await page.has("5.90 EUR");
  const form = page.root.querySelector<HTMLFormElement>("main form")!;
  // The browser sends nothing while a required field is empty.
  form.querySelectorAll("input").forEach((input) => (input.value = "LV"));
  form.querySelector("select")!.value = "LV";
  await act(() => {
    form.requestSubmit();
    form.requestSubmit();
  });
  await vi.waitFor(() => expect(orders).toHaveLength(1));
  await new Promise((resolve) => setTimeout(resolve, 20));
  expect(orders).toHaveLength(1);
  page.close();
  await (await sessions()).remove("session");
  history.replaceState(null, "", "/");
});

const clothing = { items: [{ slug: "clothing", name: "Clothing", filters: [{ name: "size", values: ["S", "XL"] }] }] };
const listing = (url: string) => json(url.endsWith("/categories") ? clothing : { items: [garment], total: 1, page: 1, per_page: 18 });

test.each([
  ["a phone", false, "SUMMARY"],
  ["a desktop", true, "BUTTON"],
])("on %s the filters count what is chosen and can be cleared", async (_name, wide, focused) => {
  vi.stubGlobal("matchMedia", () => ({ matches: wide }));
  answer = listing;
  history.replaceState(null, "", "/category/clothing?attr.size=S&price_max=100&sort=price");
  const page = await show("/category/clothing?attr.size=S&price_max=100&sort=price");
  await page.has("Amber Jacket");
  const q = <T extends Element>(css: string) => page.root.querySelector<T>(css)!;
  expect(q("main summary").textContent).toBe("Filters (2)");
  const clear = () => [...page.root.querySelectorAll<HTMLAnchorElement>("main .filters a")].find((a) => a.textContent === "Clear the filters");
  expect(clear()!.getAttribute("href")).toBe("/category/clothing?sort=price");
  q<HTMLDetailsElement>("main details").open = true;
  await act(() => q<HTMLButtonElement>("main .filters button").click());
  expect(q<HTMLDetailsElement>("main details").open).toBe(wide);
  if (!wide) expect(document.activeElement?.tagName).toBe("SUMMARY");
  await act(() => clear()!.click());
  expect(document.activeElement?.tagName).toBe(focused);
  page.close();
  vi.unstubAllGlobals();
  vi.stubGlobal("fetch", (url: URL) => answer(String(url)));
  history.replaceState(null, "", "/");
});

test("the search box follows the address and keeps what is typed otherwise", async () => {
  answer = listing;
  const page = await show("/search?q=EL-003");
  const box = page.root.querySelector<HTMLInputElement>('header input[name="q"]')!;
  expect(box.value).toBe("EL-003");
  await act(() => void (search.value = "?q=lamp"));
  expect(box.value).toBe("lamp");
  box.value = "typed";
  // A redraw, as when the cart or the session arrives.
  await act(() => void (loggedIn.value = false));
  await act(() => void (search.value = "?q=lamp&page=2"));
  expect(box.value).toBe("typed");
  await act(() => void (path.value = "/cart"));
  expect(box.value).toBe("");
  page.close();
});

test("the first link skips to the content", async () => {
  const page = await show("/cart");
  const skip = page.root.querySelector("a, button, input")!;
  expect([skip.textContent, skip.getAttribute("href"), page.root.querySelector("main")!.id]).toEqual(["Skip to content", "#main", "main"]);
  page.close();
});

test("registration asks for a password of 8 characters, login does not", async () => {
  loggedIn.value = false;
  const page = await show("/register");
  const password = () => page.root.querySelector<HTMLInputElement>("#password")!;
  expect(password().minLength).toBe(8);
  expect(document.getElementById(password().getAttribute("aria-describedby")!)?.textContent).toBe("At least 8 characters.");
  page.close();
  const login = await show("/login");
  expect(login.root.querySelector<HTMLInputElement>("#password")!.getAttribute("minlength")).toBeNull();
  login.close();
});

test("a profile that cannot be read can still be logged out of", async () => {
  answer = () => refusal(503, "vault_unavailable");
  const store = await sessions();
  const key = await crypto.subtle.generateKey({ name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  await store.set("session", { id: "s1", key, expiresAt: Date.now() + 60_000, owner: "o1" });
  loggedIn.value = true;
  const page = await show("/account");
  await page.has("We could not read your account");
  await act(() => [...page.root.querySelectorAll<HTMLButtonElement>("main button")].find((one) => one.textContent === "Log out")!.click());
  await page.has("You are logged out.");
  page.close();
  loggedIn.value = undefined;
});
