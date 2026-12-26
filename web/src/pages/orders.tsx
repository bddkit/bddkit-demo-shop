// The customer's orders: the list, and one order with its payment.

import { Fragment, type ComponentChildren } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { loggedIn, logins } from "../account";
import { price, shop, useLoad } from "../catalog";
import { Drawing } from "../drawing";
import { navigate } from "../router";
import type { Failure } from "../shop/client";
import { Heading, Login } from "./account";
import { Amounts, variant } from "./cart";
import type { Line } from "../cart";
import { Loading, Message } from "./parts";

const STATUS = { awaiting_payment: "Awaiting payment", paid: "Paid", cancelled: "Cancelled", expired: "Expired" };

type Address = { recipient: string; line1: string; line2?: string; city: string; postcode: string; country: string };
type Order = {
  id: string;
  status: keyof typeof STATUS;
  items: Line[];
  items_cents: number;
  delivery_cents: number;
  total_cents: number;
  vat_cents: number;
  payment_url: string;
  expires_at: string;
  created_at: string;
  address: Address;
};

const day = (at: string) => new Date(at).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" });

const Status = ({ of }: { of: Order["status"] }) => <span class={`status ${of}`}>{STATUS[of]}</span>;

/** A guest gets the login form at the same address. */
function Mine({ at, children }: { at: string; children: ComponentChildren }) {
  if (loggedIn.value) return <Fragment key={logins.value}>{children}</Fragment>;
  if (loggedIn.value === false) return <Login query={`?next=${encodeURIComponent(at)}`} next={at} />;
  return <Loading plates={1} />;
}

function Unread({ what, retry, children = "Nothing has changed. Try again in a minute." }: { what: string; retry: () => void; children?: string }) {
  return (
    <Message heading={`We could not reach ${what}`} level="h2" bad>
      <p>{children}</p>
      <button type="button" class="secondary" onClick={retry}>
        Try again
      </button>
    </Message>
  );
}

