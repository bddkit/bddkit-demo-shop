//! SRP-6a login: the 4096-bit group of RFC 5054, SHA-256. The password never
//! reaches the shop, and each side proves to the other that it knows the key.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Sha256;
use srp::groups::G4096;
use srp::{Group, ServerG4096};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tokio::time::Instant;

use crate::customers::{body, invalid};
use crate::error::ApiError;
use crate::{AppState, column, hex};

/// Bytes of `N`, the most a number of the group takes.
const GROUP_BYTES: usize = 512;
/// Bytes of a SHA-256 proof.
const PROOF_BYTES: usize = 32;

/// A started login, waiting for the client's proof.
struct Pending {
    customer_id: String,
    identity: String,
    salt: Vec<u8>,
    verifier: Vec<u8>,
    b: [u8; 48],
    confirmed: bool,
    until: Instant,
}

/// The started logins of this process, by `login_id`.
#[derive(Default)]
pub struct Logins(Mutex<HashMap<String, Pending>>);

impl Logins {
    fn put(&self, id: String, login: Pending) {
        let mut logins = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // ponytail: a sweep of all per new login; an expiry queue if logins
        // that were started and left ever number in the hundred thousands.
        let now = Instant::now();
        logins.retain(|_, login| login.until > now);
        logins.insert(id, login);
    }

    /// Removes the login: a `login_id` works once, whatever comes of it.
    fn take(&self, id: &str) -> Option<Pending> {
        let mut logins = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        logins
            .remove(id)
            .filter(|login| login.until > Instant::now())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Start {
    email: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finish {
    login_id: String,
    a: String,
    m1: String,
}

fn invalid_credentials() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "invalid_credentials",
        "the address or the password is wrong",
    )
}

pub async fn start(
    State(state): State<AppState>,
    json: Result<Json<Start>, JsonRejection>,
) -> Result<Json<Value>, ApiError> {
    let asked = body(json)?;
    let index = state.vault.email_index(&asked.email).await?;
    let row = state
        .one(
            "SELECT id::text AS id, srp_salt, srp_verifier_enc, status FROM customers
             WHERE email_hmac = $1",
            vec![index.into()],
        )
        .await?;
    let Some(row) = row else {
        return Err(invalid_credentials());
    };
    let id: String = column(&row, "id")?;
    let salt: String = column(&row, "srp_salt")?;
    let confirmed = column::<String>(&row, "status")? == "confirmed";
    let encrypted: String = column(&row, "srp_verifier_enc")?;
    let verifier = state.vault.decrypt(&id, &encrypted).await?;
    // Registration checked both.
    let (Some(salt_bytes), Some(verifier)) = (hex_bytes(&salt, 128), hex_bytes(&verifier, 1024))
    else {
        eprintln!("srp: customer {id}: the stored salt or verifier cannot be read");
        return Err(ApiError::internal());
    };
    // ponytail: about 3 ms here and 8 ms in `finish` on an async worker, in a
    // release build; `spawn_blocking` if the rate of logins ever matters.
    let b: [u8; 48] = rand::random();
    let b_pub = server_public(&b, &verifier);
    let login_id = hex(&rand::random::<[u8; 16]>());
    state.logins.put(
        login_id.clone(),
        Pending {
            customer_id: id,
            // The client lowers the address the same way.
            identity: asked.email.to_lowercase(),
            salt: salt_bytes,
            verifier,
            b,
            confirmed,
            until: Instant::now() + state.login_ttl,
        },
    );
    Ok(Json(
        json!({"login_id": login_id, "salt": salt, "b": hex(&b_pub)}),
    ))
}

pub async fn finish(
    State(state): State<AppState>,
    json: Result<Json<Finish>, JsonRejection>,
) -> Result<Json<Value>, ApiError> {
    let sent = body(json)?;
    let (Some(a_pub), Some(m1)) = (
        hex_bytes(&sent.a, 2 * GROUP_BYTES),
        hex_bytes(&sent.m1, 2 * PROOF_BYTES),
    ) else {
        return Err(invalid("a and m1 are hex numbers"));
    };
    let Some(login) = state.logins.take(&sent.login_id) else {
        return Err(invalid_credentials());
    };
    let (m2, key) = prove(
        &login.identity,
        &login.salt,
        &login.b,
        &login.verifier,
        &a_pub,
        &m1,
    )
    .ok_or_else(invalid_credentials)?;
    // Only now: who does not know the password does not learn whether the
    // address is confirmed.
    if !login.confirmed {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "email_not_confirmed",
            "the address is not confirmed",
        ));
    }
    let now = OffsetDateTime::now_utc();
    let expires = (now - time::Duration::nanoseconds(now.nanosecond().into())) + state.session_ttl;
    let expires_at = expires.format(&Rfc3339).map_err(|error| {
        eprintln!("srp: the end of a session cannot be written: {error}");
        ApiError::internal()
    })?;
    let session_id = state
        .sessions
        .open(login.customer_id, hex(&key), state.session_ttl);
    Ok(Json(json!({
        "m2": hex(&m2),
        "session_id": session_id,
        "expires_at": expires_at,
    })))
}

