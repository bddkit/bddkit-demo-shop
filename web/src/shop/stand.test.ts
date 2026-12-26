// @vitest-environment node
// 1,000 logins of the page's client against a running shop. Skipped without
// `SHOP_URL`; the confirmation codes are read from Mailpit.
import { expect, test, vi } from "vitest";
import { createShop } from "./client";

const stored = vi.hoisted(() => new Map<string, unknown>());
vi.mock("./store", () => ({
  get: async (name: string) => stored.get(name),
  set: async (name: string, value: unknown) => void stored.set(name, value),
  remove: async (name: string) => stored.delete(name),
}));

const SHOP = process.env.SHOP_URL;
const MAIL = process.env.MAILPIT_URL ?? "http://127.0.0.1:8025";
const LOGINS = 1000;
const ACCOUNTS = 20;

async function code(email: string): Promise<string> {
  const query = encodeURIComponent(`to:${email}`);
  return vi.waitFor(async () => {
    const found = await (await fetch(`${MAIL}/api/v1/search?query=${query}`)).json();
    const letter = await (await fetch(`${MAIL}/api/v1/message/${found.messages[0].ID}`)).json();
    return /code is (\d{6})/.exec(letter.Text)![1]!;
  }, 10_000);
}

test.skipIf(!SHOP)(`${LOGINS} logins succeed and a wrong password is always refused`, { timeout: 600_000 }, async () => {
  const shop = createShop(SHOP);
  const run = Date.now();
  const accounts = [];
  for (let i = 0; i < ACCOUNTS; i++) {
    const email = `Stand-${run}-${i}@Example.com`;
    const password = `correct horse ${i} Ω`;
    expect(await shop.register({ email, name: "Ada Lovelace", phone: "+371 20000000", password })).toMatchObject({
      ok: true,
    });
    const confirmation = { email, code: await code(email.toLowerCase()) };
    expect(await shop.request("POST", "customers/confirm", confirmation)).toMatchObject({ ok: true });
    accounts.push({ email, password });
  }
  let good = 0;
  let refused = 0;
  for (let i = 0; i < LOGINS; i++) {
    const { email, password } = accounts[i % ACCOUNTS]!;
    // As a visitor types it: with capitals or without.
    const typed = [email, email.toLowerCase(), email.toUpperCase()][i % 3]!;
    const wrong = await shop.login(typed, `${password} `);
    if (!wrong.ok && wrong.code === "invalid_credentials" && !stored.has("session")) refused++;
    expect(await shop.login(typed, password), `login ${i}`).toMatchObject({ ok: true });
    // A signed request shows that both sides have the same key.
    expect(await shop.request("GET", "me"), `login ${i}`).toMatchObject({ ok: true, data: { email } });
    good++;
    expect(await shop.logout()).toMatchObject({ ok: true });
  }
  console.log(`${good} logins succeeded, ${refused} wrong passwords refused`);
  expect({ good, refused }).toEqual({ good: LOGINS, refused: LOGINS });
});
