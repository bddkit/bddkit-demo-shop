//! The shop's client of Vault transit and KV, logged in with its AppRole. No error
//! or log line repeats a plaintext, a token, a secret id or a response body.

use std::fmt;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::error::ApiError;

/// Personal data; derived, the context is the customer id.
const PII_KEY: &str = "shop-pii";
/// HMAC for lookups. Never rotated: a rotation changes every HMAC.
const INDEX_KEY: &str = "shop-email-index";

#[derive(Debug)]
pub enum VaultError {
    /// Vault answered and said no, on this API path.
    Status(StatusCode, String),
    /// No usable answer in time. The text starts with the API path.
    Unavailable(String),
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status(status, path) => write!(f, "{path}: answered {status}"),
            Self::Unavailable(cause) => f.write_str(cause),
        }
    }
}

impl std::error::Error for VaultError {}

impl From<VaultError> for ApiError {
    fn from(error: VaultError) -> Self {
        eprintln!("vault: {error}");
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "vault_unavailable",
            "vault is unavailable",
        )
    }
}

/// What the shop and the payment provider share.
#[derive(Clone)]
pub struct PaymentSecrets {
    /// The shop sends it to the provider.
    pub api_secret: String,
    /// The provider signs its webhooks with it.
    pub webhook_secret: String,
}

/// A token and what is needed to renew it.
struct Session {
    token: String,
    lease: u64,
    /// Two thirds into the lease.
    renew_at: Instant,
}

impl Session {
    /// Reads the `auth` block of a login or a renewal made at `asked`.
    fn read(answer: &Value, asked: Instant, path: &str) -> Result<Self, VaultError> {
        let token = string(answer, path, "/auth/client_token")?;
        let lease = number(answer, path, "/auth/lease_duration")?;
        let renew_at = asked + Duration::from_secs(lease) * 2 / 3;
        Ok(Self {
            token,
            lease,
            renew_at,
        })
    }
}

pub struct Vault {
    http: reqwest::Client,
    address: String,
    role_id: String,
    secret_id: String,
    limit: Duration,
    session: Mutex<Option<Session>>,
}

impl Vault {
    /// `limit` bounds each operation, the login it may need included. Nothing
    /// is sent until the first operation, so the shop starts while Vault is down.
    pub fn new(
        address: &str,
        role_id: &str,
        secret_id: &str,
        limit: Duration,
    ) -> Result<Self, reqwest::Error> {
        Ok(Self {
            http: reqwest::Client::builder().timeout(limit).build()?,
            address: address.to_owned(),
            role_id: role_id.to_owned(),
            secret_id: secret_id.to_owned(),
            limit,
            session: Mutex::new(None),
        })
    }

    pub async fn encrypt(&self, customer_id: &str, plaintext: &str) -> Result<String, VaultError> {
        let body = json!({
            "plaintext": STANDARD.encode(plaintext),
            "context": STANDARD.encode(customer_id),
        });
        self.transit("encrypt", PII_KEY, body, "/data/ciphertext")
            .await
    }

