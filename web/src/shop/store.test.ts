// @vitest-environment node
import { forceCloseDatabase, IDBFactory } from "fake-indexeddb";
import { beforeEach, expect, test, vi } from "vitest";

/** `./store` as a newly opened tab loads it: its own connection, the same database. */
function tab() {
  vi.resetModules();
  return import("./store");
}

beforeEach(() => {
  vi.restoreAllMocks();
  vi.stubGlobal("indexedDB", new IDBFactory());
});

test("another tab reads what one tab stored, the latest value of a name", async () => {
  const first = await tab();
  expect(await first.get("guest")).toBeUndefined();
  await first.set("guest", "a");
  await first.set("guest", "b");
  await first.set("session", { id: "s1" });

  const second = await tab();
  expect(await second.get("guest")).toBe("b");
  expect(await second.get("session")).toEqual({ id: "s1" });
});

test("a stored key still signs and still cannot be exported", async () => {
  const key = await crypto.subtle.generateKey({ name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const sign = async (with_: CryptoKey) =>
    new Uint8Array(await crypto.subtle.sign("HMAC", with_, new Uint8Array([1, 2, 3])));
  await (await tab()).set("session", { id: "s1", key, expiresAt: 5 });

  const read = await (await tab()).get<{ key: CryptoKey }>("session");

  expect(read).toMatchObject({ id: "s1", expiresAt: 5 });
  expect(read!.key.extractable).toBe(false);
  await expect(crypto.subtle.exportKey("raw", read!.key)).rejects.toThrow();
  expect(await sign(read!.key)).toEqual(await sign(key));
});

test("remove takes the value out and says whether there was one", async () => {
  const store = await tab();
  expect(await store.remove("guest")).toBe(false);
  await store.set("guest", "a");

  expect(await store.remove("guest")).toBe(true);
  expect(await (await tab()).get("guest")).toBeUndefined();
});

test.each([
  ["a session by its id", "session", { id: "s1" }, "s1"],
  ["a guest token by itself", "guest", "token", "token"],
])("remove with `only` removes %s and leaves another one", async (_, name, value, only) => {
  const store = await tab();
  await store.set(name, value);

  expect(await store.remove(name, "other")).toBe(false);
  expect(await store.get(name)).toEqual(value);
  expect(await store.remove(name, only)).toBe(true);
  expect(await store.get(name)).toBeUndefined();
});

test("of two removals at once, one removes", async () => {
  const [first, second] = [await tab(), await tab()];
  await first.set("session", { id: "s1" });

  const removed = await Promise.all([first.remove("session", "s1"), second.remove("session", "s1")]);

  expect(removed.sort()).toEqual([false, true]);
});

test("a connection the browser closed is opened again", async () => {
  const open = vi.spyOn(indexedDB, "open");
  const store = await tab();
  await store.set("guest", "a");
  const connection = open.mock.results[0]!.value.result;
  const closed = new Promise((resolve) => connection.addEventListener("close", resolve));

  forceCloseDatabase(connection);
  await closed;

  expect(await store.get("guest")).toBe("a");
  expect(open).toHaveBeenCalledTimes(2);
});

test("after a failed open the next call tries again", async () => {
  // A database of a later version than the store asks for: its open fails.
  await new Promise<void>((resolve) => {
    const request = indexedDB.open("shop", 2);
    request.onsuccess = () => {
      request.result.close();
      resolve();
    };
  });
  const store = await tab();
  await expect(store.get("guest")).rejects.toMatchObject({ name: "VersionError" });

  vi.stubGlobal("indexedDB", new IDBFactory());

  expect(await store.get("guest")).toBeUndefined();
});