/// Bytes of the number written as hex. A client may drop the leading zero, so
/// an odd number of digits is read too.
pub(crate) fn hex_bytes(text: &str, max_digits: usize) -> Option<Vec<u8>> {
    if !(1..=max_digits).contains(&text.len()) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let text = format!("{}{text}", if text.len() % 2 == 1 { "0" } else { "" });
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

fn trimmed(bytes: &[u8]) -> &[u8] {
    let zeros = bytes.iter().take_while(|byte| **byte == 0).count();
    &bytes[zeros..]
}

/// A verifier that is 0 modulo `N` would let anybody log in. Below 4096 bits
/// those are 0 and `N` itself.
pub(crate) fn usable_verifier(verifier: &[u8]) -> bool {
    let modulus = G4096::generator().params().modulus().to_be_bytes();
    let verifier = trimmed(verifier);
    !verifier.is_empty() && verifier != &modulus[..]
}

/// `B = k*v + g^b`, without leading zeros.
fn server_public(b: &[u8], verifier: &[u8]) -> Vec<u8> {
    ServerG4096::<Sha256>::new().compute_public_ephemeral(b, verifier)
}

/// `M2` and the session key `K`, if `M1` shows that the client knows the
/// password.
fn prove(
    identity: &str,
    salt: &[u8],
    b: &[u8],
    verifier: &[u8],
    a_pub: &[u8],
    m1: &[u8],
) -> Option<(Vec<u8>, Vec<u8>)> {
    // The crate hashes A as given, the protocol without leading zeros, and it
    // panics on an A longer than N.
    let a_pub = trimmed(a_pub);
    if a_pub.len() > GROUP_BYTES {
        return None;
    }
    // M1 is compared as all its bytes.
    let mut proof = [0; PROOF_BYTES];
    proof[PROOF_BYTES.checked_sub(m1.len())?..].copy_from_slice(m1);
    let server = ServerG4096::<Sha256>::new()
        .process_reply(identity.as_bytes(), salt, b, verifier, a_pub)
        .ok()?;
    // Not `server.key()`, which is `S`: `K` is its hash.
    let key = server.verify_client(&proof).ok()?;
    Some((server.proof().to_vec(), key.to_vec()))
}

#[cfg(test)]
#[path = "../tests/common/srp_client.rs"]
mod client;

#[cfg(test)]
mod tests {
    use num_bigint::BigUint;
    use sha2::{Digest, Sha256};

    use super::*;

    const IDENTITY: &str = "ada@example.com";
    const PASSWORD: &str = "correct horse";

    /// 32 bytes that depend on nothing but the label and the counter.
    fn seeded(label: &str, counter: u32) -> Vec<u8> {
        Sha256::digest(format!("{label} {counter}")).to_vec()
    }

    /// A number as a client may write it: no leading zeros, maybe odd digits.
    fn wire(bytes: &[u8]) -> Vec<u8> {
        let text = format!("{:x}", BigUint::from_bytes_be(bytes));
        hex_bytes(&text, 1024).unwrap()
    }

    struct Exchange {
        salt: Vec<u8>,
        b: Vec<u8>,
        verifier: Vec<u8>,
        b_pub: Vec<u8>,
        proof: client::Proof,
    }

    fn exchange(counter: u32) -> Exchange {
        let salt = seeded("salt", counter);
        let b = [seeded("b", counter), seeded("more b", counter)].concat();
        let verifier = client::verifier(IDENTITY, PASSWORD, &salt).to_bytes_be();
        let b_pub = server_public(&b, &verifier);
        let a = seeded("a", counter);
        let proof = client::prove(IDENTITY, PASSWORD, &salt, &a, &b_pub);
        Exchange {
            salt,
            b,
            verifier,
            b_pub,
            proof,
        }
    }

    fn prove_with(e: &Exchange, a_pub: &[u8], m1: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
        prove(IDENTITY, &e.salt, &e.b, &e.verifier, a_pub, m1)
    }

    /// Hundreds of logins, until every value of the exchange has started with
    /// a zero byte at least once: about one in 256 does. The inputs come from a
    /// counter, so each run checks the same logins.
    #[test]
    fn logins_agree_also_on_values_with_a_leading_zero_byte() {
        let names = ["v", "A", "B", "S", "K", "M1", "M2"];
        let mut short = [0_u32; 7];
        let mut logins = 0;
        while logins < 300 || short.contains(&0) {
            assert!(logins < 4000, "not covered: {names:?} {short:?}");
            let e = exchange(logins);
            let p = &e.proof;
            let proved = prove_with(&e, &wire(&p.a_pub.to_bytes_be()), &wire(&p.m1));
            let expected = (p.m2.to_vec(), p.key.to_vec());
            assert_eq!(proved, Some(expected), "login {logins}");
            let found = [
                e.verifier.len() < 512,
                p.a_pub.to_bytes_be().len() < 512,
                e.b_pub.len() < 512,
                p.s.to_bytes_be().len() < 512,
                p.key[0] == 0,
                p.m1[0] == 0,
                p.m2[0] == 0,
            ];
            for (count, found) in short.iter_mut().zip(found) {
                *count += u32::from(found);
            }
            logins += 1;
        }
        println!("{logins} logins, leading zero byte in {names:?}: {short:?}");
    }

    #[test]
    fn a_wrong_proof_and_a_hostile_a_are_refused() {
        let e = exchange(0);
        let a_pub = e.proof.a_pub.to_bytes_be();
        let m1 = e.proof.m1;
        // Zeros in front of A change nothing: the shop drops them.
        let padded = [vec![0; 8], a_pub.clone()].concat();
        assert!(prove_with(&e, &padded, &m1).is_some());

        let mut wrong = m1;
        wrong[31] ^= 1;
        assert_eq!(prove_with(&e, &a_pub, &wrong), None);
        assert_eq!(prove_with(&e, &a_pub, &[0, 1]), None);
        assert_eq!(prove_with(&e, &a_pub, &[1; 33]), None);

        let n = client::n().to_bytes_be();
        for a_pub in [vec![], vec![0], vec![0; 512], n, vec![1; 513]] {
            assert_eq!(prove_with(&e, &a_pub, &m1), None, "{} bytes", a_pub.len());
        }
    }

    #[test]
    fn a_verifier_that_is_zero_modulo_n_is_not_usable() {
        let n = client::n();
        assert!(!usable_verifier(&[]));
        assert!(!usable_verifier(&[0, 0]));
        assert!(!usable_verifier(&n.to_bytes_be()));
        assert!(!usable_verifier(&[vec![0], n.to_bytes_be()].concat()));
        assert!(usable_verifier(&[1]));
        assert!(usable_verifier(&(&n - 1_u8).to_bytes_be()));
    }

    #[test]
    fn hex_of_any_length_of_digits_is_read() {
        assert_eq!(hex_bytes("abc", 4), Some(vec![0x0a, 0xbc]));
        assert_eq!(hex_bytes("00Ff", 4), Some(vec![0x00, 0xff]));
        for bad in ["", "xy", "+1", "12345", "é1"] {
            assert_eq!(hex_bytes(bad, 4), None, "{bad}");
        }
    }

    /// The vectors the page's tests use. This holds them to what the shop
    /// computes.
    #[test]
    fn the_pages_vectors_are_the_shops() {
        let file = include_str!("../web/src/shop/srp-vectors.json");
        let vectors: Vec<serde_json::Value> = serde_json::from_str(file).unwrap();
        let mut short = Vec::new();
        for v in &vectors {
            let text = |name: &str| v[name].as_str().unwrap();
            let bytes = |name: &str| hex_bytes(text(name), 1024).unwrap();
            let identity = text("email").to_lowercase();
            let (salt, b) = (bytes("salt"), bytes("b"));
            let (a_pub, m1) = (bytes("A"), bytes("M1"));
            let verifier = client::verifier(&identity, text("password"), &salt).to_bytes_be();
            assert_eq!(verifier, bytes("v"));
            let b_pub = server_public(&b, &verifier);
            assert_eq!(b_pub, bytes("B"));
            let proof = client::prove(&identity, text("password"), &salt, &bytes("a"), &b_pub);
            assert_eq!(proof.a_pub.to_bytes_be(), a_pub);
            let proved = prove(&identity, &salt, &b, &verifier, &a_pub, &m1);
            assert_eq!(proved, Some((bytes("M2"), bytes("K"))), "{identity}");
            let found = [
                ("salt", salt[0] == 0),
                ("v", verifier.len() < GROUP_BYTES),
                ("A", a_pub.len() < GROUP_BYTES),
                ("B", b_pub.len() < GROUP_BYTES),
                ("S", proof.s.to_bytes_be().len() < GROUP_BYTES),
                ("K", proof.key[0] == 0),
                ("M1", proof.m1[0] == 0),
                ("M2", proof.m2[0] == 0),
            ];
            short.extend(
                found
                    .iter()
                    .filter(|(_, zero)| *zero)
                    .map(|(name, _)| *name),
            );
        }
        for name in ["salt", "v", "A", "B", "S", "K", "M1", "M2"] {
            assert!(short.contains(&name), "no leading zero byte in {name}");
        }
    }
}
