//! Webhooks: signed anew for every attempt and repeated until a 2xx.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use hmac::{Hmac, KeyInit, Mac};
use serde::Serialize;
use sha2::Sha256;
use tokio::time::Instant;

use crate::Provider;

const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(10);
/// No attempt starts later than this after the first one.
const GIVE_UP_AFTER: Duration = Duration::from_secs(300);
/// One attempt. Far above the limits of the receiver, so that its own answer
/// about a slow upstream still arrives.
pub(crate) const ATTEMPT_LIMIT: Duration = Duration::from_secs(10);

#[derive(Serialize)]
pub(crate) struct Event {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub payment_id: String,
    pub reference: String,
    pub amount_cents: u64,
    pub currency: String,
}

/// The value of `Payment-Signature`: HMAC-SHA-256 over `<t>.<body>`.
pub fn signature(secret: &str, t: u64, body: &str) -> String {
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else {
        unreachable!("HMAC takes a key of any length");
    };
    mac.update(format!("{t}.{body}").as_bytes());
    let hex: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("t={t},v1={hex}")
}

impl Provider {
    pub(crate) async fn deliver(&self, event: Event) {
        let Ok(body) = serde_json::to_string(&event) else {
            unreachable!("an event is strings and a number");
        };
        let started = Instant::now();
        let mut pause = FIRST_PAUSE;
        loop {
            let (delivered, answer) = self.attempt(&body).await;
            println!("delivery {} {}: {answer}", event.payment_id, event.kind);
            if delivered {
                return;
            }
            if started.elapsed() + pause > GIVE_UP_AFTER {
                println!("delivery {} {}: given up", event.payment_id, event.kind);
                return;
            }
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(LONGEST_PAUSE);
        }
    }

    /// Whether it was taken, and what the log says about it.
    async fn attempt(&self, body: &str) -> (bool, String) {
        let Some(secrets) = self.vault.secrets().await else {
            return (false, "no webhook secret".to_owned());
        };
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let sent = self
            .http
            .post(&self.webhook_url)
            .header("Content-Type", "application/json")
            .header(
                "Payment-Signature",
                signature(&secrets.webhook_secret, t, body),
            )
            .body(body.to_owned())
            .send()
            .await;
        match sent {
            Ok(response) => (
                response.status().is_success(),
                response.status().as_u16().to_string(),
            ),
            // `Debug` keeps the cause: refused, timed out, unknown host.
            Err(error) => (false, format!("{:?}", error.without_url())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::signature;

    #[test]
    fn a_signature_matches_a_vector_computed_elsewhere() {
        assert_eq!(
            signature("whsec", 1_700_000_000, r#"{"id":"evt-1"}"#),
            "t=1700000000,v1=203826d111c6d219d5f6dd05418682ae2b639ef6cf142b3519a189f2e2655595"
        );
    }
}
