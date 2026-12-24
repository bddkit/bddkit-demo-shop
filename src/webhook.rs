//! The payment provider's word on a payment: its webhook, whose signature over
//! the raw body is the only protection of the route, and its answer about a
//! payment it refuses to close. A paid order gets one letter: everything it
//! needs from Vault is decrypted before the order becomes paid, and only the
//! caller that changes the status sends it.

use std::fmt::Write;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::{HeaderMap, StatusCode};
use hmac::{Hmac, KeyInit, Mac};
use serde::Deserialize;
use serde_json::Value;
use sha2::Sha256;
use uuid::Uuid;

use crate::cart::Item;
use crate::customers::invalid;
use crate::error::ApiError;
use crate::login::hex_bytes;
use crate::orders::{Address, ORDER};
use crate::{AppState, column};

const SIGNATURE: &str = "payment-signature";

#[derive(Deserialize)]
struct Event {
    /// The same in every delivery of one event.
    id: String,
    #[serde(rename = "type")]
    kind: String,
    payment_id: String,
    /// The order id.
    reference: String,
    amount_cents: i64,
    currency: String,
}

/// The amounts and items of an order, as `ORDER` writes them.
#[derive(Deserialize)]
struct Order {
    status: String,
    items: Vec<Item>,
    items_cents: i64,
    delivery_cents: i64,
    total_cents: i64,
    vat_cents: i64,
    currency: String,
}

/// `t=<unix seconds>,v1=<hex>`.
struct Signature<'a> {
    /// As sent: it is part of what is signed.
    t: &'a str,
    mac: Vec<u8>,
}

impl<'a> Signature<'a> {
    fn parse(header: &'a str) -> Option<Self> {
        let (t, mac) = header.strip_prefix("t=")?.split_once(",v1=")?;
        Some(Self {
            t,
            mac: hex_bytes(mac, 64)?,
        })
    }

    fn fresh(&self, now: u64, tolerance: Duration) -> bool {
        let t = self.t.parse::<u64>();
        t.is_ok_and(|t| now.abs_diff(t) <= tolerance.as_secs())
    }

    /// Whether it is the HMAC of `<t>.<body>`, compared in constant time.
    fn signs(&self, secret: &str, body: &[u8]) -> bool {
        let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
            unreachable!("HMAC takes a key of any length");
        };
        mac.update(self.t.as_bytes());
        mac.update(b".");
        mac.update(body);
        mac.verify_slice(&self.mac).is_ok()
    }
}

fn invalid_signature() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "invalid_signature",
        "the signature is missing, wrong or too old",
    )
}

/// `POST /webhooks/payment`, signed with `Payment-Signature`.
pub async fn payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<StatusCode, ApiError> {
    let body = body.map_err(|_| invalid("the body cannot be read"))?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ApiError::internal())?
        .as_secs();
    let signature = headers
        .get(SIGNATURE)
        .and_then(|value| value.to_str().ok())
        .and_then(Signature::parse)
        .filter(|signature| signature.fresh(now, state.webhook_tolerance))
        .ok_or_else(invalid_signature)?;
    let secrets = state.payments.secrets(&state.vault).await?;
    if !signature.signs(&secrets.webhook_secret, &body) {
        return Err(invalid_signature());
    }
    let event: Event = serde_json::from_slice(&body).map_err(|_| {
        eprintln!("webhook: the body is not an event");
        invalid("the body is not a payment event")
    })?;
    state.apply(event).await?;
    Ok(StatusCode::OK)
}

impl AppState {
    /// Asks for a payment the provider did not close. A paid one pays its order
    /// with the checks of `payment.paid`; any other waits.
    pub(crate) async fn reconcile(&self, secret: &str, payment: &str) -> Result<(), ApiError> {
        let found = self.payments.read(secret, payment).await;
        let Some(found) = found.filter(|found| found.status == "paid") else {
            return Ok(());
        };
        self.apply(Event {
            // Not an event of the provider, so it has no id; only a decline reads it.
            id: String::new(),
            kind: "payment.paid".to_owned(),
            payment_id: found.id,
            reference: found.reference,
            amount_cents: found.amount_cents,
            currency: found.currency,
        })
        .await
    }

