//! The client half of SRP-6a, written from the parameter table of the issue
//! with plain big integers. It shares nothing with the crate the shop uses.

use num_bigint::BigUint;
use sha2::{Digest, Sha256};

/// The 4096-bit group of RFC 5054, appendix A. Its generator is 5.
const N_HEX: &str = "\
FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74020BBEA63B139B22514A08798E3404DD\
EF9519B3CD3A431B302B0A6DF25F14374FE1356D6D51C245E485B576625E7EC6F44C42E9A637ED6B0BFF5CB6F406B7ED\
EE386BFB5A899FA5AE9F24117C4B1FE649286651ECE45B3DC2007CB8A163BF0598DA48361C55D39A69163FA8FD24CF5F\
83655D23DCA3AD961C62F356208552BB9ED529077096966D670C354E4ABC9804F1746C08CA18217C32905E462E36CE3B\
E39E772C180E86039B2783A2EC07A28FB5C55DF06F4C52C9DE2BCBF6955817183995497CEA956AE515D2261898FA0510\
15728E5A8AAAC42DAD33170D04507A33A85521ABDF1CBA64ECFB850458DBEF0A8AEA71575D060C7DB3970F85A6E1E4C7\
ABF5AE8CDB0933D71E8C94E04A25619DCEE3D2261AD2EE6BF12FFA06D98A0864D87602733EC86A64521F2B18177B200C\
BBE117577A615D6C770988C0BAD946E208E24FA074E5AB3143DB5BFCE0FD108E4B82D120A92108011A723C12A787E6D7\
88719A10BDBA5B2699C327186AF4E23C1A946834B6150BDA2583E9CA2AD44CE8DBBBC2DB04DE8EF92E8EFC141FBECAA6\
287C59474E6BC05D99B2964FA090C3A2233BA186515BE7ED1F612970CEE2D7AFB81BDD762170481CD0069127D5B05AA9\
93B4EA988D8FDDC186FFB7DC90A6C08F4DF435C934063199FFFFFFFFFFFFFFFF";

fn h(parts: &[&[u8]]) -> [u8; 32] {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part);
    }
    hash.finalize().into()
}

fn int(bytes: &[u8]) -> BigUint {
    BigUint::from_bytes_be(bytes)
}

pub fn n() -> BigUint {
    BigUint::parse_bytes(N_HEX.as_bytes(), 16).unwrap()
}

fn g() -> BigUint {
    BigUint::from(5_u8)
}

fn pad(value: &BigUint) -> Vec<u8> {
    let bytes = value.to_bytes_be();
    let mut out = vec![0; 512 - bytes.len()];
    out.extend(bytes);
    out
}

fn x(identity: &str, password: &str, salt: &[u8]) -> BigUint {
    let inner = h(&[identity.as_bytes(), b":", password.as_bytes()]);
    int(&h(&[salt, &inner]))
}

pub fn verifier(identity: &str, password: &str, salt: &[u8]) -> BigUint {
    g().modpow(&x(identity, password, salt), &n())
}

pub struct Proof {
    pub a_pub: BigUint,
    pub s: BigUint,
    pub key: [u8; 32],
    pub m1: [u8; 32],
    pub m2: [u8; 32],
}

/// What the client computes from its private `a` and the server's `B`.
pub fn prove(identity: &str, password: &str, salt: &[u8], a: &[u8], b_pub: &[u8]) -> Proof {
    let (n, g, a, b_pub) = (n(), g(), int(a), int(b_pub));
    let a_pub = g.modpow(&a, &n);
    let x = x(identity, password, salt);
    let u = int(&h(&[&pad(&a_pub), &pad(&b_pub)]));
    let k = int(&h(&[&pad(&n), &pad(&g)]));
    let kgx = k * g.modpow(&x, &n) % &n;
    let s = ((&b_pub + &n - kgx) % &n).modpow(&(a + u * x), &n);
    let key = h(&[&s.to_bytes_be()]);
    let mut group = h(&[&pad(&n)]);
    for (left, right) in group.iter_mut().zip(h(&[&pad(&g)])) {
        *left ^= right;
    }
    let m1 = h(&[
        &group,
        &h(&[identity.as_bytes()]),
        salt,
        &a_pub.to_bytes_be(),
        &b_pub.to_bytes_be(),
        &key,
    ]);
    let m2 = h(&[&a_pub.to_bytes_be(), &m1, &key]);
    Proof {
        a_pub,
        s,
        key,
        m1,
        m2,
    }
}
