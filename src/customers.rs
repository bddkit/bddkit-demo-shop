//! Registration and confirmation of the email address. Personal data reaches
//! Postgres only as Vault ciphertexts, and no log line repeats it or a code.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use lettre::message::Mailbox;
use lettre::message::header::ContentType;
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use sea_orm::{ConnectionTrait, DbBackend, QueryResult, Statement, Value as SqlValue};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::AppState;
use crate::error::ApiError;
use crate::login;

const SENDER: &str = "Shop <shop@example.com>";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    email: String,
    name: String,
    phone: String,
    /// Both of SRP-6a, as hex; the password never reaches the shop.
    salt: String,
    verifier: String,
}

impl Registration {
    /// The address to write to, once every field is acceptable.
    fn check(&self) -> Result<Address, ApiError> {
        let text = |value: &str, max: usize| {
            !value.trim().is_empty()
                && value.chars().count() <= max
                && !value.chars().any(char::is_control)
        };
        if !text(&self.name, 200) {
            return Err(invalid("name is 1 to 200 characters"));
        }
        if !text(&self.phone, 32) {
            return Err(invalid("phone is 1 to 32 characters"));
        }
        if login::hex_bytes(&self.salt, 128).is_none() || !self.salt.len().is_multiple_of(2) {
            return Err(invalid("salt is up to 64 bytes as hex"));
        }
        // 1024 digits: the 4096-bit group.
        if !login::hex_bytes(&self.verifier, 1024).is_some_and(|v| login::usable_verifier(&v)) {
            return Err(invalid(
                "verifier is a hex number of up to 4096 bits, not 0 modulo N",
            ));
        }
        Some(&self.email)
            .filter(|email| text(email, 254))
            .and_then(|email| email.parse().ok())
            .ok_or_else(|| invalid("email is not an address"))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    email: String,
    code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resend {
    email: String,
}

pub(crate) fn invalid(message: &str) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "invalid_request", message)
}

fn refused(code: &'static str, message: &str) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, code, message)
}

fn wrong_code() -> ApiError {
    refused("code_invalid", "the code is wrong")
}

pub(crate) fn body<T>(json: Result<Json<T>, JsonRejection>) -> Result<T, ApiError> {
    // The rejection quotes what it could not read.
    json.map(|Json(body)| body)
        .map_err(|_| invalid("the body is not the expected JSON object"))
}

fn new_code() -> String {
    format!("{:06}", rand::random_range(0..1_000_000))
}

pub async fn register(
    State(state): State<AppState>,
    json: Result<Json<Registration>, JsonRejection>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let new = body(json)?;
    let to = new.check()?;
    // Made here, before the row: it is the context of every ciphertext.
    let id = Uuid::now_v7().to_string();
    let vault = &state.vault;
    let code = new_code();
    let values: Vec<SqlValue> = vec![
        id.clone().into(),
        vault.email_index(&new.email).await?.into(),
        vault.encrypt(&id, &new.email).await?.into(),
        vault.encrypt(&id, &new.name).await?.into(),
        vault.encrypt(&id, &new.phone).await?.into(),
        new.salt.into(),
        vault.encrypt(&id, &new.verifier).await?.into(),
        vault.code_hmac(&id, &code).await?.into(),
        state.code_ttl.as_secs_f64().into(),
        state.code_attempts.into(),
    ];
    // One statement: a customer never exists without a code.
    let inserted = state
        .execute(
            "WITH customer AS (
                 INSERT INTO customers
                     (id, email_hmac, email_enc, name_enc, phone_enc, srp_salt, srp_verifier_enc, status)
                 VALUES ($1::uuid, $2, $3, $4, $5, $6, $7, 'pending')
                 ON CONFLICT (email_hmac) DO NOTHING
                 RETURNING id
             )
             INSERT INTO email_confirmations (customer_id, code_hmac, expires_at, attempts_left)
             SELECT id, $8, now() + make_interval(secs => $9), $10 FROM customer",
            values,
        )
        .await?;
    if inserted == 0 {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "email_taken",
            "the address is already registered",
        ));
    }
    state.send_code(&id, to, &code);
    Ok((
        StatusCode::CREATED,
        Json(json!({"id": id, "status": "pending"})),
    ))
}