    pub async fn decrypt(&self, customer_id: &str, ciphertext: &str) -> Result<String, VaultError> {
        let body = json!({"ciphertext": ciphertext, "context": STANDARD.encode(customer_id)});
        let field = "/data/plaintext";
        let encoded = self.transit("decrypt", PII_KEY, body, field).await?;
        STANDARD
            .decode(encoded)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| unexpected(&format!("transit/decrypt/{PII_KEY}"), field))
    }

    /// The same plaintext under the latest key version, without exposing it.
    pub async fn rewrap(&self, customer_id: &str, ciphertext: &str) -> Result<String, VaultError> {
        let body = json!({"ciphertext": ciphertext, "context": STANDARD.encode(customer_id)});
        self.transit("rewrap", PII_KEY, body, "/data/ciphertext")
            .await
    }

    /// The latest version of the key of personal data.
    pub async fn key_version(&self) -> Result<u64, VaultError> {
        let path = format!("transit/keys/{PII_KEY}");
        let answer = self.call(Method::GET, &path, None).await?;
        number(&answer, &path, "/data/latest_version")
    }

    /// The two secrets shared with the payment provider, from one read.
    pub async fn payment_secrets(&self) -> Result<PaymentSecrets, VaultError> {
        let path = "secret/data/shop/payment";
        let answer = self.call(Method::GET, path, None).await?;
        Ok(PaymentSecrets {
            api_secret: string(&answer, path, "/data/data/api_secret")?,
            webhook_secret: string(&answer, path, "/data/data/webhook_secret")?,
        })
    }

    /// What an address is looked up by, in any letter case.
    pub async fn email_index(&self, email: &str) -> Result<String, VaultError> {
        self.hmac(&format!("email:{}", email.to_lowercase())).await
    }

    pub async fn code_hmac(&self, customer_id: &str, code: &str) -> Result<String, VaultError> {
        self.hmac(&format!("code:{customer_id}:{code}")).await
    }

    /// `sys/health` needs no token and answers non-2xx when sealed or
    /// uninitialised.
    pub(crate) async fn healthy(&self) -> bool {
        match self.send(Method::GET, "sys/health", None, None).await {
            Ok(_) => true,
            Err(error) => {
                eprintln!("healthz: vault: {error}");
                false
            }
        }
    }

    async fn hmac(&self, input: &str) -> Result<String, VaultError> {
        let body = json!({"input": STANDARD.encode(input)});
        self.transit("hmac", INDEX_KEY, body, "/data/hmac").await
    }

    /// One transit operation; the text of `field` in its answer.
    async fn transit(
        &self,
        action: &str,
        key: &str,
        body: Value,
        field: &str,
    ) -> Result<String, VaultError> {
        let path = format!("transit/{action}/{key}");
        let answer = self.call(Method::POST, &path, Some(body)).await?;
        string(&answer, &path, field)
    }

    /// One authenticated request within `limit`.
    async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value, VaultError> {
        let call = async {
            let token = self.token().await?;
            let answer = self.answer(method, path, Some(&token), body).await;
            if let Err(VaultError::Status(StatusCode::FORBIDDEN, _)) = answer {
                // The token may be revoked: the next operation logs in again,
                // unless another one has done so already.
                self.session
                    .lock()
                    .await
                    .take_if(|session| session.token == token);
            }
            answer
        };
        tokio::time::timeout(self.limit, call)
            .await
            .unwrap_or_else(|_| Err(VaultError::Unavailable(format!("{path}: timed out"))))
    }

    /// The cached token, renewed late in its lease. A token that cannot be
    /// renewed for a whole lease, at its max TTL, is replaced by a new login.
    async fn token(&self) -> Result<String, VaultError> {
        let mut session = self.session.lock().await;
        let asked = Instant::now();
        if let Some(current) = session.as_mut() {
            if asked < current.renew_at {
                return Ok(current.token.clone());
            }
            let path = "auth/token/renew-self";
            let answer = self
                .answer(Method::POST, path, Some(&current.token), None)
                .await;
            if let Ok(renewed) = answer.and_then(|answer| Session::read(&answer, asked, path))
                && renewed.lease >= current.lease
            {
                *current = renewed;
                return Ok(current.token.clone());
            }
        }
        let body = json!({"role_id": self.role_id, "secret_id": self.secret_id});
        let path = "auth/approle/login";
        let answer = self.answer(Method::POST, path, None, Some(body)).await?;
        let fresh = Session::read(&answer, asked, path)?;
        let token = fresh.token.clone();
        *session = Some(fresh);
        Ok(token)
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Result<reqwest::Response, VaultError> {
        let mut request = self
            .http
            .request(method, format!("{}/v1/{path}", self.address));
        if let Some(token) = token {
            request = request.header("X-Vault-Token", token);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.map_err(|e| transport(path, e))?;
        if !response.status().is_success() {
            return Err(VaultError::Status(response.status(), path.to_owned()));
        }
        Ok(response)
    }

    async fn answer(
        &self,
        method: Method,
        path: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Result<Value, VaultError> {
        let response = self.send(method, path, token, body).await?;
        response.json().await.map_err(|e| transport(path, e))
    }
}

/// `Debug` keeps the underlying cause; the URL may carry credentials.
fn transport(path: &str, error: reqwest::Error) -> VaultError {
    VaultError::Unavailable(format!("{path}: {:?}", error.without_url()))
}

fn unexpected(path: &str, field: &str) -> VaultError {
    VaultError::Unavailable(format!("{path}: unexpected answer: no {field}"))
}

fn string(answer: &Value, path: &str, field: &str) -> Result<String, VaultError> {
    answer
        .pointer(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| unexpected(path, field))
}

fn number(answer: &Value, path: &str, field: &str) -> Result<u64, VaultError> {
    answer
        .pointer(field)
        .and_then(Value::as_u64)
        .ok_or_else(|| unexpected(path, field))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_failure_is_503_vault_unavailable() {
        for error in [
            VaultError::Status(StatusCode::BAD_REQUEST, "sys/health".to_owned()),
            VaultError::Unavailable("timed out".to_owned()),
        ] {
            let answer = ApiError::from(error);
            assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(answer.code, "vault_unavailable");
        }
    }
}
