import { afterEach, beforeEach, expect, test } from "vitest";
import { path, search, start } from "./router";

let stop: () => void;
beforeEach(() => {
  history.replaceState(null, "", "/");
  stop = start();
});
afterEach(() => {
  stop();
  document.body.innerHTML = "";
});

// Returns whether the browser is left to follow the link itself.
function click(html: string, init: MouseEventInit = {}): boolean {
  document.body.innerHTML = html;
  const target = document.querySelector("a span") ?? document.querySelector("a")!;
  let followed = false;
  // Last in line: sees what the router did and keeps jsdom from navigating.
  const spy = (event: Event) => {
    followed = !event.defaultPrevented;
    event.preventDefault();
  };
  addEventListener("click", spy);
  target.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, ...init }));
  removeEventListener("click", spy);
  return followed;
}

test("a link of the shop changes the path without a load", () => {
  expect(click('<a href="/cart?x=1"><span>Cart</span></a>')).toBe(false);
  expect(path.value).toBe("/cart");
  expect(location.pathname + location.search).toBe("/cart?x=1");
});

test("the back button brings the earlier path", async () => {
  click('<a href="/cart">Cart</a>');
  const popped = new Promise((resolve) => addEventListener("popstate", resolve, { once: true }));
  history.back();
  await popped;
  expect(path.value).toBe("/");
});

test.each([
  ["another site", '<a href="https://example.com/cart">x</a>', {}],
  ["a new tab", '<a href="/cart" target="_blank">x</a>', {}],
  ["a download", '<a href="/cart" download>x</a>', {}],
  ["a place on this page", '<a href="/#main">x</a>', {}],
  ["a modified click", '<a href="/cart">x</a>', { ctrlKey: true }],
  ["another button", '<a href="/cart">x</a>', { button: 1 }],
])("the browser follows %s", (_name, html, init) => {
  expect(click(html, init)).toBe(true);
  expect(path.value).toBe("/");
});

// jsdom has no scrolling and the hook needs a component, so the address alone is read here.
test("the query of the address is followed, and Back brings the earlier one", async () => {
  click('<a href="/category/home?attr.material=oak">x</a>');
  expect(search.value).toBe("?attr.material=oak");
  const popped = new Promise((resolve) => addEventListener("popstate", resolve, { once: true }));
  history.back();
  await popped;
  expect(search.value).toBe("");
});
