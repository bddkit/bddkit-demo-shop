// The cart and the checkout: the lines, the amounts, the address and the order.

import { signal } from "@preact/signals";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { address, forgetAddress, loggedIn, logins, refused } from "../account";
import { cart, change, dropped, refresh, short, type Cart as Held, type Line } from "../cart";
import { price, shop } from "../catalog";
import { COUNTRIES } from "../countries";
import { Drawing } from "../drawing";
import { path } from "../router";
import type { Failure } from "../shop/client";
import { DEMO, Field, Heading, input, Login, stay } from "./account";
import { Loading, Message, title } from "./parts";

/** The shop delivers free from this sum of goods. */
const FREE_FROM_CENTS = 10_000;

/** Reads the cart when the page opens and after a login. */
function useCart() {
  const [error, setError] = useState<Failure>();
  const read = () => refresh().then((result) => setError(result.ok ? undefined : result));
  useEffect(() => void read(), [logins.value]);
  return { held: cart.value, error, retry: () => void read() };
}

function Unread({ error, retry }: { error?: Failure; retry: () => void }) {
  if (!error) return <Loading plates={1} />;
  return (
    <Message heading="We could not reach your cart" level="h2" bad>
      <p>Your cart is as it was. Try again in a minute.</p>
      <button type="button" class="secondary" onClick={retry}>
        Try again
      </button>
    </Message>
  );
}

/** What the last change of the cart did. */
const said = signal("");

/**
 * Said, not shown: the line shows it. Outside the page, so that it stays when
 * the last line takes the table away, and alone reads it, so that nothing else
 * is drawn again.
 */
export function Said() {
  useLayoutEffect(() => void (said.value = ""), [path.value]);
  return (
    <p role="status" class="hidden">
      {said}
    </p>
  );
}

/** What names a line besides the product: the size and the colour that were chosen. */
export const variant = ({ attributes: { size, color } }: Line) => [size, color].filter(Boolean);

