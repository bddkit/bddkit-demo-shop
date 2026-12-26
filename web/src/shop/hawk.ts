// Hawk as the shop verifies it: SHA-256, the payload hash always sent, no
// `ext`. The key is the SRP session key as its 64 hex characters, held by
// WebCrypto so that no script can read it.

export type Signed = { method: string; url: URL; body?: string; ts: number; nonce: string };

const utf8 = new TextEncoder();
const base64 = (bytes: ArrayBuffer) => btoa(String.fromCharCode(...new Uint8Array(bytes)));

export function hmacKey(hex: string): Promise<CryptoKey> {
  return crypto.subtle.importKey("raw", utf8.encode(hex), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
}

/** The `Authorization` value of a request. A body is JSON. */
export async function sign(key: CryptoKey, id: string, { method, url, body, ts, nonce }: Signed): Promise<string> {
  const type = body === undefined ? "" : "application/json";
  const payload = utf8.encode(`hawk.1.payload\n${type}\n${body ?? ""}\n`);
  const hash = base64(await crypto.subtle.digest("SHA-256", payload));
  const port = url.port || (url.protocol === "https:" ? "443" : "80");
  // What goes on the request line, a lone `?` included.
  const resource = url.href.slice(url.origin.length);
  const text = `hawk.1.header\n${ts}\n${nonce}\n${method}\n${resource}\n${url.hostname}\n${port}\n${hash}\n\n`;
  const mac = base64(await crypto.subtle.sign("HMAC", key, utf8.encode(text)));
  return `Hawk id="${id}", ts="${ts}", nonce="${nonce}", hash="${hash}", mac="${mac}"`;
}
