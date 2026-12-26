// @vitest-environment node
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createShop } from "./client";
import vectors from "./srp-vectors.json";
import { hmac, randomWill } from "./testing";

// IndexedDB as a map: what the tabs of one browser share.
const stored = vi.hoisted(() => new Map<string, unknown>());
/** A browser may refuse IndexedDB: every call of the store then rejects. */
const refused = vi.hoisted(() => ({ read: false, write: false }));
vi.mock("./store", () => ({
  get: async (name: string) => {
    if (refused.read) throw new Error("refused");
    return stored.get(name);
  },
  set: async (name: string, value: unknown) => {
    if (refused.write) throw new Error("refused");
    stored.set(name, value);
  },
  remove: async (name: string, only?: string) => {
    if (refused.write) throw new Error("refused");
    const value = stored.get(name) as { id?: string } | string | undefined;
    if (value === undefined || (only !== undefined && (typeof value === "string" ? value : value.id) !== only))
      return false;
    return stored.delete(name);
  },
}));

const ORIGIN = "https://shop.example";
const NOW = Date.UTC(2026, 11, 26, 12);
const v = vectors[0]!;

type Sent = { method: string; path: string; headers: Headers; body: string | undefined };
let sent: Sent[];
type Answer = { status?: number; body?: unknown; headers?: Record<string, string> } | Error | "never";
let answer: (request: Sent) => Answer;
/** How far the shop's clock is ahead of the browser's. */
let ahead: number;

const refusal = (status: number, code: string) => ({ status, body: { error: { code, message: code } } });