function Lines({ items }: { items: Line[] }) {
  const [busy, setBusy] = useState<string>();
  const [note, setNote] = useState("");
  const set = async (sku: string, quantity: number) => {
    setNote("");
    said.value = "";
    const at = items.findIndex((line) => line.sku === sku);
    const label = [items[at]!.name, ...variant(items[at]!)].join(", ");
    if (!quantity) setBusy(sku);
    const failure = await change(sku, quantity).catch(() => true);
    setBusy(undefined);
    if (failure) setNote("We could not change your cart. Check what it holds and try again.");
    else if (quantity) said.value = `Quantity of ${label} is now ${quantity}.`;
    else {
      said.value = `${label} was removed from your cart.`;
      // The pressed button left with its line. The line that took its place
      // takes the focus, and the page stays where it is.
      // Read now: another line may have left while this one was on its way.
      const left = cart.value?.items ?? [];
      const next = left[at] ?? left.at(-1);
      if (next) return document.getElementById(`item-${next.sku}`)?.focus({ preventScroll: true });
      // The heading of a page that was loaded, not moved to, takes no focus by itself.
      const heading = document.querySelector<HTMLElement>("main h1");
      // The reader may have left while the line was on its way out.
      if (!heading) return;
      heading.tabIndex = -1;
      heading.focus();
    }
  };
  return (
    <>
      <table class="lines">
        <thead>
          <tr>
            <th scope="col">Item</th>
            <th scope="col">Quantity</th>
            <th scope="col">Total</th>
            <th scope="col">
              <span class="hidden">Change</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {items.map((line) => {
            const label = [line.name, ...variant(line)].join(", ");
            const isShort = short.value.includes(line.sku);
            return (
              <tr key={line.sku} class={isShort ? "short" : undefined}>
                <td class="item">
                  {/* The cell stays a cell, so that the row's rules line up. */}
                  <div>
                    <Drawing slug={line.slug} name={line.name} attributes={line.attributes} />
                    <div>
                      <a id={`item-${line.sku}`} href={`/product/${line.slug}?sku=${encodeURIComponent(line.sku)}`}>{line.name}</a>
                      <p class="line">{variant(line).join(", ")}</p>
                      {isShort && <p class="sold-out">Not enough in stock</p>}
                    </div>
                  </div>
                </td>
                <td>
                  <label class="quantity" for={`quantity-${line.sku}`}>
                    Quantity<span class="hidden"> of {label}</span>
                  </label>
                  <select id={`quantity-${line.sku}`} value={String(line.quantity)} onChange={(event) => void set(line.sku, Number(event.currentTarget.value))}>
                    {Array.from({ length: 10 }, (_, index) => (
                      <option key={index} value={String(index + 1)}>
                        {index + 1}
                      </option>
                    ))}
                  </select>
                </td>
                <td class="price">{price(line.price_cents * line.quantity)}</td>
                <td>
                  <button type="button" class="secondary bad" disabled={busy === line.sku} onClick={() => void set(line.sku, 0)}>
                    {busy === line.sku ? "Removing…" : "Remove"}
                    <span class="hidden"> {label}</span>
                  </button>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <p role="status" class="note bad">
        {note}
      </p>
    </>
  );
}

export function Amounts({ held }: { held: Pick<Held, "items_cents" | "delivery_cents" | "total_cents" | "vat_cents"> }) {
  return (
    <table class="totals">
      <tbody>
        {[
          ["Goods", price(held.items_cents)],
          ["Delivery", held.delivery_cents ? price(held.delivery_cents) : "Free"],
          ["Total", price(held.total_cents)],
          ["VAT included", price(held.vat_cents)],
        ].map(([name, value]) => (
          <tr key={name}>
            <th scope="row">{name}</th>
            <td>{value}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Totals({ held }: { held: Held }) {
  return (
    <>
      <Amounts held={held} />
      <p>{held.delivery_cents ? `Add ${price(FREE_FROM_CENTS - held.items_cents)} more for free delivery.` : "Delivery is free."}</p>
    </>
  );
}

const Empty = () => (
  <>
    <p>Your cart is empty.</p>
    <p>
      <a href="/">Go to the home page</a>
    </p>
  </>
);

/** Above whatever page the login leads to. */
export function DroppedNote() {
  return (
    <div role="status">
      {dropped.value.length > 0 && (
        <div class="message">
          <p>
            Your cart was full. These did not fit: {dropped.value.join(", ")}. A cart holds 50 different items. <a href="/cart">Go to your cart</a>
          </p>
        </div>
      )}
    </div>
  );
}

/** From this many lines on, the total and the way on are also above them. */
const LONG_CART = 4;

const CheckOut = () => (
  <a class="button" href={loggedIn.value === false ? "/login?next=%2Fcheckout" : "/checkout"}>
    Check out
  </a>
);

export function Cart() {
  const { held, error, retry } = useCart();
  // Read once: the note goes when its cart is left.
  useEffect(() => () => void (dropped.value = []), []);
  // Kept until the page is left: taking it away would move the lines up.
  const long = useRef(false);
  long.current ||= (held?.items.length ?? 0) >= LONG_CART;
  return (
    <div class="cart">
      <Heading>Cart</Heading>
      {!held ? (
        <Unread error={error} retry={retry} />
      ) : held.items.length === 0 ? (
        <Empty />
      ) : (
        <>
          {long.current && (
            <div class="top">
              <p>
                Total <span class="price">{price(held.total_cents)}</span>
              </p>
              <CheckOut />
            </div>
          )}
          <Lines items={held.items} />
          <Totals held={held} />
          <CheckOut />
        </>
      )}
    </div>
  );
}

const FIELDS = [
  { id: "recipient", label: "Full name", autocomplete: "name", maxLength: 200 },
  { id: "line1", label: "Address", autocomplete: "address-line1", maxLength: 200 },
  { id: "line2", label: "Address, second line (optional)", autocomplete: "address-line2", maxLength: 200, required: false },
  { id: "city", label: "City", autocomplete: "address-level2", maxLength: 200 },
  { id: "postcode", label: "Postcode", autocomplete: "postal-code", maxLength: 32 },
];

function Country() {
  // Set once, as the fields' `defaultValue`: a select held to `address` would lose
  // what was picked when a redraw comes before `address` has heard of it.
  const select = useRef<HTMLSelectElement>(null);
  useLayoutEffect(() => void (select.current!.value = address.country ?? ""), []);
  return (
    <div>
      <label for="country">Country</label>
      <select id="country" ref={select} required autocomplete="country" onChange={(event) => void (address.country = event.currentTarget.value)}>
        <option value="">Choose a country</option>
        {COUNTRIES.map(([code, name]) => (
          <option key={code} value={code}>
            {name}
          </option>
        ))}
      </select>
    </div>
  );
}

/** What is about to be ordered; the cart's page changes it. */
function Summary({ items }: { items: Line[] }) {
  return (
    <>
      <h2>Your items</h2>
      <ul class="summary">
        {items.map((line) => (
          <li key={line.sku}>
            <span>
              {line.quantity} × {[line.name, ...variant(line)].join(", ")}
              {short.value.includes(line.sku) && <span class="sold-out"> Not enough in stock</span>}
            </span>
            <span class="price">{price(line.price_cents * line.quantity)}</span>
          </li>
        ))}
      </ul>
      <p>
        <a href="/cart">Edit cart</a>
      </p>
    </>
  );
}

function refusal(failure: Failure): string {
  if (failure.code === "payment_unavailable") return "The payment provider does not answer. Nothing was ordered and your cart is as it was. Try again in a minute.";
  // Each of these can come after the order was written.
  if (["unreachable", "unavailable", "internal"].includes(failure.code)) return "We could not tell whether your order was placed. If your cart is empty, it was. Check it before you try again.";
  return refused(failure.code).text;
}

function Order() {
  const { held, error, retry } = useCart();
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState("");
  // Two presses come before the button is drawn as disabled.
  const sending = useRef(false);
  useEffect(() => {
    // Back from the provider may bring the page as it was left, busy.
    const back = (event: PageTransitionEvent) => event.persisted && location.reload();
    addEventListener("pageshow", back);
    return () => removeEventListener("pageshow", back);
  }, []);
  const anyShort = held?.items.some((line) => short.value.includes(line.sku));
  // The lines stay from a refusal for stock until the next answer.
  const [stock, setStock] = useState(false);
  // The button is below the form and a refusal is said above it: go there, each time.
  const [refusals, setRefusals] = useState(0);
  const said = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (refusals) said.current?.focus();
  }, [refusals]);

  const refuse = async (failure: Failure, was: Held) => {
    // Whatever the reason, the cart may not be what the page shows.
    const read = await refresh();
    const skus = failure.code === "out_of_stock" ? (failure.skus ?? []) : [];
    const marked = read.ok && read.data.items.some((line) => skus.includes(line.sku));
    short.value = skus;
    setStock(marked);
    if (failure.code === "cart_changed") {
      const now = read.ok ? read.data.total_cents : undefined;
      setNotice(
        now === undefined
          ? "Your cart or a price changed. Try again in a minute."
          : now === was.total_cents
            ? `Your cart or a price changed. The total is still ${price(now)}. Check it and place the order again.`
            : `The total was ${price(was.total_cents)} and is now ${price(now)}. Check it and place the order again.`,
      );
    } else if (failure.code === "out_of_stock") {
      if (!marked) setNotice("Some of your cart is not in stock. Check it and place the order again.");
    } else if (failure.code !== "cart_empty") setNotice(refusal(failure));
    setRefusals((count) => count + 1);
  };

  const send = async (form: HTMLFormElement) => {
    if (sending.current || !held) return;
    sending.current = true;
    setBusy(true);
    setNotice("");
    const fields = Object.fromEntries([...FIELDS.map(({ id }) => id), "country"].map((id) => [id, input(form, id).value.trim()]).filter(([, value]) => value));
    // A call that throws says nothing of the order.
    const result = await shop
      .request<{ payment_url: string }>("POST", "orders", { address: fields, total_cents: held.total_cents })
      .catch((): Failure => ({ ok: false, status: 0, code: "unreachable", message: "" }));
    if (result.ok) {
      // The page is left: the button stays busy until it is gone.
      short.value = [];
      forgetAddress();
      location.assign(result.data.payment_url);
      return;
    }
    if (result.code !== "unauthorized") await refuse(result, held);
    sending.current = false;
    setBusy(false);
  };

  return (
    <div class="checkout">
      <Heading>Checkout</Heading>
      <div role="alert" ref={said} tabIndex={-1}>
        {anyShort && (
          <div class="message bad">
            <p>There is not enough in stock of the lines marked below. Remove them or lower the quantity, then place the order again.</p>
          </div>
        )}
        {notice && (
          <div class="message">
            <p>{notice}</p>
          </div>
        )}
      </div>
      {!held ? (
        <Unread error={error} retry={retry} />
      ) : held.items.length === 0 ? (
        <Empty />
      ) : (
        <>
          {stock && <Lines items={held.items} />}
          <div class="account">
            <form method="post" onSubmit={stay(send)}>
              <h2>Delivery address</h2>
              {FIELDS.map((field) => (
                <Field key={field.id} {...field} defaultValue={address[field.id]} onInput={(event) => void (address[field.id] = event.currentTarget.value)} />
              ))}
              <Country />
              {/* After a refusal for stock the lines are above, where they can be changed. */}
              {!stock && <Summary items={held.items} />}
              <Totals held={held} />
              <p class="line">{DEMO}</p>
              <button disabled={busy}>{busy ? "Placing the order…" : "Place order and pay"}</button>
            </form>
          </div>
        </>
      )}
    </div>
  );
}

export function Checkout() {
  title("Checkout");
  if (loggedIn.value) return <Order key={logins.value} />;
  if (loggedIn.value === false) return <Login query="?next=%2Fcheckout" next="/checkout" />;
  return <Loading plates={1} />;
}
