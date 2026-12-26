// What the account pages share: who is logged in, what brought the visitor to a
// form, and the shop's words for a refusal.

import { signal } from "@preact/signals";
import { shop } from "./catalog";
import type { ErrorCode, SessionChange } from "./shop/client";

/** `undefined` until IndexedDB has answered. */
export const loggedIn = signal<boolean | undefined>(undefined);
/** The address typed last, for the next form. Only here: not in a URL or in storage. */
export const email = signal("");
/** What the login form says above its fields. */
export const note = signal<"confirmed" | "out">();
/** Counts the logins, this tab's and others': what was read for one is not the next one's. */
export const logins = signal(0);
/** The checkout's fields, so that a login in the middle of it loses nothing. Only here, as `email`. */
export const address: Record<string, string> = {};
export const forgetAddress = () => Object.keys(address).forEach((name) => delete address[name]);
let addressOf: string | undefined;
/** The fields are one customer's: another who logs in finds them empty. */
export function claimAddress(owner: string) {
  if (owner !== addressOf) forgetAddress();
  addressOf = owner;
}
/** A session that stopped by itself: where the customer was, and its name. */
export const ended = signal<{ at: string; name: string }>();

const NAMES: Record<string, string> = { "/account": "your account", "/cart": "your cart", "/checkout": "your checkout", "/orders": "your orders" };

function changed(change: SessionChange) {
  loggedIn.value = change === "in";
  if (change === "in") logins.value++;
  if (change === "out") forgetAddress();
  note.value = change === "out" ? "out" : undefined;
  // The page stays. What is said about it is shown where the customer is.
  const heading = document.querySelector("main h1")?.textContent;
  const name = NAMES[location.pathname] ?? (location.pathname.startsWith("/orders/") ? "your order" : heading) ?? "the page you were on";
  ended.value = change === "ended" ? { at: location.pathname + location.search, name } : undefined;
}

/** Follows the session. The result stops that. */
export function watch(): () => void {
  let heard = false;
  const stop = shop.onSessionChange((change) => {
    heard = true;
    changed(change);
  });
  // A change that was heard is newer than this answer, which may come after it.
  void shop.loggedIn().then((is) => {
    if (!heard) loggedIn.value = is;
  });
  return stop;
}

/** Where a login leads: the `next` of the query, if it is an address of this shop. */
export function returnPath(query: string): string {
  const next = new URLSearchParams(query).get("next");
  if (next) {
    try {
      const url = new URL(next, location.origin);
      // `//host` as a path would name another site.
      if (url.origin === location.origin && !url.pathname.startsWith("//")) return url.pathname + url.search;
    } catch {
      // Not an address.
    }
  }
  return "/account";
}

export type Field = "email" | "code" | "password";

const REFUSALS: Partial<Record<ErrorCode, { field?: Field; text: string }>> = {
  email_taken: { field: "email", text: "This address already has an account." },
  code_invalid: { field: "code", text: "That code is not right. Check the letter and type it again." },
  code_expired: { field: "code", text: "That code has expired. Send a new code and use the one in the new letter." },
  attempts_exceeded: { field: "code", text: "No attempts are left for this code. Send a new code." },
  email_not_confirmed: { text: "Your address is not confirmed yet." },
  invalid_credentials: { field: "password", text: "The address or the password is wrong. Check both and try again." },
  wrong_proof: { text: "The shop could not prove who it is, so you are not logged in. Try again in a minute." },
  no_storage: { text: "Your browser does not let the shop keep your login. Allow this shop to store data, or leave the private window, and try again." },
  invalid_request: { text: "The shop cannot read what is in the form. Check each field and try again." },
  vault_unavailable: { text: "We could not reach our vault. What you typed is still here; try again in a minute." },
};

export const refused = (code: ErrorCode): { field?: Field; text: string } => ({
  field: undefined,
  text: "We could not reach the shop. What you typed is still here; try again in a minute.",
  ...REFUSALS[code],
});
