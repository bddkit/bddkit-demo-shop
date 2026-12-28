//! Configuration comes from environment variables only; an empty one is unset.

use std::net::SocketAddr;
use std::process::ExitCode;
use std::time::Duration;

use payment_provider::{Config, app};

#[tokio::main]
async fn main() -> ExitCode {
    match serve().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("payment-provider: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let listen: SocketAddr = required("PAYMENT_LISTEN_ADDR")?
        .parse()
        .map_err(|_| "PAYMENT_LISTEN_ADDR is malformed: expected ip:port")?;
    let delay = required("PAYMENT_RESULT_DELAY_MS")?
        .parse()
        .map_err(|_| "PAYMENT_RESULT_DELAY_MS is malformed: expected milliseconds")?;
    let app = app(Config {
        public_url: required("PAYMENT_PUBLIC_URL")?,
        merchant_name: required("PAYMENT_MERCHANT_NAME")?,
        webhook_url: required("PAYMENT_WEBHOOK_URL")?,
        result_delay: Duration::from_millis(delay),
        vault_addr: required("VAULT_ADDR")?,
        vault_role_id: required("VAULT_ROLE_ID")?,
        vault_secret_id: required("VAULT_SECRET_ID")?,
    })?;
    let listener = tokio::net::TcpListener::bind(listen).await?;
    println!("listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}

fn required(name: &str) -> Result<String, String> {
    std::env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("{name} is not set"))
}