/** A shop that knows the one customer of the vector. */
function shop(request: Sent): Answer {
  if (request.path === "/api/v1/auth/srp/start") return { body: { login_id: "l", salt: v.salt, b: v.B } };
  if (request.path === "/api/v1/auth/srp/finish") {
    if (JSON.parse(request.body!).m1 !== v.M1) return refusal(401, "invalid_credentials");
    const expires_at = new Date(Date.now() + ahead + 1_800_000).toISOString();
    return { body: { m2: v.M2, session_id: "s1", expires_at } };
  }
  return { body: {} };
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"], now: NOW });
  stored.clear();
  refused.read = refused.write = false;
  sent = [];
  answer = shop;
  ahead = 0;
  vi.stubGlobal("fetch", async (url: URL, init: RequestInit) => {
    const request = {
      method: init.method!,
      path: url.pathname + url.search,
      headers: new Headers(init.headers),
      body: init.body as string | undefined,
    };
    sent.push(request);
    const reply = answer(request);
    if (reply === "never") return new Promise<Response>(() => {});
    if (reply instanceof Error) throw reply;
    const { status = 200, body, headers } = reply;
    const text = body === undefined ? null : typeof body === "string" ? body : JSON.stringify(body);
    return new Response(text, { status, headers: { date: new Date(Date.now() + ahead).toUTCString(), ...headers } });
  });
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

async function loggedIn(tab = createShop(ORIGIN)) {
  randomWill(v.a);
  expect(await tab.login(v.email, v.password)).toMatchObject({ ok: true });
  sent = [];
  return tab;
}

const session = () => stored.get("session") as { id: string; key: CryptoKey } | undefined;
const ts = (request: Sent) => Number(/ts="(\d+)"/.exec(request.headers.get("authorization")!)![1]);

test("registration sends a verifier and login a proof, neither the password", async () => {
  const tab = createShop(ORIGIN);
  randomWill(v.salt);
  await tab.register({ email: v.email, name: "Ada", phone: "+371 20000000", password: v.password });
  expect(JSON.parse(sent[0]!.body!)).toEqual({
    email: v.email,
    name: "Ada",
    phone: "+371 20000000",
    salt: v.salt,
    verifier: v.v,
  });
  const requests = [...sent];
  randomWill(v.a);
  await tab.login(v.email, v.password);
  requests.push(...sent.slice(1));
  expect(requests.slice(1).map((request) => JSON.parse(request.body!))).toEqual([
    { email: v.email },
    { login_id: "l", a: v.A, m1: v.M1 },
  ]);
  for (const request of requests) {
    const all = [request.path, request.body, ...request.headers.values()].join();
    for (const part of ["correct", "horse", "Ω"]) expect(all).not.toContain(part);
  }
});

test("login stores a key that signs and cannot be exported", async () => {
  const tab = await loggedIn();
  const { key } = session()!;
  expect(key.extractable).toBe(false);
  for (const format of ["raw", "jwk"] as const) await expect(crypto.subtle.exportKey(format, key)).rejects.toThrow();
  await tab.request("PUT", "cart/items/BK-035", { quantity: 2 });
  const [request] = sent;
  const header = request!.headers.get("authorization")!;
  const { createHash } = await import("node:crypto");
  const hash = createHash("sha256").update(`hawk.1.payload\napplication/json\n{"quantity":2}\n`).digest("base64");
  const nonce = /nonce="([\w-]+)"/.exec(header)![1];
  const signed = `hawk.1.header\n${NOW / 1000}\n${nonce}\nPUT\n/api/v1/cart/items/BK-035\nshop.example\n443\n${hash}\n\n`;
  expect(header).toContain(`hash="${hash}", mac="${await hmac(v.K, signed)}"`);
  expect(request!.headers.get("content-type")).toBe("application/json");
});

test("a wrong password is refused and stores nothing", async () => {
  randomWill(v.a);
  const result = await createShop(ORIGIN).login(v.email, "wrong");
  expect(result).toMatchObject({ ok: false, status: 401, code: "invalid_credentials" });
  expect(session()).toBeUndefined();
});

test.each([
  ["a wrong M2", { m2: "00".repeat(32) }],
  ["no M2", { m2: undefined }],
])("a shop with %s is not logged in to", async (_, wrong) => {
  answer = (request) => {
    const reply = shop(request) as { body: object };
    return request.path.endsWith("finish") ? { body: { ...reply.body, ...wrong } } : reply;
  };
  randomWill(v.a);
  expect(await createShop(ORIGIN).login(v.email, v.password)).toMatchObject({ ok: false, code: "wrong_proof" });
  expect(session()).toBeUndefined();
});

test("the signature takes its time from the shop's Date header", async () => {
  ahead = 600_000;
  const tab = await loggedIn();
  await tab.request("GET", "me");
  expect(ts(sent[0]!)).toBe((NOW + ahead) / 1000);
});

test("after a reload with a wrong clock the request is signed once more", async () => {
  await loggedIn();
  // A new tab has not heard from the shop, whose clock is 10 minutes ahead.
  ahead = 600_000;
  answer = (request) => (ts(request) === (NOW + ahead) / 1000 ? { body: { id: "c" } } : refusal(401, "unauthorized"));
  expect(await createShop(ORIGIN).request("GET", "me")).toMatchObject({ ok: true, data: { id: "c" } });
  expect(sent).toHaveLength(2);
  expect(sent[1]!.headers.get("authorization")).not.toBe(sent[0]!.headers.get("authorization"));
  expect(session()).toBeDefined();
});

test("unauthorized on a signed request ends the session", async () => {
  const tab = await loggedIn();
  answer = () => refusal(401, "unauthorized");
  expect(await tab.request("GET", "me")).toMatchObject({ ok: false, code: "unauthorized" });
  expect(sent).toHaveLength(1);
  expect(session()).toBeUndefined();
  expect(await tab.loggedIn()).toBe(false);
});

test("a late refusal of an old session keeps the new one", async () => {
  const tab = await loggedIn();
  answer = () => {
    stored.set("session", { ...session()!, id: "s2" });
    return refusal(401, "unauthorized");
  };
  await tab.request("GET", "me");
  expect(session()!.id).toBe("s2");
});

test.each([
  [401, "invalid_credentials"],
  [409, "cart_changed"],
  [503, "vault_unavailable"],
])("%i %s keeps the session", async (status, code) => {
  const tab = await loggedIn();
  answer = () => refusal(status, code);
  expect(await tab.request("GET", "me")).toMatchObject({ ok: false, status, code });
  expect(session()).toBeDefined();
});

test.each(["start", "finish"])("an empty answer to %s is not a login", async (step) => {
  answer = (request) => (request.path.endsWith(step) ? { status: 200 } : shop(request));
  randomWill(v.a);
  expect(await createShop(ORIGIN).login(v.email, v.password)).toMatchObject({ ok: false, code: "wrong_proof" });
  expect(session()).toBeUndefined();
});

test("a fragment is not signed, as it is not sent", async () => {
  const tab = await loggedIn();
  await tab.request("GET", "me#top");
  const plain = createShop(ORIGIN);
  await plain.request("GET", "me");
  const mac = (request: Sent) => /mac="([^"]+)"/.exec(request.headers.get("authorization")!)![1];
  const nonce = (request: Sent) => /nonce="([^"]+)"/.exec(request.headers.get("authorization")!)![1];
  const [first] = sent;
  const { createHash } = await import("node:crypto");
  const hash = createHash("sha256").update("hawk.1.payload\n\n\n").digest("base64");
  const text = `hawk.1.header\n${ts(first!)}\n${nonce(first!)}\nGET\n/api/v1/me\nshop.example\n443\n${hash}\n\n`;
  expect(mac(first!)).toBe(await hmac(v.K, text));
});

