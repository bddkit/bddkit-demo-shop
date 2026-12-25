//! Configuration comes from environment variables only. An empty variable counts
//! as unset, and no error repeats a value: the database URL holds a password.

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;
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

/// What `pii rewrap` needs; `serve` needs it too.
pub struct RewrapConfig {
    pub database_url: String,
    /// Without a trailing slash.
    pub vault_addr: String,
    pub vault_role_id: String,
    pub vault_secret_id: String,
    /// Limit on one call to Postgres or Vault.
    pub upstream_timeout: Duration,
}

impl RewrapConfig {
    pub fn read(env: Env) -> Result<Self, ConfigError> {
        let database_url = database_url(env)?;
        // ponytail: plain HTTP only; add reqwest's `rustls` feature for a TLS Vault.
        let vault_addr = url(env, "VAULT_ADDR", &["http"], "an http:// URL")?
            .trim_end_matches('/')
            .to_owned();
        let vault_role_id = required(env, "VAULT_ROLE_ID")?;
        let vault_secret_id = required(env, "VAULT_SECRET_ID")?;
        let upstream_timeout = positive(
            env,
            "SHOP_UPSTREAM_TIMEOUT_MS",
            "a number of milliseconds above 0",
        )
        .map(|ms| Duration::from_millis(ms.into()))?;
        Ok(Self {
            database_url,
            vault_addr,
            vault_role_id,
            vault_secret_id,
            upstream_timeout,
        })
    }
}

pub struct ServeConfig {
    pub listen: SocketAddr,
    pub database_url: String,
    /// Without a trailing slash.
    pub vault_addr: String,
    pub vault_role_id: String,
    pub vault_secret_id: String,
    /// Limit on one call to Postgres, Vault or the SMTP server.
    pub upstream_timeout: Duration,
    /// `smtp://host:port`, plain text.
    pub smtp_url: String,
    /// How long a confirmation code lives.
    pub code_ttl: Duration,
    /// How many times a confirmation code may be tried.
    pub code_attempts: i32,
    /// How long a started SRP login waits for its proof.
    pub login_ttl: Duration,
    /// How long a session lives.
    pub session_ttl: Duration,
    /// The payment provider, without a trailing slash.
    pub payment_url: String,
    /// Where customers reach the shop, without a trailing slash. A link to the
    /// shop is built from this, never from `Host`.
    pub public_url: String,
    /// How long the payment secrets stay cached.
    pub secret_ttl: Duration,
    /// How long an order waits for its payment.
    pub order_ttl: Duration,
    /// How far the time of a webhook signature may be from the shop's clock.
    pub webhook_tolerance: Duration,
    /// The pause between two passes of the expiry of orders.
    pub expiry_interval: Duration,
    /// The built storefront, with its `index.html`. Unset, the shop has no pages.
    pub web_dir: Option<PathBuf>,
}

