// @vitest-environment node
import { afterEach, expect, test, vi } from "vitest";
import { sign } from "./hawk";
import { prove, register } from "./srp";
import vectors from "./srp-vectors.json";
import { randomWill } from "./testing";

afterEach(() => void vi.restoreAllMocks());

// The vectors are held to the shop by a test in `src/login.rs`.
test.each(vectors)("the salt and verifier of registration: $email", async (v) => {
  randomWill(v.salt);
  expect(await register(v.email, v.password)).toEqual({ salt: v.salt, verifier: v.v });
});

test.each(vectors)("the proof of a login, leading zeros in [$leadingZero]: $email", async (v) => {
  randomWill(v.a);
  const proof = await prove(v.email, v.password, v.salt, v.B);
  expect({ a: proof.a, m1: proof.m1 }).toEqual({ a: v.A, m1: v.M1 });
  const key = await proof.confirm(v.M2);
  // The key is the one the shop has: it signs as the shop's key does.
  const request = { method: "GET", url: new URL("http://shop/api/v1/me"), ts: 1, nonce: "n" };
  const { createHmac, createHash } = await import("node:crypto");
  const hash = createHash("sha256").update("hawk.1.payload\n\n\n").digest("base64");
  const mac = createHmac("sha256", v.K)
    .update(`hawk.1.header\n1\nn\nGET\n/api/v1/me\nshop\n80\n${hash}\n\n`)
    .digest("base64");
  expect(await sign(key!, "id", request)).toContain(`mac="${mac}"`);
});

test("a proof of the shop that is wrong is refused", async () => {
  const v = vectors[0]!;
  randomWill(v.a);
  const proof = await prove(v.email, v.password, v.salt, v.B);
  const wrong = v.M2.slice(0, -1) + (v.M2.endsWith("0") ? "1" : "0");
  expect(await proof.confirm(wrong)).toBeUndefined();
  expect(await proof.confirm("")).toBeUndefined();
});

test("a B that is 0 modulo N is refused", async () => {
  await expect(prove("ada@example.com", "secret", "00", "0")).rejects.toThrow("B");
});
