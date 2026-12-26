// @vitest-environment node
import { expect, test } from "vitest";
import { hmacKey, sign } from "./hawk";
import vectors from "./hawk-vectors.json";

// The vectors are held to the shop by a test in `src/sessions.rs`.
test.each(vectors)("the header of $method $url", async (v) => {
  const request = { method: v.method, url: new URL(v.url), body: v.body ?? undefined, ts: v.ts, nonce: v.nonce };
  expect(await sign(await hmacKey(v.key), v.id, request)).toBe(v.header);
});

test("the key cannot be exported", async () => {
  const key = await hmacKey("ab".repeat(32));
  expect(key.extractable).toBe(false);
  expect(key.usages).toEqual(["sign"]);
  for (const format of ["raw", "jwk"] as const) await expect(crypto.subtle.exportKey(format, key)).rejects.toThrow();
});
