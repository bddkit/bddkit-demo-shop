// What the tests of this folder share.
import { vi } from "vitest";

export const bytes = (hex: string) => new Uint8Array(Buffer.from(hex, "hex"));

/** The next calls of `crypto.getRandomValues` hand out these values. */
export function randomWill(...values: string[]) {
  const spy = vi.spyOn(crypto, "getRandomValues");
  for (const value of values)
    spy.mockImplementationOnce((array) => {
      new Uint8Array(array!.buffer).set(bytes(value));
      return array;
    });
}

export async function hmac(key: string, text: string): Promise<string> {
  const { createHmac } = await import("node:crypto");
  return createHmac("sha256", key).update(text).digest("base64");
}
