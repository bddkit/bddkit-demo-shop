//! The sessions of logged-in customers. Every request of a session is signed
//! with Hawk: the id is the `session_id`, the key is the SRP session key as 64
//! hex characters taken as text, the payload hash is required. A route takes a
//! [`Customer`] to be open to signed requests only, or a [`Caller`] to be open
//! to others too. No key is logged.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{FromRequest, Request, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, HOST};
use axum::http::request::Parts;
use axum::http::uri::Authority;
use axum::http::{HeaderMap, HeaderName, StatusCode};
use hawk::{Header, Key, PayloadHasher, RequestBuilder, SHA256};
use serde_json::{Value, json};
use tokio::time::Instant;

use crate::error::ApiError;
use crate::{AppState, column};

/// How far the time of a signature may be from the shop's.
const SKEW: Duration = Duration::from_secs(60);

const FORWARDED_PROTO: HeaderName = HeaderName::from_static("x-forwarded-proto");

/// The most bytes of a nonce: it is stored, and `bddkit-api` sends 24.
const NONCE_BYTES: usize = 64;

struct Session {
    customer_id: String,
    key: String,
    until: Instant,
    /// The nonces taken, each until no signature with it can pass any more.
    nonces: HashMap<String, Instant>,
}

/// The sessions of this process, by `session_id`.
#[derive(Default)]
pub struct Sessions(Mutex<HashMap<String, Session>>);

impl Sessions {
    fn all(&self) -> std::sync::MutexGuard<'_, HashMap<String, Session>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the id of the new session.
    pub fn open(&self, customer_id: String, key: String, lifetime: Duration) -> String {
        let id = crate::hex(&rand::random::<[u8; 16]>());
        let now = Instant::now();
        let mut sessions = self.all();
        // ponytail: a sweep of all per login, as for the started logins.
        sessions.retain(|_, session| session.until > now);
        sessions.insert(
            id.clone(),
            Session {
                customer_id,
                key,
                until: now + lifetime,
                nonces: HashMap::new(),
            },
        );
        id
    }

    fn close(&self, id: &str) {
        self.all().remove(id);
    }

    /// The customer of a request that is signed by the key of a live session
    /// and was not seen before. One lock over all of it: of two copies of a
    /// request sent at the same time one passes.
    fn accept(&self, parts: &Parts, body: &[u8]) -> Option<Customer> {
        let header = parse(text(parts, &AUTHORIZATION)?)?;
        let (id, nonce) = (header.id.as_deref()?, header.nonce.as_deref()?);
        if nonce.len() > NONCE_BYTES {
            return None;
        }
        // ponytail: one lock over the MAC of every request, and each scans the
        // nonces of its session; a lock per session if requests ever queue.
        let mut sessions = self.all();
        let now = Instant::now();
        let session = sessions.get_mut(id).filter(|session| session.until > now)?;
        if !signed(&session.key, &header, parts, body, SKEW) {
            return None;
        }
        fresh(&mut session.nonces, nonce, now).then(|| Customer {
            id: session.customer_id.clone(),
            session_id: id.to_owned(),
        })
    }
}

/// Takes the nonce, once. It is kept for a second over twice the skew: a
/// signature made with a clock that is ahead passes for twice the skew after
/// its first use, the last moment included.
fn fresh(nonces: &mut HashMap<String, Instant>, nonce: &str, now: Instant) -> bool {
    nonces.retain(|_, until| *until > now);
    match nonces.entry(nonce.to_owned()) {
        Entry::Occupied(_) => false,
        Entry::Vacant(free) => {
            free.insert(now + 2 * SKEW + Duration::from_secs(1));
            true
        }
    }
}

fn text<'a>(parts: &'a Parts, name: &HeaderName) -> Option<&'a str> {
    parts.headers.get(name)?.to_str().ok()
}

fn parse(authorization: &str) -> Option<Header> {
    let (scheme, attributes) = authorization.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("hawk") {
        return None;
    }
    // `hawk` panics on a `ts` past what a time holds. Its values are quoted and
    // take no escapes, so names and values take turns between the quotes.
    let pieces: Vec<&str> = attributes.split('"').collect();
    let panics = |pair: &[&str]| {
        let between = |c: char| c == ',' || c == '=' || c.is_whitespace();
        pair.len() == 2
            && pair[0].trim_matches(between) == "ts"
            && pair[1].parse::<u64>().is_ok_and(|ts| ts > i64::MAX as u64)
    };
    if pieces.chunks(2).any(panics) {
        return None;
    }
    attributes.parse().ok()
}

/// Whether `header` signs this request: method, path, the host and port of the
/// `Host` header, the body with its media type, and the time. A `Host` without
/// a port means 443 when the proxy says that the request came by HTTPS, else 80.
fn signed(key: &str, header: &Header, parts: &Parts, body: &[u8], skew: Duration) -> bool {
    let media_type = text(parts, &CONTENT_TYPE)
        .and_then(|value| value.split(';').next())
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let host = text(parts, &HOST).and_then(|host| host.parse::<Authority>().ok());
    let path = parts.uri.path_and_query();
    let (Some(host), Some(path), Ok(key), Ok(hash)) = (
        host,
        path,
        Key::new(key, SHA256),
        PayloadHasher::hash(media_type, SHA256, body),
    ) else {
        return false;
    };
    let name = host.host().to_ascii_lowercase();
    // The proxy sets the header itself. A client that reaches the shop directly
    // and forges it only changes the port that its own signature must cover.
    let https = text(parts, &FORWARDED_PROTO) == Some("https");
    let port = host.port_u16().unwrap_or(if https { 443 } else { 80 });
    RequestBuilder::new(parts.method.as_str(), &name, port, path.as_str())
        .hash(&hash[..])
        .request()
        .validate_header(header, &key, skew)
}

