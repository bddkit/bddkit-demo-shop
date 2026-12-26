// The one way the pages talk to the shop. A request is signed when the browser
// holds a session and names the guest's cart otherwise.

import { sign } from "./hawk";
import * as srp from "./srp";
import { get, remove, set } from "./store";

/** The codes of the shop's errors, and two of this client. */
export type ErrorCode =
  | "attempts_exceeded"
  | "cart_changed"
  | "cart_empty"
  | "cart_full"
  | "cart_not_found"
  | "code_expired"
  | "code_invalid"
  | "email_not_confirmed"
  | "email_taken"
  | "internal"
  | "invalid_credentials"
  | "invalid_filter"
  | "invalid_quantity"
  | "invalid_request"
  | "method_not_allowed"
  | "not_found"
  | "order_not_found"
  | "order_not_open"
  | "out_of_stock"
  | "payment_unavailable"
  | "product_not_found"
  | "unauthorized"
  | "unavailable"
  | "vault_unavailable"
  /** No answer came. */
  | "unreachable"
  /** The shop did not prove that it knows the key. */
  | "wrong_proof";

export type Failure = { ok: false; status: number; code: ErrorCode; message: string; skus?: string[] };
export type Result<T = unknown> = { ok: true; status: number; data: T } | Failure;
export type Method = "GET" | "POST" | "PUT" | "DELETE";
export type Form = { email: string; name: string; phone: string; password: string };

type Session = { id: string; key: CryptoKey; /** By the browser's clock. */ expiresAt: number };

/** A signature this far from the shop's time is worth signing again: the shop refuses at 60 seconds. */
const SKEW_MS = 30_000;

const failure = (status: number, code: ErrorCode, message: string): Failure => ({ ok: false, status, code, message });

async function read<T>(response: Response): Promise<Result<T>> {
  const { status, ok } = response;
  let body: any;
  try {
    const text = await response.text();
    body = text ? JSON.parse(text) : undefined;
  } catch {
    body = null;
  }
  if (ok && body !== null) return { ok, status, data: body as T };
  if (body?.error?.code) return { ...body.error, ok: false, status };
  // Not the shop's own answer: a proxy's, or one cut short.
  const down = status === 502 || status === 503 || status === 504;
  return failure(status, down ? "unavailable" : "internal", "the answer cannot be read");
}

export function createShop(origin: string = location.origin) {
  /** How far the shop's clock is ahead, from the `Date` of its answers. */
  let ahead = 0;
  const listeners = new Set<() => void>();
  const tabs = new BroadcastChannel("shop-session");
  const tell = () => listeners.forEach((listener) => listener());
  tabs.onmessage = tell;
  const changed = () => {
    tell();
    tabs.postMessage(null);
  };

  async function end(id: string) {
    if (await remove("session", id)) changed();
  }

  async function current(): Promise<Session | undefined> {
    const session = await get<Session>("session");
    if (session && session.expiresAt <= Date.now()) {
      await end(session.id);
      return undefined;
    }
    return session;
  }

  /** `path` is under `/api/v1/`; `data` goes as JSON. */
  async function request<T = unknown>(method: Method, path: string, data?: unknown): Promise<Result<T>> {
    return send<T>(await current(), method, path, data);
  }

  async function send<T>(session: Session | undefined, method: Method, path: string, data?: unknown): Promise<Result<T>> {
    const url = new URL(`/api/v1/${path}`, origin);
    // Not sent, so not to be signed.
    url.hash = "";
    const body = data === undefined ? undefined : JSON.stringify(data);
    for (let again = false; ; again = true) {
      const headers: Record<string, string> = {};
      if (body !== undefined) headers["content-type"] = "application/json";
      let ts = 0;
      if (session) {
        ts = Math.floor((Date.now() + ahead) / 1000);
        const nonce = crypto.randomUUID();
        headers.authorization = await sign(session.key, session.id, { method, url, body, ts, nonce });
      } else {
        const token = await get<string>("guest");
        if (token) headers["x-cart-token"] = token;
      }
      let response: Response;
      try {
        // Not from a cache, whose `Date` would be old.
        response = await fetch(url, { method, headers, body, cache: "no-store" });
      } catch {
        return failure(0, "unreachable", "the shop cannot be reached");
      }
      const date = Date.parse(response.headers.get("date") ?? "");
      if (!Number.isNaN(date)) ahead = date - Date.now();
      const result = await read<T>(response);
      if (session && !result.ok && result.code === "unauthorized") {
        // Refused before anything was done, so it can be sent again. A tab that
        // has just loaded does not know the shop's time yet.
        if (!again && Math.abs(ts * 1000 - Date.now() - ahead) > SKEW_MS) continue;
        await end(session.id);
      }
      const token = response.headers.get("x-cart-token");
      if (token) await set("guest", token);
      // The guest's cart is gone: merged, or not found. Only that one: another
      // tab may have a new one by now.
      const merge = path === "cart/merge";
      const spent = merge ? (data as { token: string }).token : headers["x-cart-token"];
      if (spent && (result.ok ? merge : result.code === "cart_not_found")) await remove("guest", spent);
      return result;
    }
  }

  return {
    request,

    async register({ password, ...form }: Form): Promise<Result<{ id: string }>> {
      return request("POST", "customers", { ...form, ...(await srp.register(form.email, password)) });
    },

    async login(email: string, password: string): Promise<Result<{ expires_at: string }>> {
      const start = await request<{ login_id: string; salt: string; b: string }>("POST", "auth/srp/start", { email });
      if (!start.ok) return start;
      const wrong = failure(200, "wrong_proof", "the shop did not prove that it knows the key");
      let login_id, proof;
      try {
        const challenge = start.data;
        login_id = challenge.login_id;
        proof = await srp.prove(email, password, challenge.salt, challenge.b);
      } catch {
        return wrong;
      }
      const finish = await request<{ m2: string; session_id: string; expires_at: string }>("POST", "auth/srp/finish", {
        login_id,
        a: proof.a,
        m1: proof.m1,
      });
      if (!finish.ok) return finish;
      const key = await proof.confirm(finish.data?.m2 ?? "");
      if (!key) return wrong;
      const { session_id: id, expires_at } = finish.data;
      await set("session", { id, key, expiresAt: Date.parse(expires_at) - ahead } satisfies Session);
      changed();
      return { ...finish, data: { expires_at } };
    },

    /** Forgets the session here at once, then tells the shop, whose answer may never come. */
    async logout(): Promise<Result<undefined>> {
      const session = await current();
      if (!session) return { ok: true, status: 204, data: undefined };
      await end(session.id);
      return send<undefined>(session, "DELETE", "sessions/current");
    },

    loggedIn: async () => (await current()) !== undefined,

    /** Whether there is a cart to ask for: a customer's, or a guest's token. */
    hasCart: async () => (await current()) !== undefined || (await get<string>("guest")) !== undefined,

    /** Called after a login or a logout, in this tab or another. */
    onSessionChange(listener: () => void) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}
