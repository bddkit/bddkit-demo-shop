# bddkit demo shop

A small shop that shows what one [bddkit](https://github.com/bddkit/bddkit) scenario can cover: an HTTP API, the letter it sends, and, in separate files, its database and Vault. The shop is an ordinary Rust service (axum, SeaORM, Postgres, Vault transit) with no hooks for tests. The shop has a read-only product catalog, a cart for guests and customers, registration with email confirmation, SRP-6a login and Hawk-signed sessions. A customer orders the cart, and the shop creates a payment at a payment provider of its own, which takes test cards. Its [storefront](#storefront) in Preact covers the way from the catalog to the paid order, and the same scenario file runs [through the API and by clicks](#the-same-scenario-in-two-ways).

## Watch the purchase

A bddkit scenario buys a book by clicks: a guest's cart, registration with the code from the letter, login, checkout, the card at the payment provider and the paid order. Notes on the page say what happens out of sight. [Record the video](#record-the-video) makes it on your own stand.

![The purchase by clicks, with notes on the page](docs/purchase.gif)

## Storefront

The pages are in [`web/`](web/): Preact and TypeScript, built with Vite, with a router of its own. The image builds them and the shop serves them from the folder in `SHOP_WEB_DIR`. A path outside `/api`, `/webhooks` and `/healthz` returns the page with 200, so a deep link survives a reload; an unknown address shows a page that says so. Without the setting the shop has no pages. The page runs its own scripts and styles only (`Content-Security-Policy`).

A guest browses with them: the home page, a page for each department, search by name or SKU, and a page for each product. The filters, the sorting and the page of a list are in its address. Product pictures are the shop's own line drawings, and the two fonts are served from [`web/src/fonts/`](web/src/fonts/); their licences are in [`web/public/`](web/public/) and ship with the pages. A visitor registers, types the code from the letter, logs in, sees the profile with the customer number and logs out; all tabs follow. A visitor fills a cart, checks out, pays at the provider and follows the order, which changes on the page by itself; an order that is not paid yet can be cancelled.

[`web/src/shop/`](web/src/shop/) is how the pages talk to the shop. The SRP client keeps the password in the page, refuses a shop that does not prove it knows the key, and stores the session key in IndexedDB as a `CryptoKey` that cannot be exported. A session is shared by all tabs. Requests are signed with Hawk, their time taken from the `Date` header of the shop's answers. The vectors of its tests are held to the shop's own code by tests in [`src/login.rs`](src/login.rs) and [`src/sessions.rs`](src/sessions.rs).

## Run it

You need:

- git, curl and Docker with Compose v2;
- Linux or macOS on x86_64 or arm64 (the commands do not work on native Windows);
- the ports 8080, 8081, 8025, 8200 and 5432 free on 127.0.0.1, 443 for [HTTPS](#https-on-local-names) and 4444 for the [browser](#browser-suite).

Rust is not needed for this part: the shop is compiled inside Docker, so the first start takes several minutes.

```sh
git clone https://github.com/bddkit/bddkit-demo-shop
cd bddkit-demo-shop
docker compose up --wait
acceptance/install-bddkit.sh
export PATH="$HOME/.local/bin:$PATH"
bddkit run --config acceptance/bddkit.yaml
```

A green run ends with `failed: 0` and exit code 0.

[`acceptance/install-bddkit.sh`](acceptance/install-bddkit.sh) installs bddkit 0.8.2 into `~/.local/bin`, replacing a `bddkit` that is already there, and the plugins `api` 0.3.0, `db` 0.1.1, `vault` 0.2.1, `exec` 0.5.0, `script` 0.2.1 and `browser` 0.4.5 for your user. It also downloads [axe-core](https://github.com/dequelabs/axe-core) 4.14.1 to `acceptance/axe.min.js`, for the storefront suite, and checks its checksum. In a terminal, bddkit may ask once after a run whether to send anonymous usage counts. Either answer works.

To check the configuration and probe the stand without running the scenarios:

```sh
bddkit doctor --config acceptance/bddkit.yaml --live
```

## Record the video

With the stand's [requirements, clone and install](#run-it) in place, this writes `acceptance/video/purchase.mp4`:

```sh
acceptance/video/record.sh
```

The first run downloads the browser and recorder images. The steps and notes are in [`acceptance/video/purchase.feature`](acceptance/video/purchase.feature). The recording leaves the browser with one session: run `docker compose --profile browser up --wait` before the storefront suite.

## The same scenario in two ways

The purchase, from [`acceptance/shop/purchase.feature`](acceptance/shop/purchase.feature):

```gherkin
  Scenario: From a guest's cart to a paid order with its letter
    The provider tells the shop about the payment a moment after the card is taken.

    When a guest puts 1 of "BK-035" into a new cart
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer takes over the guest's cart
    Then the cart takes over the items
    When the customer orders the cart
    Then the order is placed
    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And the order becomes "paid"
    And the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all
```

The steps are Gherkin step templates from [`acceptance/steps/`](acceptance/steps/). Behind them a guest puts a book into a cart, which a token names. The customer registers with an SRP verifier, reads the confirmation code from the letter, logs in without sending the password and takes over the guest's cart with a request signed with the key that the login agreed on. The order creates a payment at the provider, the card goes to the provider, and the provider tells the shop the result in a signed webhook. The last step reads the letter of the paid order. The book costs 50.00 EUR and delivery 4.90 EUR, which is free from 100.00 EUR; prices include 21% VAT.

The other scenarios in [`acceptance/shop/`](acceptance/shop/) cover the catalog, the cart, accounts, sessions, orders and cancelling, for example [onboarding](acceptance/shop/onboarding.feature). The browser suite runs onboarding and the purchase as well, from the same files, by clicks. The files in [`acceptance/internals/`](acceptance/internals/) check what the database holds, that personal data is stored as Vault ciphertexts, how the payment provider and the webhook behave, and what the Vault policies allow and deny.

Each suite has its own template for a step such as `the customer logs in`. Through the API, [`acceptance/steps/api/login.feature`](acceptance/steps/api/login.feature) logs in by SRP and keeps the Hawk key. In the browser, [`acceptance/steps/browser/account.feature`](acceptance/steps/browser/account.feature) types the password and presses the button:

```gherkin
  @imports(customer_email,customer_password)
  Scenario: the customer logs in
    The address is already in the form that follows the confirmation.

    Then the "Email" field should contain "<<customer_email>>"
    When I fill in "Password" with "<<customer_password>>"
    And I press "Log in"
    Then the page says "Customer number"
```

`bddkit run --config acceptance/bddkit.yaml` loads the templates in `api/` and `bddkit run --config acceptance/storefront/bddkit.yaml` those in `browser/`, for the same scenario file.

## Browser suite

[`acceptance/storefront/`](acceptance/storefront/) opens the pages in a real browser at desktop and phone width, in the light and the dark theme, and checks each with [axe-core](https://github.com/dequelabs/axe-core) for WCAG 2 A and AA. The test puts axe-core into the page; the shop never ships it. [`contrast.feature`](acceptance/storefront/contrast.feature) looks at what axe-core does not: a browser with forced colours, as a contrast theme gives them. The browser runs in the stand and reaches the shop over HTTPS through the proxy:

```sh
docker compose --profile browser up --wait
bddkit run --config acceptance/storefront/bddkit.yaml
```

The first start downloads the browser image.

## HTTPS on local names

A browser needs a secure address: `.dev` is HTTPS only, and so is WebCrypto. The `https` profile adds a proxy (Caddy) on 127.0.0.1:443:

```sh
docker compose --profile https up --wait
docker compose --profile https cp proxy:/ca/ca.crt ca.crt
curl --cacert ca.crt https://local-demo-shop.bddkit.dev/healthz
```

The shop is at `https://local-demo-shop.bddkit.dev` and the payment provider at `https://local-demo-pay.bddkit.dev`. Both names resolve to 127.0.0.1 in public DNS, and inside the compose network they lead to the proxy. Some routers and resolvers refuse a public name that points to 127.0.0.1; add this line to `/etc/hosts` then:

```
127.0.0.1 local-demo-shop.bddkit.dev local-demo-pay.bddkit.dev
```

Under rootless Docker a user cannot publish port 443 by default. `sudo sysctl net.ipv4.ip_unprivileged_port_start=443` allows it until the next boot.

### Trust the CA

The proxy makes its own certificate authority on the first start and keeps it in the volume `proxy-ca`, so it is trusted once. Name constraints limit it to the two names: its key cannot sign for any other site. `docker compose --profile https down -v` deletes the volume, and the next start makes a new CA that has to be trusted again.

Linux (Debian and Ubuntu), for `curl` and other programs that use the system's list:

```bash
sudo cp ca.crt /usr/local/share/ca-certificates/bddkit-demo-shop.crt
sudo update-ca-certificates
```

On Fedora, copy it to `/etc/pki/ca-trust/source/anchors/` and run `sudo update-ca-trust`.

macOS (Safari and Chrome):

```bash
security add-trusted-cert -r trustRoot -k ~/Library/Keychains/login.keychain-db ca.crt
```

Chrome on Linux keeps its own list. `certutil` is in the package `libnss3-tools` (Fedora: `nss-tools`):

```bash
mkdir -p ~/.pki/nssdb
certutil -d sql:$HOME/.pki/nssdb -A -t C,, -n bddkit-demo-shop -i ca.crt
```

Firefox keeps its own list too: Settings, Privacy & Security, Certificates, View Certificates, Authorities, Import, then trust it to identify websites.

The API suites do not use the proxy: they stay on plain HTTP.

## The stand

[`compose.yaml`](compose.yaml) starts these services. The ports are on 127.0.0.1.

| Service | Port | What it is |
| --- | --- | --- |
| `shop` | 8080 | the shop's pages and API, and the payment webhook |
| `payment-provider` | 8081 | the payment provider of the stand, with test cards |
| `postgres` | 5432 | the database, on tmpfs |
| `vault` | 8200 | Vault in dev mode: the keys of personal data and the payment secrets |
| `mailpit` | 8025 | takes the shop's letters and shows them |
| `proxy` | 443 | HTTPS in front of the shop and the provider, only with the `https` or `browser` profile |
| `browser` | 4444 | Selenium with Chromium, only with the `browser` profile |
| `video` | | films the browser, only with the `video` profile, for the [video](#record-the-video) |
| `migrate` | | runs once: migrations and the seed |
| `vault-init` | | runs once: keys, secrets, policies and AppRoles |

## Maintenance suite

[`acceptance/maintenance/`](acceptance/maintenance/) shows the shop through a rotation of its encryption key, a change of the webhook key, a second load of the seed, a Vault that does not answer, a payment provider that does not and a payment webhook that is lost. Run it after the main suite, from the same shell:

```sh
bddkit run --config acceptance/maintenance/bddkit.maintenance.yaml
```

It changes the whole stand, so nothing else should use the stand meanwhile. It rotates the key `shop-pii`, moves the stored ciphertexts, the delivery addresses of orders among them, to the new version with `shop pii rewrap`, forbids decryption with older versions, changes `webhook_secret` in Vault for good, loads the seed again over a changed stock, pauses the Vault container four times and the payment provider once. One of the pauses is made by a second `bddkit run`, on [`acceptance/killed-run/`](acceptance/killed-run/), which is then killed with SIGKILL. It uses the `exec` plugin to call `docker compose`, and `bddkit` on the `PATH` for the second run. It can be run again on the same stand.

A guard process, [`acceptance/maintenance/guard.sh`](acceptance/maintenance/guard.sh), unpauses Vault or the payment provider when the scenario ends, passed or failed, or when `bddkit` is killed. If the guard was killed too and a container stayed paused (registration answers 503 `vault_unavailable`, or checkout 503 `payment_unavailable`), unpause that one:

```sh
docker compose unpause vault
docker compose unpause payment-provider
```

## Storefront maintenance suite

[`acceptance/storefront-maintenance/`](acceptance/storefront-maintenance/) shows what a customer sees in the browser while something behind the shop is down: the account pages and a payment that arrives while Vault does not answer, a checkout and the provider's page while the provider does not, and the checkout after a restart of the shop. It needs the browser of the [browser suite](#browser-suite):

```sh
docker compose --profile browser up --wait
bddkit run --config acceptance/storefront-maintenance/bddkit.yaml
```

It pauses the Vault container and the payment provider and restarts the shop, which logs everyone out, so nothing else should use the stand meanwhile. It uses the same [guard](#maintenance-suite) as the maintenance suite and `curl` to wait for the restarted shop. It can be run again on the same stand.

## Reset the stand

```sh
docker compose --profile https --profile browser --profile video down
docker compose up --wait
```

The profiles make `down` remove the proxy, the browser and the recorder too; the CA stays. Vault runs in dev mode and keeps its keys in memory, and Postgres keeps its data on tmpfs. Reset the two together: after a restart of Vault alone the stored data cannot be decrypted.

`up` rebuilds the shop image from the current sources. When it runs the `migrate` service again, `migrate --seed` brings the catalog up to date with [`seed/products.yaml`](seed/products.yaml), which is compiled into the binary: it inserts and updates products and variants by their key and deletes those that are not in the file. The stock of an existing variant and the customers are not touched; a cart loses only the items whose variant is no longer in the file.

## API

The API takes and returns JSON. An error has the form `{"error": {"code": "…", "message": "…"}}`; `out_of_stock` also lists the `skus` there is not enough of. An item of a cart or of an order has `sku`, the product `slug`, `name`, `price_cents`, `quantity` and `attributes`: the variant's, and the product's `author`, `material` and `screen_size` where it has them; an order keeps its own copy of them.

| Request | What it does |
| --- | --- |
| `GET /healthz` | 200 when Postgres and Vault answer |
| `GET /api/v1/categories` | the categories, each with its `filters`: a `name` for `attr.<name>` and its `values` |
| `GET /api/v1/products` | filters `category`, `q`, `price_min`, `price_max`, `attr.<name>` (10 at most); `sort`, `page`, `per_page`; `q` matches a part of the name or an exact SKU; each product has `in_stock` and its `variants` |
| `GET /api/v1/products/{slug}` | one product with its variants |
| `POST /api/v1/customers` | register: `email`, `name`, `phone`, `salt`, `verifier` |
| `POST /api/v1/customers/confirm` | confirm with `email` and `code` |
| `POST /api/v1/customers/resend-code` | send a new code to `email` |
| `POST /api/v1/auth/srp/start` | start a login with `email` |
| `POST /api/v1/auth/srp/finish` | finish it with `login_id`, `a`, `m1` |
| `GET /api/v1/me` | the profile, signed |
| `DELETE /api/v1/sessions/current` | log out, signed |
| `GET /api/v1/cart` | the cart with its amounts, signed or with `X-Cart-Token` |
| `PUT /api/v1/cart/items/{sku}` | set `quantity`, 1 to 10, in a cart of up to 50 different items; a guest's first one returns `X-Cart-Token` |
| `DELETE /api/v1/cart/items/{sku}` | remove the item |
| `POST /api/v1/cart/merge` | move the cart of the guest's `token` into the customer's, signed; an item in both keeps the larger quantity, new items are added in SKU order until the cart holds 50 different ones and the rest are returned in `dropped` |
| `POST /api/v1/orders` | order the cart to `address` (`recipient`, `line1`, optional `line2`, `city`, `postcode`, two-letter `country`), signed; with `total_cents`, the amount the customer saw, 409 `cart_changed` if the shop's total differs; 201 with `payment_url` |
| `GET /api/v1/orders` | the customer's orders, newest first, without addresses, signed |
| `GET /api/v1/orders/{id}` | one order with its address, signed |
| `POST /api/v1/orders/{id}/cancel` | cancel an order that waits for its payment, signed; the stock comes back, the cart does not |
| `POST /webhooks/payment` | the payment provider's events, signed with `Payment-Signature`; a paid order sends a letter |

`SHOP_PUBLIC_URL` is the address at which customers reach the shop. Links to the shop are to be built from it, never from the `Host` header.

A code lives 15 minutes and allows 5 attempts, a started login lives 60 seconds, a session 30 minutes, an order waits 15 minutes for its payment and then expires. These values and the addresses of the services are environment variables of the `shop` service in [`compose.yaml`](compose.yaml). [`src/config.rs`](src/config.rs) reads them.

If the provider refuses to close the payment of an order past its deadline, the shop asks for the payment: a paid one makes the order paid and sends the letter, with the checks of `payment.paid`, so an order whose webhook never arrived is not left waiting.

## Work on the pages

To work on the pages (Node 22):

```sh
cd web
npm ci
npm run typecheck
npm test
npm run build
```

With the stand up, this runs 1,000 logins and as many wrong passwords:

```sh
cd web
npm ci
SHOP_URL=http://127.0.0.1:8080 npm test -- stand
```

## Payment provider

[`payment-provider/`](payment-provider/) is a second program in the same image, at <http://127.0.0.1:8081>. It keeps payments in memory. It is another company's site, Tollgate Pay: it shares no code or style with the shop. The page names whom the customer pays, from `PAYMENT_MERCHANT_NAME`. Its `url` for a payment is a page on `https://local-demo-pay.bddkit.dev`, which the proxy serves, with a card field; the page waits for the result, offers another try after a decline and sends a paid customer back to the shop. An error has the same form as in the shop's API, except that a body that is not the expected JSON is refused in plain text.

| Request | Access | What it does |
| --- | --- | --- |
| `POST /v1/payments` with `reference`, `amount_cents`, `currency`, optional `return_url` | API secret | 201 with `id`, `status` and `url`; the same `reference` returns the same payment, whatever the other fields say; `return_url`, an absolute `http` or `https` address, is where the page sends the customer back to (the shop gives the order's page) |
| `GET /v1/payments/{id}` | API secret | the payment, with its `status`: `open`, `processing`, `paid` or `cancelled` |
| `POST /v1/payments/{id}/cancel` | API secret | 200, also when already cancelled; 409 while a card is processed or after it was paid |
| `GET /pay/{id}` | open | the payment page; the return address is never taken from the query string |
| `GET /pay/{id}/status` | open | `status` and `last_result` (`null`, `declined` or `paid`), nothing else |
| `POST /pay/{id}` with `card` | open | 202, the result follows; 409 for a payment that is not open; 422 for an unknown card |

The API secret goes in `Authorization: Bearer <secret>`. The card `4242424242424242` pays; `4000000000000002` is declined and leaves the payment open. The result comes after `PAYMENT_RESULT_DELAY_MS`.

The result is also posted to `PAYMENT_WEBHOOK_URL` as `payment.paid` or `payment.declined` with `id`, `type`, `payment_id`, `reference`, `amount_cents` and `currency`. The header is `Payment-Signature: t=<unix seconds>,v1=<hex>`: HMAC-SHA-256 over `<t>.<raw body>` with the webhook secret as text. Anything but a 2xx is retried for 5 minutes with pauses from 1 to 10 seconds, signed anew each time, and every attempt is one log line. The shop takes it at `POST /webhooks/payment` and refuses a signature that is wrong or more than 5 minutes from its clock.

Both secrets are in KV v2 at `secret/shop/payment`, fields `api_secret` and `webhook_secret`. The provider reads them before each use. When Vault does not answer or refuses, it goes on with the values it read last; with none, the API answers 503 and a delivery waits for the next attempt.

## How a scenario signs a webhook

A scenario can play the provider. From [`acceptance/internals/webhook.feature`](acceptance/internals/webhook.feature), after a `Background` that places an order:

```gherkin
  Scenario: A signed webhook is accepted
    The scenario knows the secret, so the shop believes it.

    Given a payment event "payment.paid" of 5490 cents
    And the event is signed with the webhook secret
    When the shop receives the event
    Then the webhook is accepted
    And I should have "orders" with "id: <<order_id>>, status: paid, paid_at!: <<null>>"
    And the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all
```

The webhook steps are in [`acceptance/steps/api/webhook.feature`](acceptance/steps/api/webhook.feature). `a payment event` writes the event into the variable `webhook_body`. `the event is signed with the webhook secret` reads `webhook_secret` from Vault, takes the current time from `<<live_now(unix)>>` and calls this template, which uses the `script` plugin:

```gherkin
  @imports(webhook_body,signing_secret,signed_at)
  @exports(signature)
  Scenario: the signature is computed
    The value of `Payment-Signature`: HMAC-SHA-256 over `<t>.<body>`.

    When I execute script to "signature":
      """
      let t = vars.signed_at;
      let mac = hex(hmac_sha256(vars.signing_secret, t + "." + vars.webhook_body));
      `t=${t},v1=${mac}`
      """
```

`the shop receives the event` sends `webhook_body` with `Payment-Signature` set to the result, so the bytes that were signed are the bytes that are sent. The same file signs with a forged secret and with a time 6 minutes old, both of which the shop refuses.

## Where to look

Letters: Mailpit at <http://127.0.0.1:8025>. The scenarios read the same letters through its REST API.

Database: `postgres://shop:shop@127.0.0.1:5432/shop`, or from the container:

```sh
docker compose exec postgres psql -U shop -d shop -c 'SELECT id, status, email_enc FROM customers'
```

Vault: <http://127.0.0.1:8200>, token `dev-only-token`. For example, the key of personal data and its versions:

```sh
docker compose exec -e VAULT_ADDR=http://127.0.0.1:8200 -e VAULT_TOKEN=dev-only-token vault vault read transit/keys/shop-pii
```

The keys, the payment secrets, the policies and the AppRoles of the shop and of the provider are set up by [`vault/init.sh`](vault/init.sh), [`vault/shop-policy.hcl`](vault/shop-policy.hcl) and [`vault/payment-policy.hcl`](vault/payment-policy.hcl). `init.sh` writes the payment secrets only when they are missing, so `up` does not undo a changed key.

Hawk: a request is signed with the `session_id` as the id and the SRP session key, as 64 hex characters, as the key. The payload hash is required, the clock may differ by 60 seconds and a nonce works once. The signature covers the host and port of `Host`; without a port it is 443 when the proxy's `X-Forwarded-Proto` is `https`, else 80. The server side is [`src/sessions.rs`](src/sessions.rs), the steps are [`acceptance/steps/api/sessions.feature`](acceptance/steps/api/sessions.feature).

SRP: SRP-6a with the 4096-bit group of RFC 5054 and SHA-256. The server side is [`src/login.rs`](src/login.rs), the steps are [`acceptance/steps/api/login.feature`](acceptance/steps/api/login.feature).

Step templates: [`acceptance/steps/`](acceptance/steps/), one file per area. `api/` holds the steps that go through the API, `browser/` the steps of a page, `common/` the ones both suites use. A template declares the variables it takes from the caller with `@imports` and the ones it returns with `@exports`.

## Rust tests

Some tests need the running stand: Postgres with the migrations applied and a Vault set up by `vault/init.sh`. `docker compose up --wait` provides both.

```sh
cargo test --workspace --locked
```

CI uses Rust 1.97.1. `DATABASE_URL` and `VAULT_ADDR` point the tests at other addresses; that Vault still needs the root token `dev-only-token` and the AppRole of `vault/init.sh`. The tests rotate `shop-pii`, load the seed again and leave customers in the database.

The full CI sequence is in [`.github/workflows/ci.yml`](.github/workflows/ci.yml).

## Known simplifications

These are deliberate for a demo.

- Registered addresses can be discovered. Registration answers 409 `email_taken`, and the start of a login answers 401 for an unknown address and 200 for a registered one.
- No route has a rate limit. `resend-code` can be called any number of times for an unconfirmed address, and each new code gets 5 fresh attempts, so the limit on attempts holds per code only.
- Guest carts are never cleaned up.
- There are no refunds, one currency (EUR) and one VAT rate (21%).
- A paid payment whose amount or currency differs from the order leaves the order `awaiting_payment`, holding its stock. After the deadline, every expiry pass logs it.
- The payment provider keeps payments in memory. After a restart it has forgotten them, and the payment link of an open order no longer works. The shop takes a payment that the provider does not know for a closed one, so the order expires and its stock comes back, even if the card was taken and the webhook had not arrived.
- The shop and the provider share `api_secret` and `webhook_secret` through Vault.
- `shop pii rewrap` can miss a registration or a checkout that encrypted before a key rotation and stored its row after the command had passed it. Before older key versions are forbidden, run the command again once the requests that started before the rotation have finished.
- Unconfirmed logins, sessions and nonces live in the memory of the shop. It runs as one instance, and a restart logs everyone out.
- Vault runs in dev mode with a fixed root token and fixed AppRole credentials, and Postgres runs on tmpfs. All ports are bound to 127.0.0.1. The CA key stays in the `proxy-ca` volume.
- The storefront is in English only, and there is no automatic login after the address is confirmed.
- A login is shared by all tabs of a browser. A browser that refuses IndexedDB can read the shop and cannot log in.
- An order is named by its UUID, and the letters are short plain text.
- The order page asks for the whole order every 2 seconds until it is final, and Vault decrypts the address each time.
- The storefront is tested in Chromium only, and with axe-core. It has not been checked in Firefox or WebKit, on a real phone or with a screen reader.
- The shop and its calls to Vault use plain HTTP; HTTPS ends at the proxy of the local stand. Letters go over SMTP without TLS or authentication.
- Letters are not retried. A registration succeeds even if its letter is lost; `resend-code` sends another. A lost letter of a paid order is never sent again.
- The SRP implementation is the crate `srp`, pinned at the pre-release `0.7.0-rc.3`. It has had no independent security audit.

## License

[Apache-2.0](LICENSE)
