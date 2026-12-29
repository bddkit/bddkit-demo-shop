import { useEffect, useLayoutEffect, useRef } from "preact/hooks";
import { loggedIn, watch } from "./account";
import { count, forget, refresh } from "./cart";
import { DEPARTMENTS, shop } from "./catalog";
import { Account, Confirm, Login, Register, SessionNote } from "./pages/account";
import { Cart, Checkout, DroppedNote, Said } from "./pages/cart";
import { Home } from "./pages/home";
import { Listing } from "./pages/list";
import { OrderPage, Orders } from "./pages/orders";
import { NotFound, SHOP } from "./pages/parts";
import { ProductPage } from "./pages/product";
import { navigate, path, search } from "./router";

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
  const order = under("/orders/", at);
  if (at === "/") return <Home shop={SHOP} />;
  if (at === "/cart") return <Cart />;
  if (at === "/checkout") return <Checkout />;
  if (at === "/register") return <Register query={query} />;
  if (at === "/confirm") return <Confirm query={query} />;
  if (at === "/login") return <Login key={query} query={query} />;
  if (at === "/account") return <Account />;
  if (at === "/orders") return <Orders />;
  if (order) return <OrderPage key={at} id={order} />;
  if (at === "/search") return <Listing key={at} query={query} />;
  if (category) return <Listing key={at} category={category} query={query} />;
  if (product) return <ProductPage key={at} slug={product} query={query} />;
  return <NotFound />;
}

export function App() {
  useEffect(() => {
    // First: the cart's request may find that the session has ended.
    const stops = [
      watch(),
      shop.onSessionChange(() => {
        forget();
        void refresh();
      }),
    ];
    void refresh();
    return () => stops.forEach((stop) => stop());
  }, []);
  // The search box follows the address. Not by `value`: a redraw, as when the
  // cart arrives, would take what is being typed.
  const box = useRef<HTMLInputElement>(null);
  const q = path.value === "/search" ? (new URLSearchParams(search.value).get("q") ?? "") : "";
  useLayoutEffect(() => {
    box.current!.value = q;
  }, [q]);
  const find = (event: Event) => {
    event.preventDefault();
    const q = String(new FormData(event.target as HTMLFormElement).get("q")).trim();
    navigate(q ? `/search?${new URLSearchParams({ q })}` : "/search");
  };
  return (
    <>
      {/* The router leaves a link within the page to the browser. */}
      <a class="skip" href="#main">
        Skip to content
      </a>
      <header class="sheet">
        <div class="masthead">
          <a class="name" href="/">
            {SHOP}
          </a>
          <div>
            {/* Neither until the session is known; `.account-place` in base.css holds the place of "Log in". */}
            <span class="account-place">
              {loggedIn.value !== undefined && <a href={loggedIn.value ? "/account" : "/login"}>{loggedIn.value ? "Your account" : "Log in"}</a>}
            </span>
            <a href="/cart">{count.value ? `Cart (${count})` : "Cart"}</a>
          </div>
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
              <input ref={box} type="search" name="q" />
            </label>
            <button class="secondary">Search</button>
          </form>
        </div>
      </header>
      <main id="main" class="sheet">
        <SessionNote />
        <DroppedNote />
        <Page at={path.value} query={search.value} />
      </main>
      <Said />
      <footer class="sheet">
        <p>This is a demo shop: nothing is shipped and no money moves. It is the test target of bddkit.</p>
      </footer>
    </>
  );
}
