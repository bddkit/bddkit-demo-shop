import { path } from "./router";

const SHOP = "bddkit demo shop";

// The heading of each page. The design and the content come with later tasks.
const PAGES = new Map([
  ["/", SHOP],
  ["/cart", "Cart"],
]);

export function App() {
  const heading = PAGES.get(path.value) ?? "Page not found";
  document.title = heading === SHOP ? SHOP : `${heading} - ${SHOP}`;
  return (
    <>
      <header>
        <nav aria-label="Shop">
          <a href="/">{SHOP}</a> <a href="/cart">Cart</a>
        </nav>
      </header>
      <main>
        <h1>{heading}</h1>
      </main>
    </>
  );
}