    async fn apply(&self, event: Event) -> Result<(), ApiError> {
        let unknown = || {
            eprintln!("payment event {:?}: no order of the reference", event.kind);
            ApiError::new(StatusCode::NOT_FOUND, "order_not_found", "no such order")
        };
        let id = Uuid::parse_str(&event.reference)
            .map_err(|_| unknown())?
            .to_string();
        let row = self
            .one(
                &format!("{ORDER} WHERE o.id = $1::uuid"),
                vec![id.clone().into()],
            )
            .await?
            .ok_or_else(unknown)?;
        let order: Order = serde_json::from_value(column::<Value>(&row, "body")?)
            .map_err(|_| ApiError::internal())?;
        if column::<String>(&row, "payment_id")? != event.payment_id
            || order.total_cents != event.amount_cents
            || order.currency != event.currency
        {
            eprintln!("order {id}: {:?} does not match it", event.kind);
            return Err(ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "payment_mismatch",
                "the payment does not match the order",
            ));
        }
        if order.status != "awaiting_payment" {
            eprintln!("order {id} is {}: {:?} ignored", order.status, event.kind);
            return Ok(());
        }
        match event.kind.as_str() {
            "payment.paid" => {
                let customer: String = column(&row, "customer")?;
                let address_enc: String = column(&row, "address_enc")?;
                self.pay(&id, &customer, &address_enc, &order).await?;
            }
            "payment.declined" => {
                let recorded = self
                    .execute(
                        "UPDATE orders SET last_decline_at = now(),
                             decline_event_ids = array_append(decline_event_ids, $2)
                         WHERE id = $1::uuid AND status = 'awaiting_payment'
                             AND NOT $2 = ANY(decline_event_ids)",
                        vec![id.clone().into(), event.id.into()],
                    )
                    .await?;
                if recorded == 0 {
                    eprintln!(
                        "order {id}: the decline was already recorded, or the order changed meanwhile: ignored"
                    );
                }
            }
            kind => eprintln!("order {id}: {kind:?} is no known event"),
        }
        Ok(())
    }

    async fn pay(
        &self,
        id: &str,
        customer: &str,
        address_enc: &str,
        order: &Order,
    ) -> Result<(), ApiError> {
        let row = self
            .one(
                "SELECT email_enc FROM customers WHERE id = $1::uuid",
                vec![customer.into()],
            )
            .await?
            .ok_or_else(ApiError::internal)?;
        let email_enc: String = column(&row, "email_enc")?;
        let email = self.vault.decrypt(customer, &email_enc).await?;
        let address = self.vault.decrypt(customer, address_enc).await?;
        let address: Address = serde_json::from_str(&address).map_err(|_| ApiError::internal())?;
        // Registration has parsed it, so this is a fault of the shop.
        let to = email.parse().map_err(|_| {
            eprintln!("mail: order {id}: the address cannot be read");
            ApiError::internal()
        })?;
        let text = letter(id, order, &address);
        // A task of its own: a caller that hangs up drops this request, and
        // must not leave the order paid and the letter unsent.
        // ponytail: a commit that is sent and times out leaves a paid order
        // without its letter.
        let (state, id) = (self.clone(), id.to_owned());
        let paid = tokio::spawn(async move {
            let paid = state
                .execute(
                    "UPDATE orders SET status = 'paid', paid_at = now()
                     WHERE id = $1::uuid AND status = 'awaiting_payment'",
                    vec![id.clone().into()],
                )
                .await?;
            if paid == 0 {
                // The order was paid or closed between the read and the write.
                eprintln!("order {id} changed meanwhile: \"payment.paid\" ignored");
            } else {
                state.send_letter(format!("order {id}"), to, "Your order is paid", text);
            }
            Ok(())
        });
        paid.await.map_err(|_| ApiError::internal())?
    }
}

fn money(cents: i64, currency: &str) -> String {
    format!("{}.{:02} {currency}", cents / 100, cents % 100)
}

fn letter(id: &str, order: &Order, address: &Address) -> String {
    let currency = &order.currency;
    let mut text = format!("Your order {id} is paid.\n\n");
    for item in &order.items {
        // Writing into a `String` does not fail.
        let _ = writeln!(
            text,
            "{} x {} {}, {} each",
            item.quantity,
            item.sku,
            item.name,
            money(item.price_cents, currency)
        );
    }
    let _ = write!(
        text,
        "\nItems: {}\nDelivery: {}\nTotal: {}\nVAT included: {}\n\nDelivery address:\n",
        money(order.items_cents, currency),
        money(order.delivery_cents, currency),
        money(order.total_cents, currency),
        money(order.vat_cents, currency),
    );
    let lines = [
        Some(&address.recipient),
        Some(&address.line1),
        address.line2.as_ref(),
    ];
    for line in lines.into_iter().flatten() {
        let _ = writeln!(text, "{line}");
    }
    let _ = writeln!(
        text,
        "{} {}\n{}",
        address.postcode, address.city, address.country
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &[u8] = br#"{"id":"evt-1"}"#;
    /// Computed elsewhere, the vector of the provider's own test.
    const HEADER: &str =
        "t=1700000000,v1=203826d111c6d219d5f6dd05418682ae2b639ef6cf142b3519a189f2e2655595";

    #[test]
    fn a_signature_is_over_the_time_and_the_raw_body() {
        let signature = Signature::parse(HEADER).unwrap();
        assert!(signature.signs("whsec", BODY));
        assert!(!signature.signs("other", BODY));
        assert!(!signature.signs("whsec", br#"{"id": "evt-1"}"#));
        let moved = HEADER.replace("t=1700000000", "t=1700000001");
        assert!(!Signature::parse(&moved).unwrap().signs("whsec", BODY));
        // A MAC cut short is not a shorter MAC.
        let cut = &HEADER[..HEADER.len() - 2];
        assert!(!Signature::parse(cut).unwrap().signs("whsec", BODY));
    }

    #[test]
    fn a_header_of_another_shape_is_no_signature() {
        for header in ["", "t=1,v1=", "t=1,v1=zz", "v1=00,t=1", "t=1", "t=1,v2=00"] {
            assert!(Signature::parse(header).is_none(), "{header}");
        }
    }

    #[test]
    fn a_signature_is_fresh_within_the_tolerance_on_both_sides() {
        let tolerance = Duration::from_secs(300);
        let signature = Signature::parse("t=1000,v1=00").unwrap();
        for (now, fresh) in [(699, false), (700, true), (1300, true), (1301, false)] {
            assert_eq!(signature.fresh(now, tolerance), fresh, "{now}");
        }
        let unreadable = Signature::parse("t=soon,v1=00").unwrap();
        assert!(!unreadable.fresh(1000, tolerance));
    }
}
