import { useEffect } from "preact/hooks";
import { count, refresh } from "./cart";
import { DEPARTMENTS, shop } from "./catalog";
import { Home } from "./pages/home";
import { Listing } from "./pages/list";
import { NotFound, SHOP, title } from "./pages/parts";
import { ProductPage } from "./pages/product";
import { navigate, path, search, useSettled } from "./router";

function Cart() {
  useSettled(true);
  return <h1>Cart</h1>;
}

/** The part of the path after `prefix`, when that is all there is left. */
function under(prefix: string, address: string): string | undefined {
  const rest = address.startsWith(prefix) ? address.slice(prefix.length) : "";
  if (!rest || rest.includes("/")) return undefined;
  try {
    return decodeURIComponent(rest);
  } catch {
    return undefined;
  }
}

function Page({ at, query }: { at: string; query: string }) {
  const category = under("/category/", at);
  const product = under("/product/", at);
  // Each page sets its title once it knows its name.
  title(SHOP);
  if (at === "/") return <Home shop={SHOP} />;
  if (at === "/cart") {
    title("Cart");
    return <Cart />;
  }
  if (at === "/search") return <Listing key={at} query={query} />;
  if (category) return <Listing key={at} category={category} query={query} />;
  if (product) return <ProductPage key={at} slug={product} query={query} />;
  return <NotFound />;
}

export function App() {
  useEffect(() => {
    void refresh();
    return shop.onSessionChange(() => void refresh());
  }, []);
  const find = (event: Event) => {
    event.preventDefault();
    const q = String(new FormData(event.target as HTMLFormElement).get("q")).trim();
    navigate(q ? `/search?${new URLSearchParams({ q })}` : "/search");
  };
  return (
    <>
      <header class="sheet">
        <div class="masthead">
          <a class="name" href="/">
            {SHOP}
          </a>
          <a href="/cart">{count.value ? `Cart (${count})` : "Cart"}</a>
        </div>
        <div class="index">
          <nav aria-label="Departments">
            {DEPARTMENTS.map(({ slug, name }) => (
              <a key={slug} href={`/category/${slug}`} aria-current={path.value === `/category/${slug}` ? "page" : undefined}>
                {name}
              </a>
            ))}
          </nav>
          <form role="search" action="/search" onSubmit={find}>
            <label>
              Search by name or SKU
              <input type="search" name="q" />
            </label>
            <button class="secondary">Search</button>
          </form>
        </div>
      </header>
      <main class="sheet">
        <Page at={path.value} query={search.value} />
      </main>
      <footer class="sheet">
        <p>This is a demo shop: nothing is shipped and no money moves. It is the test target of bddkit.</p>
      </footer>
    </>
  );
}