pub async fn confirm(
    State(state): State<AppState>,
    json: Result<Json<Confirmation>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let sent = body(json)?;
    let Some((id, _)) = state.pending(&sent.email).await? else {
        return Err(wrong_code());
    };
    let hmac = state.vault.code_hmac(&id, &sent.code).await?;
    // The attempt is taken before the code is compared, so that requests sent
    // at the same time cannot try more codes than allowed.
    let tried = state
        .one(
            "UPDATE email_confirmations SET attempts_left = attempts_left - 1
             WHERE customer_id = $1::uuid AND attempts_left > 0 AND expires_at > now()
             RETURNING code_hmac",
            vec![id.clone().into()],
        )
        .await?;
    let Some(tried) = tried else {
        let left = state
            .one(
                "SELECT expires_at <= now() AS expired FROM email_confirmations
                 WHERE customer_id = $1::uuid",
                vec![id.into()],
            )
            .await?;
        return Err(match left {
            None => wrong_code(),
            Some(row) if column::<bool>(&row, "expired")? => {
                refused("code_expired", "the code has expired")
            }
            Some(_) => refused("attempts_exceeded", "no attempts are left"),
        });
    };
    if column::<String>(&tried, "code_hmac")? != hmac {
        return Err(wrong_code());
    }
    // No row: a new code replaced this one in the meantime.
    let confirmed = state
        .execute(
            "WITH used AS (
                 DELETE FROM email_confirmations
                 WHERE customer_id = $1::uuid AND code_hmac = $2
                 RETURNING customer_id
             )
             UPDATE customers SET status = 'confirmed', confirmed_at = now()
             WHERE id IN (SELECT customer_id FROM used)",
            vec![id.into(), hmac.into()],
        )
        .await?;
    if confirmed == 0 {
        return Err(wrong_code());
    }
    Ok(StatusCode::NO_CONTENT)
}

/// 202 for any address, registered or not.
pub async fn resend(
    State(state): State<AppState>,
    json: Result<Json<Resend>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let asked = body(json)?;
    let Some((id, email_enc)) = state.pending(&asked.email).await? else {
        return Ok(StatusCode::ACCEPTED);
    };
    // The stored address, not the asked one: an HMAC match ignores letter
    // case, and two different characters can share a lower case.
    let stored = state.vault.decrypt(&id, &email_enc).await?;
    let code = new_code();
    let hmac = state.vault.code_hmac(&id, &code).await?;
    let replaced = state
        .execute(
            "UPDATE email_confirmations
             SET code_hmac = $2, expires_at = now() + make_interval(secs => $3), attempts_left = $4
             WHERE customer_id = $1::uuid",
            vec![
                id.clone().into(),
                hmac.into(),
                state.code_ttl.as_secs_f64().into(),
                state.code_attempts.into(),
            ],
        )
        .await?;
    match stored.parse() {
        Ok(to) if replaced == 1 => state.send_code(&id, to, &code),
        Ok(_) => {}
        Err(_) => eprintln!("mail: customer {id}: the stored address cannot be read"),
    }
    Ok(StatusCode::ACCEPTED)
}

fn statement(sql: &str, values: Vec<SqlValue>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Postgres, sql, values)
}

pub(crate) fn column<T: sea_orm::TryGetable>(row: &QueryResult, name: &str) -> Result<T, ApiError> {
    row.try_get("", name).map_err(|error| {
        eprintln!("postgres: column {name}: {error}");
        ApiError::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "the request failed",
        )
    })
}

