//! The shop's side of the payment provider. The secrets shared with it come from
//! Vault KV and are cached for `SHOP_SECRET_TTL_SECS`; an old value is never used past
//! that. No log line repeats a secret or a response body.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use axum::http::StatusCode;
use reqwest::redirect::Policy;
use serde::Deserialize;
use serde_json::json;
use tokio::time::Instant;

use crate::error::ApiError;
use crate::vault::{PaymentSecrets, Vault, VaultError};

#[derive(Deserialize)]
pub struct Payment {
    pub id: String,
    /// Where the customer pays.
    pub url: String,
}

pub struct Payments {
    http: reqwest::Client,
    /// Without a trailing slash.
    url: String,
    ttl: Duration,
    /// The secrets and when they were asked for.
    secrets: Mutex<Option<(Instant, PaymentSecrets)>>,
}

impl Payments {
    pub fn new(url: &str, ttl: Duration, limit: Duration) -> Result<Self, reqwest::Error> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(limit)
                .redirect(Policy::none())
                .build()?,
            url: url.to_owned(),
            ttl,
            secrets: Mutex::new(None),
        })
    }

    pub async fn secrets(&self, vault: &Vault) -> Result<PaymentSecrets, VaultError> {
        // Not held over the read: a silent Vault would queue every request.
        let cached = self.cache().clone();
        let asked = Instant::now();
        if let Some((read, secrets)) = cached
            && asked < read + self.ttl
        {
            return Ok(secrets);
        }
        let secrets = vault.payment_secrets().await?;
        *self.cache() = Some((asked, secrets.clone()));
        Ok(secrets)
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, Option<(Instant, PaymentSecrets)>> {
        self.secrets.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A payment of `amount_cents`; the provider answers the same one for the
    /// same `reference`.
    pub async fn create(
        &self,
        secret: &str,
        reference: &str,
        amount_cents: i64,
        currency: &str,
    ) -> Result<Payment, ApiError> {
        let body = json!({
            "reference": reference,
            "amount_cents": amount_cents,
            "currency": currency,
        });
        let answer = async {
            self.http
                .post(format!("{}/v1/payments", self.url))
                .bearer_auth(secret)
                .json(&body)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await
        };
        answer.await.map_err(|error| {
            eprintln!("payment: create: {:?}", error.without_url());
            ApiError::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "payment_unavailable",
                "the payment provider is unavailable",
            )
        })
    }

    /// Closes a payment no order was made for. A failure is logged only: nobody
    /// was told where to pay it.
    pub async fn close(&self, secret: &str, id: &str) {
        let closed = self
            .http
            .post(format!("{}/v1/payments/{id}/cancel", self.url))
            .bearer_auth(secret)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status);
        if let Err(error) = closed {
            eprintln!("payment {id}: not closed: {:?}", error.without_url());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    use axum::routing::{get, post};
    use axum::{Json, Router};

    use super::*;

    const TTL: Duration = Duration::from_millis(200);

    #[tokio::test]
    async fn the_secrets_are_read_again_after_their_lifetime_and_never_used_past_it() {
        // The value of read `n`; the third read and later fail.
        let reads = Arc::new(AtomicU32::new(0));
        let count = Arc::clone(&reads);
        let login = json!({"auth": {"client_token": "t", "lease_duration": 60}});
        let router = Router::new()
            .route("/v1/auth/approle/login", post(async move || Json(login)))
            .route(
                "/v1/secret/data/shop/payment",
                get(async move || match count.fetch_add(1, Ordering::SeqCst) {
                    n @ 0..2 => Ok(Json(json!({"data": {"data": {
                        "api_secret": n.to_string(),
                        "webhook_secret": format!("hook-{n}"),
                    }}}))),
                    _ => Err(StatusCode::INTERNAL_SERVER_ERROR),
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let limit = Duration::from_secs(5);
        let vault = Vault::new(&address, "role", "secret", limit).unwrap();
        let payments = Payments::new("http://provider", TTL, limit).unwrap();

        let read = async || {
            let secrets = payments.secrets(&vault).await;
            secrets.map(|s| (s.api_secret, s.webhook_secret))
        };
        let pair = |n: &str| (n.to_owned(), format!("hook-{n}"));
        assert_eq!(read().await.unwrap(), pair("0"));
        assert_eq!(read().await.unwrap(), pair("0"));
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        tokio::time::sleep(TTL).await;
        assert_eq!(read().await.unwrap(), pair("1"));
        tokio::time::sleep(TTL).await;
        assert!(read().await.is_err());
    }
}