impl ServeConfig {
    pub fn read(env: Env) -> Result<Self, ConfigError> {
        let listen = required(env, "SHOP_LISTEN_ADDR")?
            .parse()
            .map_err(|_| ConfigError::Malformed("SHOP_LISTEN_ADDR", "ip:port"))?;
        let RewrapConfig {
            database_url,
            vault_addr,
            vault_role_id,
            vault_secret_id,
            upstream_timeout,
        } = RewrapConfig::read(env)?;
        // ponytail: no TLS and no authentication; add lettre's `rustls` feature for a real relay.
        let smtp_url = url(env, "SMTP_URL", &["smtp"], "an smtp:// URL")?;
        // Credentials would be dropped in silence: nothing here authenticates.
        if Url::parse(&smtp_url)
            .is_ok_and(|url| !url.username().is_empty() || url.password().is_some())
        {
            return Err(ConfigError::Malformed(
                "SMTP_URL",
                "an smtp:// URL without credentials",
            ));
        }
        let code_ttl = seconds(env, "SHOP_CODE_TTL_SECS")?;
        let code_attempts = positive(env, "SHOP_CODE_ATTEMPTS", "a number above 0")?;
        let code_attempts = i32::try_from(code_attempts)
            .map_err(|_| ConfigError::Malformed("SHOP_CODE_ATTEMPTS", "a number above 0"))?;
        let login_ttl = seconds(env, "SHOP_LOGIN_TTL_SECS")?;
        let session_ttl = seconds(env, "SHOP_SESSION_TTL_SECS")?;
        let payment_url = url(env, "SHOP_PAYMENT_URL", &["http"], "an http:// URL")?
            .trim_end_matches('/')
            .to_owned();
        let public_url = url(
            env,
            "SHOP_PUBLIC_URL",
            &["http", "https"],
            "an http:// or https:// URL",
        )?
        .trim_end_matches('/')
        .to_owned();
        let secret_ttl = seconds(env, "SHOP_SECRET_TTL_SECS")?;
        let order_ttl = seconds(env, "SHOP_ORDER_TTL_SECS")?;
        let webhook_tolerance = seconds(env, "SHOP_WEBHOOK_TOLERANCE_SECS")?;
        let expiry_interval = seconds(env, "SHOP_EXPIRY_INTERVAL_SECS")?;
        let web_dir = env("SHOP_WEB_DIR")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from);
        Ok(Self {
            listen,
            database_url,
            vault_addr,
            vault_role_id,
            vault_secret_id,
            upstream_timeout,
            smtp_url,
            code_ttl,
            code_attempts,
            login_ttl,
            session_ttl,
            payment_url,
            public_url,
            secret_ttl,
            order_ttl,
            webhook_tolerance,
            expiry_interval,
            web_dir,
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

fn seconds(env: Env, name: &'static str) -> Result<Duration, ConfigError> {
    positive(env, name, "a number of seconds above 0").map(|secs| Duration::from_secs(secs.into()))
}

fn positive(env: Env, name: &'static str, expected: &'static str) -> Result<u32, ConfigError> {
    required(env, name)?
        .parse()
        .ok()
        .filter(|number| *number > 0)
        .ok_or(ConfigError::Malformed(name, expected))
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

    const GOOD: [(&str, &str); 17] = [
        ("SHOP_LISTEN_ADDR", "127.0.0.1:8080"),
        ("DATABASE_URL", "postgres://shop:hunter2@db/shop"),
        ("VAULT_ADDR", "http://vault:8200/"),
        ("VAULT_ROLE_ID", "role"),
        ("VAULT_SECRET_ID", "secret"),
        ("SHOP_UPSTREAM_TIMEOUT_MS", "1500"),
        ("SMTP_URL", "smtp://mailpit:1025"),
        ("SHOP_CODE_TTL_SECS", "900"),
        ("SHOP_CODE_ATTEMPTS", "5"),
        ("SHOP_LOGIN_TTL_SECS", "60"),
        ("SHOP_SESSION_TTL_SECS", "1800"),
        ("SHOP_PAYMENT_URL", "http://provider:8081/"),
        ("SHOP_PUBLIC_URL", "https://shop.test/"),
        ("SHOP_SECRET_TTL_SECS", "5"),
        ("SHOP_ORDER_TTL_SECS", "900"),
        ("SHOP_WEBHOOK_TOLERANCE_SECS", "300"),
        ("SHOP_EXPIRY_INTERVAL_SECS", "1"),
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
        assert_eq!(config.code_ttl, Duration::from_secs(900));
        assert_eq!(config.code_attempts, 5);
        assert_eq!(config.login_ttl, Duration::from_secs(60));
        assert_eq!(config.session_ttl, Duration::from_secs(1800));
        assert_eq!(config.payment_url, "http://provider:8081");
        assert_eq!(config.public_url, "https://shop.test");
        assert_eq!(config.secret_ttl, Duration::from_secs(5));
        assert_eq!(config.order_ttl, Duration::from_secs(900));
        assert_eq!(config.webhook_tolerance, Duration::from_secs(300));
        assert_eq!(config.expiry_interval, Duration::from_secs(1));
        assert_eq!(config.web_dir, None);
    }

    #[test]
    fn the_folder_of_the_pages_is_optional() {
        for (value, dir) in [("", None), ("/srv/web", Some(PathBuf::from("/srv/web")))] {
            let config = read_with("SHOP_WEB_DIR", Some(value)).ok().unwrap();
            assert_eq!(config.web_dir, dir, "{value:?}");
        }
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
            ("SMTP_URL", "mailpit:1025"),
            ("SMTP_URL", "smtps://mailpit"),
            ("SMTP_URL", "smtp://shop:hunter2@mailpit"),
            ("SMTP_URL", "smtp://:hunter2@mailpit"),
            ("SHOP_CODE_TTL_SECS", "0"),
            ("SHOP_CODE_ATTEMPTS", "0"),
            ("SHOP_CODE_ATTEMPTS", "many"),
            ("SHOP_LOGIN_TTL_SECS", "0"),
            ("SHOP_SESSION_TTL_SECS", "30m"),
            ("SHOP_PAYMENT_URL", "provider:8081"),
            ("SHOP_PUBLIC_URL", "shop.test"),
            ("SHOP_PUBLIC_URL", "ftp://shop.test"),
            ("SHOP_SECRET_TTL_SECS", "0"),
            ("SHOP_ORDER_TTL_SECS", "15m"),
            ("SHOP_WEBHOOK_TOLERANCE_SECS", "0"),
            ("SHOP_EXPIRY_INTERVAL_SECS", "0"),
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
