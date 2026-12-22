//! The client half of Hawk, written from the issue: SHA-256, the payload hash
//! always sent, the 64 hex characters of the SRP key taken as text. It shares
//! nothing with the crate the shop verifies with.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};

/// HMAC-SHA256 of RFC 2104, for a key of at most one block.
fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0_u8; 64];
    block[..key.len()].copy_from_slice(key);
    let inner = Sha256::new()
        .chain_update(block.map(|byte| byte ^ 0x36))
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(block.map(|byte| byte ^ 0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

/// What goes into one signature.
#[derive(Clone)]
pub struct Request {
    pub method: &'static str,
    pub path: &'static str,
    pub host: String,
    pub port: u16,
    pub body: &'static str,
    pub ts: u64,
    pub nonce: String,
}

/// The `Authorization` value, the body typed as `application/json`.
pub fn header(id: &str, key: &str, request: &Request) -> String {
    let Request {
        method,
        path,
        host,
        port,
        body,
        ts,
        nonce,
    } = request;
    let payload = format!("hawk.1.payload\napplication/json\n{body}\n");
    let hash = STANDARD.encode(Sha256::digest(payload));
    let signed =
        format!("hawk.1.header\n{ts}\n{nonce}\n{method}\n{path}\n{host}\n{port}\n{hash}\n\n");
    let mac = STANDARD.encode(hmac(key.as_bytes(), signed.as_bytes()));
    format!(r#"Hawk id="{id}", ts="{ts}", nonce="{nonce}", hash="{hash}", mac="{mac}""#)
}
