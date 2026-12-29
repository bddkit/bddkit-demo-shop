// Registration, the code from the letter, login and the profile. The password
// stays in its input and in the call that proves it: no form is sent by the
// browser itself, and the field has no name.

import type { ComponentChildren, InputHTMLAttributes } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";
import { email, ended, loggedIn, logins, note, refused, returnPath, type Field as Name } from "../account";
import { dropped } from "../cart";
import { shop, useLoad } from "../catalog";
import { navigate, path, search, useSettled } from "../router";
import type { ErrorCode, Result } from "../shop/client";
import { Loading, Message, title } from "./parts";

export const DEMO = "A demo shop: nothing is shipped and no money moves.";

export function Heading({ children }: { children: string }) {
  title(children);
  useSettled(true);
  // A form or a profile that takes the place of another keeps the reader.
  useLayoutEffect(() => {
    const heading = document.querySelector<HTMLElement>("main h1");
    if (document.activeElement !== document.body || !heading) return;
    heading.tabIndex = -1;
    heading.focus({ preventScroll: true });
  }, []);
  return <h1>{children}</h1>;
}

export function Field({ id, label, hint, error, ...input }: { id: string; label: string; hint?: string; error?: ComponentChildren } & InputHTMLAttributes<HTMLInputElement>) {
  const about = [hint && `${id}-hint`, error && `${id}-error`].filter(Boolean).join(" ");
  return (
    <div>
      <label for={id}>{label}</label>
      <input id={id} required aria-invalid={error ? true : undefined} aria-describedby={about || undefined} {...input} />
      {hint && (
        <p id={`${id}-hint`} class="line">
          {hint}
        </p>
      )}
      {error && (
        <p id={`${id}-error`} class="error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

export const input = (form: HTMLFormElement, id: string) => form.elements.namedItem(id) as HTMLInputElement;

/** One request at a time from a form, and what came of the last one. */
function useRequest() {
  const [busy, setBusy] = useState<string>();
  const [code, setCode] = useState<ErrorCode>();
  // A disabled button loses the focus of a keyboard; it gets it back once enabled.
  const [back, setBack] = useState<HTMLElement>();
  useLayoutEffect(() => back?.focus(), [back]);
  const sending = useRef(false);
  const refusal = code && refused(code);
  /** With `stays`, the form stays after a success too. */
  const run = async (what: string, form: HTMLFormElement, call: () => Promise<Result>, stays = false) => {
    if (sending.current) return false;
    sending.current = true;
    const pressed = document.activeElement as HTMLElement;
    setBack(undefined);
    setBusy(what);
    setCode(undefined);
    // A call that throws is a shop that cannot be used, and the form goes on.
    const result = await call().catch(() => ({ ok: false as const, code: "internal" as const }));
    sending.current = false;
    setBusy(undefined);
    const field = result.ok ? undefined : refused(result.code).field;
    if (!result.ok) setCode(result.code);
    if (field) input(form, field).focus();
    else if (stays || !result.ok) setBack(pressed);
    return result.ok;
  };
  /** The words under a field, or above the button for those of no field. */
  const under = (field: Name | undefined, more?: ComponentChildren) =>
    refusal && refusal.field === field ? (
      <>
        {refusal.text} {more}
      </>
    ) : undefined;
  return { busy, code, under, run };
}

/** A submit that the browser does not send. */
export const stay = (send: (form: HTMLFormElement) => unknown) => (event: Event) => {
  event.preventDefault();
  void send(event.currentTarget as HTMLFormElement);
};

function Above({ children }: { children: ComponentChildren }) {
  return (
    children && (
      <p class="error" role="alert">
        {children}
      </p>
    )
  );
}

export function Register({ query }: { query: string }) {
  const { busy, under, run } = useRequest();
  const send = async (form: HTMLFormElement) => {
    const value = (id: string) => input(form, id).value;
    email.value = value("email");
    const done = await run("Creating…", form, () => shop.register({ email: value("email"), name: value("name"), phone: value("phone"), password: value("password") }));
    if (done) navigate(`/confirm${query}`);
  };
  return (
    <div class="account">
      <Heading>Create an account</Heading>
      <form method="post" onSubmit={stay(send)}>
        <Field id="email" label="Email" type="email" autocomplete="username" maxLength={254} defaultValue={email.value} error={under("email", <a href={`/login${query}`}>Log in instead</a>)} />
        <Field id="name" label="Name" autocomplete="name" maxLength={200} />
        <Field id="phone" label="Phone" type="tel" autocomplete="tel" maxLength={32} />
        {/* The shop never gets the password, so only the page can ask for a length. */}
        <Field id="password" label="Password" type="password" autocomplete="new-password" minLength={8} hint="At least 8 characters." />
        <Above>{under(undefined)}</Above>
        <p class="line">{DEMO}</p>
        <button disabled={Boolean(busy)}>{busy ?? "Create account"}</button>
      </form>
      <p>
        Have an account? <a href={`/login${query}`}>Log in</a>
      </p>
    </div>
  );
}

export function Confirm({ query }: { query: string }) {
  const { busy, code, under, run } = useRequest();
  const [resent, setResent] = useState(false);
  const send = async (form: HTMLFormElement) => {
    setResent(false);
    email.value = input(form, "email").value;
    const body = { email: email.value, code: input(form, "code").value.trim() };
    if (!(await run("Checking…", form, () => shop.request("POST", "customers/confirm", body)))) return;
    note.value = "confirmed";
    navigate(`/login${query}`);
  };
  const resend = async (form: HTMLFormElement) => {
    if (!input(form, "email").reportValidity()) return;
    setResent(false);
    email.value = input(form, "email").value;
    setResent(await run("Sending…", form, () => shop.request("POST", "customers/resend-code", { email: email.value }), true));
  };
  return (
    <div class="account">
      <Heading>Check your letters</Heading>
      <p>Type the six-digit code from the letter we sent you.</p>
      <form method="post" onSubmit={stay(send)}>
        <Field id="email" label="Email" type="email" autocomplete="username" maxLength={254} defaultValue={email.value} />
        {/* A confirmed address has no code either, and the shop cannot tell which it is. */}
        <Field id="code" label="Code from the letter" inputMode="numeric" autocomplete="one-time-code" error={under("code", code === "code_invalid" && <a href={`/login${query}`}>Confirmed already? Log in</a>)} />
        <Above>{under(undefined)}</Above>
        <button disabled={Boolean(busy)}>{busy === "Checking…" ? busy : "Confirm address"}</button>
        <button type="button" class="secondary" disabled={Boolean(busy)} onClick={(event) => void resend(event.currentTarget.form!)}>
          {busy === "Sending…" ? busy : "Send a new code"}
        </button>
        <p role="status" class="note">
          {resent && "If this address is waiting for a code, a new one is on its way. Only the newest code works."}
        </p>
      </form>
    </div>
  );
}

/** What happened to the session, above the page it concerns. Always there, so that a screen reader hears it. */
export function SessionNote() {
  const here = path.value + search.value;
  const form = path.value === "/login" || path.value === "/account" || ((path.value === "/checkout" || path.value === "/orders" || path.value.startsWith("/orders/")) && loggedIn.value === false);
  const lost = ended.value;
  const at = path.value === "/login" ? returnPath(search.value) : here;
  return (
    <div role="status" class="session-note">
      {lost && lost.at === at ? (
        <div class="message">
          <p>
            Your session has ended. {form ? "Log in again" : <a href={`/login?next=${encodeURIComponent(lost.at)}`}>Log in again</a>} to return to {lost.name}.
          </p>
        </div>
      ) : (
        form &&
        !loggedIn.value &&
        note.value && (
          <div class="message">
            <p>{note.value === "confirmed" ? "Your address is confirmed. Log in to go on." : "You are logged out."}</p>
          </div>
        )
      )}
    </div>
  );
}

export function Login({ query, next = returnPath(query) }: { query: string; next?: string }) {
  const { busy, code, under, run } = useRequest();
  // A login, made here or in another tab, leaves the form. On the profile's own
  // address the profile takes its place.
  useEffect(() => {
    if (loggedIn.value && next !== location.pathname + location.search) navigate(next, true);
  }, [loggedIn.value]);
  const send = (form: HTMLFormElement) => {
    email.value = input(form, "email").value;
    return run("Logging in…", form, async () => {
      const result = await shop.login(email.value, input(form, "password").value);
      if (result.ok) dropped.value = result.data.dropped.map((item) => item.name);
      return result;
    });
  };
  return (
    <div class="account">
      <Heading>Log in</Heading>
      {/* An ended session has its own message above the form. */}
      {next === "/checkout" && ended.value?.at !== next && <p>Log in to check out. Your cart is kept.</p>}
      <form method="post" onSubmit={stay(send)}>
        <Field id="email" label="Email" type="email" autocomplete="username" maxLength={254} defaultValue={email.value} />
        <Field id="password" label="Password" type="password" autocomplete="current-password" error={under("password")} />
        <Above>{under(undefined, code === "email_not_confirmed" && <a href={`/confirm${query}`}>Enter the code from the letter</a>)}</Above>
        <button disabled={Boolean(busy)}>{busy ?? "Log in"}</button>
      </form>
      <p>
        New here? <a href={`/register${query}`}>Create an account</a>
      </p>
    </div>
  );
}

type Me = { id: string; email: string; name: string; phone: string };

function Profile() {
  const { data, error, retry } = useLoad<Me>("me");
  const [busy, setBusy] = useState(false);
  // The browser may have lost the session without a word, as when its data is cleared.
  useEffect(() => {
    if (error?.code === "unauthorized") loggedIn.value = false;
  }, [error]);
  const logout = async () => {
    setBusy(true);
    // The session is gone here before the shop answers, and the form is shown.
    await shop.logout();
  };
  return (
    <div class="account">
      <Heading>Your account</Heading>
      {data ? (
        <>
          <table>
            <tbody>
              {[
                ["Customer number", data.id],
                ["Name", data.name],
                ["Email", data.email],
                ["Phone", data.phone],
              ].map(([name, value]) => (
                <tr key={name}>
                  <th scope="row">{name}</th>
                  <td>{value}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p>
            <a href="/orders">Your orders</a>
          </p>
        </>
      ) : error ? (
        <Message heading="We could not read your account" level="h2" bad>
          <p>{error.code === "vault_unavailable" ? "We could not reach our vault. Try again in a minute." : "Try again in a minute."}</p>
          <button type="button" class="secondary" onClick={retry}>
            Try again
          </button>
        </Message>
      ) : (
        <Loading plates={1} />
      )}
      {/* Once the profile is read or has failed: logging out does not need it. */}
      {(data || error) && (
        <button type="button" class="secondary" disabled={busy} onClick={logout}>
          {busy ? "Logging out…" : "Log out"}
        </button>
      )}
    </div>
  );
}

/** The profile, or the login form in its place, at the same address. */
export function Account() {
  if (loggedIn.value) return <Profile key={logins.value} />;
  if (loggedIn.value === false) return <Login query="?next=%2Faccount" next="/account" />;
  title("Your account");
  return <Loading plates={1} />;
}
