//! Configuration comes from environment variables only. An empty variable counts
//! as unset, and no error repeats a value: the database URL holds a password.

use std::fmt;
use std::net::SocketAddr;
use std::time::Duration;

use reqwest::Url;
use sea_orm::sqlx::postgres::PgConnectOptions;

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Missing(&'static str),
    Malformed(&'static str, &'static str),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "{name} is not set"),
            Self::Malformed(name, expected) => {
                write!(f, "{name} is malformed: expected {expected}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// Reads one variable, `std::env::var(name).ok()` outside tests.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

pub struct ServeConfig {
    pub listen: SocketAddr,
    pub database_url: String,
    /// Without a trailing slash.
    pub vault_addr: String,
    pub vault_role_id: String,
    pub vault_secret_id: String,
    /// Limit on one call to Postgres or Vault.
    pub upstream_timeout: Duration,
}

impl ServeConfig {
    pub fn read(env: Env) -> Result<Self, ConfigError> {
        let listen = required(env, "SHOP_LISTEN_ADDR")?
            .parse()
            .map_err(|_| ConfigError::Malformed("SHOP_LISTEN_ADDR", "ip:port"))?;
        let database_url = database_url(env)?;
        // ponytail: plain HTTP only; add reqwest's `rustls` feature for a TLS Vault.
        let vault_addr = url(env, "VAULT_ADDR", &["http"], "an http:// URL")?
            .trim_end_matches('/')
            .to_owned();
        let vault_role_id = required(env, "VAULT_ROLE_ID")?;
        let vault_secret_id = required(env, "VAULT_SECRET_ID")?;
        let upstream_timeout = required(env, "SHOP_UPSTREAM_TIMEOUT_MS")?
            .parse()
            .ok()
            .filter(|ms| *ms > 0)
            .map(Duration::from_millis)
            .ok_or(ConfigError::Malformed(
                "SHOP_UPSTREAM_TIMEOUT_MS",
                "a number of milliseconds above 0",
            ))?;
        Ok(Self {
            listen,
            database_url,
            vault_addr,
            vault_role_id,
            vault_secret_id,
            upstream_timeout,
        })
    }
}

/// The only variable `migrate` needs.
pub fn database_url(env: Env) -> Result<String, ConfigError> {
    const EXPECTED: &str = "a postgres:// URL";
    let value = url(env, "DATABASE_URL", &["postgres", "postgresql"], EXPECTED)?;
    // The driver reads more than the scheme: query parameters, percent-encoding.
    if value.parse::<PgConnectOptions>().is_err() {
        return Err(ConfigError::Malformed("DATABASE_URL", EXPECTED));
    }
    Ok(value)
}

fn required(env: Env, name: &'static str) -> Result<String, ConfigError> {
    env(name)
        .filter(|value| !value.is_empty())
        .ok_or(ConfigError::Missing(name))
}

fn url(
    env: Env,
    name: &'static str,
    schemes: &[&str],
    expected: &'static str,
) -> Result<String, ConfigError> {
    let value = required(env, name)?;
    match Url::parse(&value) {
        Ok(url) if schemes.contains(&url.scheme()) && url.has_host() => Ok(value),
        _ => Err(ConfigError::Malformed(name, expected)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: [(&str, &str); 6] = [
        ("SHOP_LISTEN_ADDR", "127.0.0.1:8080"),
        ("DATABASE_URL", "postgres://shop:hunter2@db/shop"),
        ("VAULT_ADDR", "http://vault:8200/"),
        ("VAULT_ROLE_ID", "role"),
        ("VAULT_SECRET_ID", "secret"),
        ("SHOP_UPSTREAM_TIMEOUT_MS", "1500"),
    ];

    fn read_with(name: &str, value: Option<&str>) -> Result<ServeConfig, ConfigError> {
        ServeConfig::read(&|key| {
            if key == name {
                return value.map(str::to_owned);
            }
            GOOD.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| (*v).to_owned())
        })
    }

    #[test]
    fn reads_a_complete_environment() {
        let config = read_with("", None).ok().unwrap();
        assert_eq!(config.vault_addr, "http://vault:8200");
        assert_eq!(config.upstream_timeout, Duration::from_millis(1500));
    }

    #[test]
    fn a_missing_or_empty_variable_is_named() {
        for (name, _) in GOOD {
            for value in [None, Some("")] {
                let error = read_with(name, value).err();
                assert_eq!(error, Some(ConfigError::Missing(name)));
            }
        }
    }

    #[test]
    fn a_malformed_variable_is_named_without_its_value() {
        let cases = [
            ("SHOP_LISTEN_ADDR", "8080"),
            ("DATABASE_URL", "mysql://shop:hunter2@db/shop"),
            ("DATABASE_URL", "shop:hunter2@db"),
            ("DATABASE_URL", "postgres://shop:p@db/shop?sslmode=hunter2"),
            ("DATABASE_URL", "postgres://shop:p@db/shop?port=hunter2"),
            ("DATABASE_URL", "postgres://shop:hunter2%FF@db/shop"),
            ("VAULT_ADDR", "vault:8200"),
            ("VAULT_ADDR", "https://vault:8200"),
            ("SHOP_UPSTREAM_TIMEOUT_MS", "0"),
            ("SHOP_UPSTREAM_TIMEOUT_MS", "2s"),
        ];
        for (name, value) in cases {
            let error = read_with(name, Some(value)).err().unwrap().to_string();
            assert!(
                error.starts_with(&format!("{name} is malformed")),
                "{error}"
            );
            assert!(!error.contains("hunter2"), "{error}");
        }
    }
}