test("a late refusal of an old token keeps the new one", async () => {
  stored.set("guest", "old");
  answer = () => {
    stored.set("guest", "new");
    return refusal(404, "cart_not_found");
  };
  await createShop(ORIGIN).request("GET", "cart");
  expect(stored.get("guest")).toBe("new");
});

test("logging out forgets the session before the shop answers", async () => {
  const one = await loggedIn();
  const other = createShop(ORIGIN);
  const told = new Promise<void>((resolve) => other.onSessionChange(() => resolve()));
  answer = () => "never";
  void one.logout();
  await told;
  expect(session()).toBeUndefined();
  expect(await other.loggedIn()).toBe(false);
  await vi.waitFor(() => expect(sent[0]?.headers.has("authorization")).toBe(true));
});

test("answers that are no JSON of the shop, and none at all, are typed too", async () => {
  const tab = createShop(ORIGIN);
  answer = () => ({ status: 502, body: "<html>bad gateway</html>" });
  expect(await tab.request("GET", "categories")).toMatchObject({ ok: false, status: 502, code: "unavailable" });
  answer = () => ({ status: 500, body: "" });
  expect(await tab.request("GET", "categories")).toMatchObject({ ok: false, code: "internal" });
  answer = () => new TypeError("fetch failed");
  expect(await tab.request("GET", "categories")).toMatchObject({ ok: false, status: 0, code: "unreachable" });
  answer = () => ({ status: 204 });
  expect(await tab.request("POST", "customers/resend-code", {})).toEqual({ ok: true, status: 204, data: undefined });
  answer = () => ({ status: 409, body: { error: { code: "out_of_stock", message: "m", skus: ["BK-035"] } } });
  expect(await tab.request("POST", "orders", {})).toMatchObject({ code: "out_of_stock", skus: ["BK-035"] });
});

test("an expired session is dropped and not used", async () => {
  const tab = await loggedIn();
  vi.setSystemTime(NOW + 1_800_001);
  await tab.request("GET", "cart");
  expect(sent[0]!.headers.has("authorization")).toBe(false);
  expect(session()).toBeUndefined();
});

test("a guest sends the token of its cart, a customer does not", async () => {
  const tab = createShop(ORIGIN);
  answer = () => ({ body: {}, headers: { "x-cart-token": "t1" } });
  await tab.request("PUT", "cart/items/BK-035", { quantity: 1 });
  expect(sent[0]!.headers.has("x-cart-token")).toBe(false);
  answer = shop;
  await tab.request("GET", "cart");
  expect(sent[1]!.headers.get("x-cart-token")).toBe("t1");
  await loggedIn(tab);
  await tab.request("GET", "cart");
  expect(sent[0]!.headers.has("x-cart-token")).toBe(false);
  // Once merged, the guest's cart is gone.
  await tab.request("POST", "cart/merge", { token: "t1" });
  expect(stored.has("guest")).toBe(false);
});

test("a token of a cart that is gone is forgotten", async () => {
  stored.set("guest", "old");
  answer = () => refusal(404, "cart_not_found");
  await createShop(ORIGIN).request("GET", "cart");
  expect(stored.has("guest")).toBe(false);
});

