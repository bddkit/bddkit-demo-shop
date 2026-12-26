// The client half of SRP-6a: the 4096-bit group of RFC 5054, SHA-256. The
// password stays here. The server half is `src/login.rs`.
//
// ponytail: BigInt takes a time that depends on the numbers. It runs once per
// login on the visitor's own machine.

import { hmacKey } from "./hawk";

/** RFC 5054, appendix A. Its generator is 5. */
const N = BigInt(
  "0xFFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74020BBEA63B139B22514A08798E3404DD" +
    "EF9519B3CD3A431B302B0A6DF25F14374FE1356D6D51C245E485B576625E7EC6F44C42E9A637ED6B0BFF5CB6F406B7ED" +
    "EE386BFB5A899FA5AE9F24117C4B1FE649286651ECE45B3DC2007CB8A163BF0598DA48361C55D39A69163FA8FD24CF5F" +
    "83655D23DCA3AD961C62F356208552BB9ED529077096966D670C354E4ABC9804F1746C08CA18217C32905E462E36CE3B" +
    "E39E772C180E86039B2783A2EC07A28FB5C55DF06F4C52C9DE2BCBF6955817183995497CEA956AE515D2261898FA0510" +
    "15728E5A8AAAC42DAD33170D04507A33A85521ABDF1CBA64ECFB850458DBEF0A8AEA71575D060C7DB3970F85A6E1E4C7" +
    "ABF5AE8CDB0933D71E8C94E04A25619DCEE3D2261AD2EE6BF12FFA06D98A0864D87602733EC86A64521F2B18177B200C" +
    "BBE117577A615D6C770988C0BAD946E208E24FA074E5AB3143DB5BFCE0FD108E4B82D120A92108011A723C12A787E6D7" +
    "88719A10BDBA5B2699C327186AF4E23C1A946834B6150BDA2583E9CA2AD44CE8DBBBC2DB04DE8EF92E8EFC141FBECAA6" +
    "287C59474E6BC05D99B2964FA090C3A2233BA186515BE7ED1F612970CEE2D7AFB81BDD762170481CD0069127D5B05AA9" +
    "93B4EA988D8FDDC186FFB7DC90A6C08F4DF435C934063199FFFFFFFFFFFFFFFF",
);
const G = 5n;

const utf8 = new TextEncoder();
const hex = (bytes: Uint8Array) => Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
const bytes = (text: string) => {
  const even = text.length % 2 ? `0${text}` : text;
  return Uint8Array.from({ length: even.length / 2 }, (_, i) => parseInt(even.slice(2 * i, 2 * i + 2), 16));
};
const int = (from: Uint8Array) => BigInt(`0x${hex(from) || "0"}`);
/** A number without leading zeros. */
const short = (n: bigint) => bytes(n.toString(16));
/** A number at the length of `N`. */
const pad = (n: bigint) => bytes(n.toString(16).padStart(1024, "0"));
const random = () => crypto.getRandomValues(new Uint8Array(32));

async function H(...parts: Uint8Array[]): Promise<Uint8Array<ArrayBuffer>> {
  const all = new Uint8Array(parts.reduce((length, part) => length + part.length, 0));
  let at = 0;
  for (const part of parts) {
    all.set(part, at);
    at += part.length;
  }
  return new Uint8Array(await crypto.subtle.digest("SHA-256", all));
}

function pow(base: bigint, exponent: bigint): bigint {
  let result = 1n;
  for (base %= N; exponent; exponent >>= 1n) {
    if (exponent & 1n) result = (result * base) % N;
    base = (base * base) % N;
  }
  return result;
}

/** `x` of an identity, which the shop takes to be the lowered address. */
async function secret(identity: string, password: string, salt: Uint8Array): Promise<bigint> {
  return int(await H(salt, await H(utf8.encode(`${identity}:${password}`))));
}

/** The salt and verifier of a new password. */
export async function register(email: string, password: string) {
  const salt = random();
  const x = await secret(email.toLowerCase(), password, salt);
  return { salt: hex(salt), verifier: pow(G, x).toString(16) };
}

/**
 * The proof of a login against the shop's `salt` and `B`. `confirm` takes the
 * shop's proof `M2` and gives the session key only if it is right.
 */
export async function prove(email: string, password: string, saltHex: string, bHex: string) {
  const identity = email.toLowerCase();
  const salt = bytes(saltHex);
  const B = BigInt(`0x${bHex}`);
  if (B % N === 0n) throw new Error("invalid B");
  const a = int(random());
  const A = pow(G, a);
  const u = int(await H(pad(A), pad(B)));
  if (u === 0n) throw new Error("invalid B");
  const k = int(await H(pad(N), pad(G)));
  const x = await secret(identity, password, salt);
  const S = pow((((B - k * pow(G, x)) % N) + N) % N, a + u * x);
  const K = await H(short(S));
  const hg = await H(pad(G));
  const group = (await H(pad(N))).map((byte, i) => byte ^ hg[i]!);
  const m1 = await H(group, await H(utf8.encode(identity)), salt, short(A), short(B), K);
  const m2 = hex(await H(short(A), m1, K));
  return {
    a: A.toString(16),
    m1: hex(m1),
    confirm: async (proof: string) => (proof === m2 ? hmacKey(hex(K)) : undefined),
  };
}
