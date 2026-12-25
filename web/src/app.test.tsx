import { render } from "preact";
import { act } from "preact/test-utils";
import { expect, test } from "vitest";
import { App } from "./app";
import { path } from "./router";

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