impl AppState {
    pub(crate) async fn one(
        &self,
        sql: &str,
        values: Vec<SqlValue>,
    ) -> Result<Option<QueryResult>, ApiError> {
        self.query(self.db.query_one_raw(statement(sql, values)))
            .await
    }

    /// Returns the number of rows written.
    async fn execute(&self, sql: &str, values: Vec<SqlValue>) -> Result<u64, ApiError> {
        let done = self
            .query(self.db.execute_raw(statement(sql, values)))
            .await?;
        Ok(done.rows_affected())
    }

    /// The id and the encrypted address of the unconfirmed customer.
    async fn pending(&self, email: &str) -> Result<Option<(String, String)>, ApiError> {
        let index = self.vault.email_index(email).await?;
        let row = self
            .one(
                "SELECT id::text AS id, email_enc FROM customers
                 WHERE email_hmac = $1 AND status = 'pending'",
                vec![index.into()],
            )
            .await?;
        row.map(|row| Ok((column(&row, "id")?, column(&row, "email_enc")?)))
            .transpose()
    }

    /// In the background and once: a lost letter is what `resend-code` is for.
    fn send_code(&self, id: &str, to: Address, code: &str) {
        let letter = SENDER.parse::<Mailbox>().ok().and_then(|from| {
            Message::builder()
                .from(from)
                .to(Mailbox::new(None, to))
                .subject("Confirm your address")
                .header(ContentType::TEXT_PLAIN)
                .body(format!("Your confirmation code is {code}.\n"))
                .ok()
        });
        let Some(letter) = letter else {
            eprintln!("mail: customer {id}: the letter cannot be built");
            return;
        };
        let mailer = self.mailer.clone();
        let limit = self.upstream_timeout;
        let id = id.to_owned();
        tokio::spawn(async move {
            if let Err(cause) = deliver(mailer, letter, limit).await {
                eprintln!("mail: customer {id}: {cause}");
            }
        });
    }
}

/// Sends one letter within `limit`; lettre's own timeout covers the connection
/// only. The error is fit for the log: a server's answer may quote the address.
async fn deliver(
    mailer: AsyncSmtpTransport<Tokio1Executor>,
    letter: Message,
    limit: Duration,
) -> Result<(), String> {
    let Ok(sent) = tokio::time::timeout(limit, mailer.send(letter)).await else {
        return Err("timed out".to_owned());
    };
    sent.map(drop).map_err(|error| match error.status() {
        Some(status) => format!("answered {status}"),
        // Its source is the line the server sent.
        None if error.is_response() => "unreadable answer".to_owned(),
        None => std::error::Error::source(&error)
            .map_or_else(|| "not sent".to_owned(), ToString::to_string),
    })
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use tokio::net::TcpListener;

    use super::*;

    const LIMIT: Duration = Duration::from_millis(300);

    async fn send_to(server: &TcpListener) -> String {
        let port = server.local_addr().unwrap().port();
        let mailer = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous("127.0.0.1")
            .port(port)
            .build();
        let letter = Message::builder()
            .from(SENDER.parse().unwrap())
            .to("ada@example.com".parse().unwrap())
            .body(String::new())
            .unwrap();
        deliver(mailer, letter, LIMIT).await.unwrap_err()
    }

    #[tokio::test]
    async fn a_silent_server_is_given_up_after_the_limit() {
        // Bound and never accepted: the connection opens and nothing answers.
        let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let started = Instant::now();
        assert_eq!(send_to(&silent).await, "timed out");
        assert!(started.elapsed() < LIMIT * 4, "{:?}", started.elapsed());
    }

    #[tokio::test]
    async fn an_unreadable_answer_is_not_repeated() {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (cause, ()) = tokio::join!(send_to(&server), async {
            let (stream, _) = server.accept().await.unwrap();
            stream.writable().await.unwrap();
            stream
                .try_write(b"user <ada@example.com> unknown\r\n")
                .unwrap();
            tokio::time::sleep(LIMIT).await;
        });
        assert_eq!(cause, "unreadable answer");
    }
}