test("logging out in one tab logs out the others", async () => {
  const one = await loggedIn();
  const other = createShop(ORIGIN);
  const told = new Promise<void>((resolve) => other.onSessionChange(() => resolve()));
  expect(await other.loggedIn()).toBe(true);
  await one.logout();
  expect(sent[0]).toMatchObject({ method: "DELETE", path: "/api/v1/sessions/current" });
  expect(sent[0]!.headers.has("authorization")).toBe(true);
  await told;
  expect(await other.loggedIn()).toBe(false);
  await other.request("GET", "cart");
  expect(sent[1]!.headers.has("authorization")).toBe(false);
});

test("logging out forgets the session even if the shop does not answer", async () => {
  const tab = await loggedIn();
  answer = () => new TypeError("fetch failed");
  expect(await tab.logout()).toMatchObject({ ok: false, code: "unreachable" });
  expect(session()).toBeUndefined();
});

test("a browser that keeps nothing still reads the shop, as a guest", async () => {
  refused.read = refused.write = true;
  const tab = createShop(ORIGIN);
  answer = () => ({ body: { items: [] }, headers: { "x-cart-token": "t" } });
  expect(await tab.request("GET", "products")).toMatchObject({ ok: true });
  expect(await tab.loggedIn()).toBe(false);
  expect(await tab.hasCart()).toBe(false);
  expect(await tab.logout()).toMatchObject({ ok: true });
});

test("a login that cannot be kept is not a login", async () => {
  refused.write = true;
  const tab = createShop(ORIGIN);
  const changes: string[] = [];
  tab.onSessionChange((change) => changes.push(change));
  randomWill(v.a);
  expect(await tab.login(v.email, v.password)).toMatchObject({ ok: false, code: "no_storage" });
  expect(changes).toEqual([]);
});

test("a listener hears whether the customer logged in, logged out or lost the session", async () => {
  const tab = createShop(ORIGIN);
  const changes: string[] = [];
  tab.onSessionChange((change) => changes.push(change));
  await loggedIn(tab);
  await tab.logout();
  await loggedIn(tab);
  answer = () => refusal(401, "unauthorized");
  await tab.request("GET", "me");
  await loggedIn((answer = shop, tab));
  vi.setSystemTime(NOW + 3_600_000);
  expect(await tab.loggedIn()).toBe(false);
  expect(changes).toEqual(["in", "out", "in", "ended", "in", "ended"]);
});

test("a logout is told also when nothing was stored", async () => {
  const tab = createShop(ORIGIN);
  const changes: string[] = [];
  tab.onSessionChange((change) => changes.push(change));
  expect(await tab.logout()).toMatchObject({ ok: true });
  expect(changes).toEqual(["out"]);
});

test("a login takes the guest's cart over before it is told", async () => {
  stored.set("guest", "t1");
  answer = (request) => (request.path === "/api/v1/cart/merge" ? { body: { items: [], dropped: [{ name: "Birch Projector" }] } } : shop(request));
  const tab = createShop(ORIGIN);
  const heard = vi.fn(() => sent.map((request) => request.path));
  tab.onSessionChange(heard);
  randomWill(v.a);
  expect(await tab.login(v.email, v.password)).toMatchObject({ ok: true, data: { dropped: [{ name: "Birch Projector" }] } });
  const merge = sent.at(-1)!;
  expect([merge.method, merge.path, merge.body]).toEqual(["POST", "/api/v1/cart/merge", '{"token":"t1"}']);
  expect(merge.headers.get("authorization")).toContain('id="s1"');
  expect(heard.mock.results[0]!.value).toContain("/api/v1/cart/merge");
  expect(stored.has("guest")).toBe(false);
});

test("a merge that fails keeps the guest's cart and does not fail the login", async () => {
  stored.set("guest", "t1");
  answer = (request) => (request.path === "/api/v1/cart/merge" ? refusal(503, "unavailable") : shop(request));
  randomWill(v.a);
  expect(await createShop(ORIGIN).login(v.email, v.password)).toMatchObject({ ok: true, data: { dropped: [] } });
  expect(stored.get("guest")).toBe("t1");
});
