//! The two payment secrets, read from Vault KV before each use. When Vault does
//! not answer, or refuses, the last values that were read stay in use. No log
//! line repeats a secret, a token or a response body.

use std::time::Duration;

use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Mutex;

/// Login and read together: the shop gives the provider 2 seconds, so an answer
/// from the last values has to come well before that.
const LIMIT: Duration = Duration::from_secs(1);

#[derive(Clone, Deserialize)]
pub struct Secrets {
    pub api_secret: String,
    pub webhook_secret: String,
}

pub struct Vault {
    http: reqwest::Client,
    address: String,
    role_id: String,
    secret_id: String,
    token: Mutex<Option<String>>,
    last: Mutex<Option<Secrets>>,
}

impl Vault {
    pub fn new(address: &str, role_id: &str, secret_id: &str) -> Result<Self, reqwest::Error> {
        Ok(Self {
            http: reqwest::Client::builder().timeout(LIMIT).build()?,
            address: address.trim_end_matches('/').to_owned(),
            role_id: role_id.to_owned(),
            secret_id: secret_id.to_owned(),
            token: Mutex::new(None),
            last: Mutex::new(None),
        })
    }

    /// `None` only when Vault has never given them.
    pub async fn secrets(&self) -> Option<Secrets> {
        let cause = match tokio::time::timeout(LIMIT, self.read()).await {
            Ok(Ok(secrets)) => {
                *self.last.lock().await = Some(secrets.clone());
                return Some(secrets);
            }
            Ok(Err(error)) => error.without_url().to_string(),
            Err(_) => "timed out".to_owned(),
        };
        eprintln!("vault: {cause}");
        self.last.lock().await.clone()
    }

    async fn read(&self) -> Result<Secrets, reqwest::Error> {
        let cached = self.token.lock().await.clone();
        if let Some(token) = cached {
            match self.get(&token).await {
                // The token has expired or was revoked: log in again.
                Err(error) if error.status() == Some(StatusCode::FORBIDDEN) => {}
                answer => return answer,
            }
        }
        let token = self.login().await?;
        *self.token.lock().await = Some(token.clone());
        self.get(&token).await
    }

    async fn login(&self) -> Result<String, reqwest::Error> {
        #[derive(Deserialize)]
        struct Login {
            auth: Auth,
        }
        #[derive(Deserialize)]
        struct Auth {
            client_token: String,
        }
        let body: Value = json!({"role_id": self.role_id, "secret_id": self.secret_id});
        let login: Login = self
            .http
            .post(format!("{}/v1/auth/approle/login", self.address))
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(login.auth.client_token)
    }

    async fn get(&self, token: &str) -> Result<Secrets, reqwest::Error> {
        #[derive(Deserialize)]
        struct Read {
            data: Data,
        }
        #[derive(Deserialize)]
        struct Data {
            data: Secrets,
        }
        let read: Read = self
            .http
            .get(format!("{}/v1/secret/data/shop/payment", self.address))
            .header("X-Vault-Token", token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(read.data.data)
    }
}