/// Who signed the request.
pub struct Customer {
    pub id: String,
    session_id: String,
}

pub fn unauthorized() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "unauthorized",
        "the request is not signed by a session",
    )
}

/// Anyone, with the body. A request with an `Authorization` header is a
/// customer's: if its signature does not pass it is refused, never a guest's.
pub struct Caller {
    pub customer: Option<Customer>,
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl FromRequest<AppState> for Caller {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &AppState) -> Result<Self, ApiError> {
        let (parts, body) = request.into_parts();
        let signs = parts.headers.contains_key(AUTHORIZATION);
        let request = Request::from_parts(parts.clone(), body);
        let body = Bytes::from_request(request, state).await.map_err(|_| {
            if signs {
                unauthorized()
            } else {
                crate::customers::invalid("the body cannot be read")
            }
        })?;
        let customer = if signs {
            let accepted = state.sessions.accept(&parts, &body);
            Some(accepted.ok_or_else(unauthorized)?)
        } else {
            None
        };
        Ok(Self {
            customer,
            headers: parts.headers,
            body,
        })
    }
}

impl FromRequest<AppState> for Customer {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &AppState) -> Result<Self, ApiError> {
        // Whatever is wrong with the request, a signed-only route answers 401.
        Caller::from_request(request, state)
            .await
            .ok()
            .and_then(|caller| caller.customer)
            .ok_or_else(unauthorized)
    }
}

/// `GET /me`
pub async fn me(
    State(state): State<AppState>,
    customer: Customer,
) -> Result<Json<Value>, ApiError> {
    let id = customer.id;
    let row = state
        .one(
            "SELECT email_enc, name_enc, phone_enc FROM customers WHERE id = $1::uuid",
            vec![id.clone().into()],
        )
        .await?
        .ok_or_else(unauthorized)?;
    let plain = async |name| -> Result<String, ApiError> {
        let encrypted: String = column(&row, name)?;
        Ok(state.vault.decrypt(&id, &encrypted).await?)
    };
    let (email, name, phone) = (
        plain("email_enc").await?,
        plain("name_enc").await?,
        plain("phone_enc").await?,
    );
    Ok(Json(
        json!({"id": id, "email": email, "name": name, "phone": phone}),
    ))
}

/// `DELETE /sessions/current`
pub async fn logout(State(state): State<AppState>, customer: Customer) -> StatusCode {
    state.sessions.close(&customer.session_id);
    StatusCode::NO_CONTENT
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The header `bddkit-api` 0.2.1 pins in the tests of its signer.
    #[test]
    fn a_signature_of_bddkit_api_is_accepted() {
        let header = parse(
            "Hawk id=\"dh37fgj492je\", ts=\"1353832234\", nonce=\"j4h3g2\", \
             hash=\"Yi9LfIIFRtBEPt74PVmbTF/xVAwPn7ub15ePICfgnuY=\", \
             mac=\"xMQacUaeJiezHpLu67V4Zc90BK53KGSS4VNYp2M3E3o=\"",
        )
        .unwrap();
        let (parts, ()) = Request::post("/resource/1?b=1&a=2")
            .header(HOST, "Example.com:8000")
            .header(CONTENT_TYPE, "Text/Plain; charset=utf-8")
            .body(())
            .unwrap()
            .into_parts();
        let key = "werxhqb98rpaxn39848xrunpaw3489ruxnpa98w4rxn";
        let body = b"Thank you for flying Hawk";
        // The vector is from 2012.
        let any_time = Duration::from_secs(u64::from(u32::MAX));
        assert!(signed(key, &header, &parts, body, any_time));
        assert!(!signed(key, &header, &parts, b"Thank you", any_time));
        assert!(!signed(key, &header, &parts, body, SKEW));
    }

    #[test]
    fn a_nonce_stays_taken_while_its_signature_can_pass() {
        let mut nonces = HashMap::new();
        let first = Instant::now();
        assert!(fresh(&mut nonces, "n", first));
        // Signed with a clock a full skew ahead, it passes this long after.
        assert!(!fresh(&mut nonces, "n", first + 2 * SKEW));
        assert!(fresh(
            &mut nonces,
            "n",
            first + 2 * SKEW + Duration::from_secs(1)
        ));
    }

    /// The headers the page's tests expect of its signer, each accepted here.
    #[test]
    fn the_pages_vectors_are_accepted() {
        let file = include_str!("../web/src/shop/hawk-vectors.json");
        let vectors: Vec<Value> = serde_json::from_str(file).unwrap();
        assert!(!vectors.is_empty());
        for v in &vectors {
            let text = |name: &str| v[name].as_str().unwrap();
            let url: axum::http::Uri = text("url").parse().unwrap();
            let body = v["body"].as_str();
            let mut request = Request::builder()
                .method(text("method"))
                .uri(url.path_and_query().unwrap().as_str())
                .header(HOST, url.authority().unwrap().as_str());
            if url.scheme_str() == Some("https") {
                request = request.header(FORWARDED_PROTO, "https");
            }
            if body.is_some() {
                request = request.header(CONTENT_TYPE, "application/json");
            }
            let (parts, ()) = request.body(()).unwrap().into_parts();
            let header = parse(text("header")).unwrap();
            // The times of the vectors are fixed.
            let any_time = Duration::from_secs(u64::from(u32::MAX));
            let body = body.unwrap_or_default().as_bytes();
            let key = text("key");
            assert!(
                signed(key, &header, &parts, body, any_time),
                "{}",
                text("url")
            );
        }
    }
}