function List() {
  const { data, error, retry } = useLoad<{ items: Order[] }>("orders");
  // The browser may have lost the session without a word, as when its data is cleared.
  useEffect(() => {
    if (error?.code === "unauthorized") loggedIn.value = false;
  }, [error]);
  return (
    <div class="cart">
      <Heading>Your orders</Heading>
      {error ? (
        <Unread what="your orders" retry={retry} />
      ) : !data ? (
        <Loading plates={1} />
      ) : data.items.length === 0 ? (
        <>
          <p>You have no orders yet.</p>
          <p>
            <a href="/">Go to the home page</a>
          </p>
        </>
      ) : (
        <ul class="orders">
          {data.items.map((order) => (
            <li key={order.id}>
              <a href={`/orders/${order.id}`}>{order.id}</a>
              <span>{day(order.created_at)}</span>
              <span class="price">{price(order.total_cents)}</span>
              <Status of={order.status} />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export const Orders = () => (
  <Mine at="/orders">
    <List />
  </Mine>
);

/** How often an order that waits for its payment is asked for. */
const POLL_MS = 2000;

/** A call that throws is a shop that was not reached. */
const unreached = (): Failure => ({ ok: false, status: 0, code: "unreachable", message: "" });

const fetchOrder = (id: string) => shop.request<Order>("GET", `orders/${encodeURIComponent(id)}`).catch(unreached);

/** The order, asked for again while it can still change. `again` asks now. */
function useOrder(id: string) {
  const [order, setOrder] = useState<Order>();
  const [error, setError] = useState<Failure>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let live = true;
    let next: ReturnType<typeof setTimeout>;
    const ask = async () => {
      const result = await fetchOrder(id);
      if (!live) return;
      // A failed ask keeps the order that is shown.
      if (result.ok) setOrder(result.data);
      setError(result.ok ? undefined : result);
      if (!result.ok && result.code === "unauthorized") loggedIn.value = false;
      // ponytail: the whole order each time, its address decrypted by Vault; a status route if that costs.
      else if (result.ok ? result.data.status === "awaiting_payment" : result.code !== "order_not_found") next = setTimeout(ask, POLL_MS);
    };
    void ask();
    return () => {
      live = false;
      clearTimeout(next);
    };
  }, [id, attempt]);
  const again = async () => {
    const result = await fetchOrder(id);
    if (result.ok) setOrder(result.data);
    setAttempt((n) => n + 1);
  };
  return { order, error, again };
}

function timeLeft(ms: number): string {
  if (ms <= 0) return "The time to pay is over.";
  // The shop's time is known to the second only: without the margin a new order has a minute more.
  return ms <= 61_000 ? "Less than a minute left to pay." : `${Math.ceil((ms - 1000) / 60_000)} minutes left to pay.`;
}

/** Why a cancel did not happen, or nothing once that no longer matters. The order says what it is now. */
function kept(code: Failure["code"], status: Order["status"]): string | undefined {
  const waits = status === "awaiting_payment";
  if (code === "order_not_open")
    return waits
      ? "Your card was being checked, so the order was not cancelled. If it still awaits payment in a moment, try again."
      : "The order was not cancelled: it can no longer be.";
  if (!waits) return undefined;
  if (code === "payment_unavailable") return "The payment provider does not answer. Your order is as it was. Try again in a minute.";
  if (code === "vault_unavailable") return "We could not reach our vault. Your order is as it was. Try again in a minute.";
  return "We could not tell whether your order was cancelled. Its status is shown above; try again in a minute.";
}

function Payment({ order, again }: { order: Order; again: () => Promise<void> }) {
  const [busy, setBusy] = useState(false);
  const [refusal, setRefusal] = useState<Failure["code"]>();
  // Two presses come before the button is drawn as disabled.
  const sending = useRef(false);
  // An answer may come after the reader has left.
  const here = useRef(true);
  useEffect(() => () => void (here.current = false), []);
  const cancel = async () => {
    if (sending.current) return;
    sending.current = true;
    setBusy(true);
    setRefusal(undefined);
    const result = await shop.request("POST", `orders/${order.id}/cancel`).catch(unreached);
    if (!here.current) return;
    if (result.ok) return navigate("/orders");
    // The order first, so that the refusal is said of what it is now.
    await again();
    sending.current = false;
    setBusy(false);
    setRefusal(result.code);
  };
  const said = refusal && kept(refusal, order.status);
  // The pressed button was disabled, so the reader is taken to what came of it.
  const alert = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (refusal) alert.current?.focus();
  }, [refusal]);
  const left = Date.parse(order.expires_at) - shop.now();
  const open = order.status === "awaiting_payment" && left > 0;
  // Read before the buttons are taken away: a reader who was on one goes to the heading.
  const buttons = useRef<HTMLDivElement>(null);
  const held = buttons.current?.contains(document.activeElement);
  useLayoutEffect(() => {
    const heading = document.querySelector<HTMLElement>("main h1");
    if (!held || buttons.current || !heading) return;
    heading.tabIndex = -1;
    heading.focus();
  });
  return (
    <>
      <div role="alert" ref={alert} tabIndex={-1}>
        {said && (
          <div class="message bad">
            <p>{said}</p>
          </div>
        )}
      </div>
      {order.status === "awaiting_payment" && (
        <div class="pay">
          <p>{timeLeft(left)}</p>
          {open && <p>If you have just paid, this page changes by itself in a moment.</p>}
        </div>
      )}
      {open && (
        <div class="pay" ref={buttons}>
          <a class="button" href={order.payment_url}>
            Pay
          </a>
          <button type="button" class="secondary bad" disabled={busy} onClick={cancel}>
            {busy ? "Cancelling…" : "Cancel order"}
          </button>
        </div>
      )}
    </>
  );
}

function Detail({ order }: { order: Order }) {
  const { recipient, line1, line2, postcode, city, country } = order.address;
  return (
    <>
      <table class="lines">
        <thead>
          <tr>
            <th scope="col">Item</th>
            <th scope="col">Quantity</th>
            <th scope="col">Total</th>
          </tr>
        </thead>
        <tbody>
          {order.items.map((line) => (
            <tr key={line.sku}>
              <td class="item">
                <div>
                  <Drawing slug={line.slug} name={line.name} attributes={line.attributes} />
                  <div>
                    {/* An item of an old order may name no product. */}
                    {line.slug ? <a href={`/product/${line.slug}?sku=${encodeURIComponent(line.sku)}`}>{line.name}</a> : line.name}
                    <p class="line">{variant(line).join(", ")}</p>
                  </div>
                </div>
              </td>
              <td>
                {/* A phone does not show the head of the table. */}
                <span class="narrow">Quantity: </span>
                {line.quantity}
              </td>
              <td class="price">{price(line.price_cents * line.quantity)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <Amounts held={order} />
      <h2>Delivery address</h2>
      <address>
        {[recipient, line1, line2, `${postcode} ${city}`, country].filter(Boolean).map((part, index) => (
          <div key={index}>{part}</div>
        ))}
      </address>
    </>
  );
}

function One({ id }: { id: string }) {
  const { order, error, again } = useOrder(id);
  if (error?.code === "order_not_found")
    return (
      <div class="cart">
        <Heading>Order not found</Heading>
        <p>You have no order at this address.</p>
        <p>
          <a href="/orders">Go to your orders</a>
        </p>
      </div>
    );
  return (
    <div class="cart">
      <Heading>Your order</Heading>
      {!order ? (
        error ? (
          // The provider sends a customer here right after the card: the order is asked for again by itself.
          <Unread what="your order" retry={again}>
            If you have just paid, your payment is not lost. This page asks again by itself.
          </Unread>
        ) : (
          <Loading plates={1} />
        )
      ) : (
        <>
          {/* There before the status changes, so that the change is announced. */}
          <div class="order-status" aria-live="polite">
            <Status of={order.status} />
          </div>
          <Payment order={order} again={again} />
          <p class="line">
            Order number {order.id}, placed {day(order.created_at)}. <a href="/orders">Your orders</a>
          </p>
          <Detail order={order} />
        </>
      )}
    </div>
  );
}

export const OrderPage = ({ id }: { id: string }) => (
  <Mine at={`/orders/${encodeURIComponent(id)}`}>
    <One id={id} />
  </Mine>
);
