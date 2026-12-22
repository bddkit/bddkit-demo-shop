//! `shop pii rewrap`: moves the stored ciphertexts to the latest version of
//! the key of personal data. Vault does it, so no plaintext is seen here.

use std::error::Error;
use std::time::Duration;

use sea_orm::{ConnectOptions, ConnectionTrait, Database, DbErr, QueryResult};
use uuid::Uuid;

use crate::config::RewrapConfig;
use crate::statement;
use crate::vault::Vault;

/// Rows read at once.
const BATCH: i64 = 100;

/// The number of rows updated. A row that changed since it was read is left
/// as it is, for the next run.
pub async fn rewrap(config: &RewrapConfig) -> Result<u64, Box<dyn Error>> {
    let limit = config.upstream_timeout;
    let mut options = ConnectOptions::new(config.database_url.clone());
    options.acquire_timeout(limit);
    let db = within(limit, Database::connect(options)).await?;
    let vault = Vault::new(
        &config.vault_addr,
        &config.vault_role_id,
        &config.vault_secret_id,
        limit,
    )?;
    let latest = vault.key_version().await?;
    let mut updated = 0;
    // Below every id of the shop. Paged by id, so a skipped row is not read again.
    let mut after = Uuid::nil().to_string();
    loop {
        let read = db.query_all_raw(statement(
            "SELECT id::text AS id, email_enc, name_enc, phone_enc, srp_verifier_enc
             FROM customers WHERE id > $1::uuid ORDER BY id LIMIT $2",
            vec![after.clone().into(), BATCH.into()],
        ));
        let rows = within(limit, read).await?;
        let Some(last) = rows.last() else {
            return Ok(updated);
        };
        after = last.try_get("", "id")?;
        for row in &rows {
            let (id, old) = ciphertexts(row)?;
            let mut older = false;
            for value in &old {
                older |= version(value)
                    .ok_or_else(|| format!("customer {id}: a stored value is no ciphertext"))?
                    < latest;
            }
            if !older {
                continue;
            }
            let mut values = vec![id.clone().into()];
            for value in &old {
                let new = vault.rewrap(&id, value).await;
                values.push(
                    new.map_err(|error| format!("customer {id}: {error}"))?
                        .into(),
                );
            }
            values.extend(old.map(Into::into));
            let write = db.execute_raw(statement(
                "UPDATE customers
                 SET email_enc = $2, name_enc = $3, phone_enc = $4, srp_verifier_enc = $5
                 WHERE id = $1::uuid AND email_enc = $6 AND name_enc = $7
                   AND phone_enc = $8 AND srp_verifier_enc = $9",
                values,
            ));
            if within(limit, write).await?.rows_affected() == 0 {
                eprintln!("customer {id}: changed since it was read; run again");
            } else {
                updated += 1;
            }
        }
    }
}

/// The id of a row and its ciphertexts, in the order of the `SELECT`.
fn ciphertexts(row: &QueryResult) -> Result<(String, [String; 4]), DbErr> {
    Ok((
        row.try_get("", "id")?,
        [
            row.try_get("", "email_enc")?,
            row.try_get("", "name_enc")?,
            row.try_get("", "phone_enc")?,
            row.try_get("", "srp_verifier_enc")?,
        ],
    ))
}

/// The key version of `vault:v<N>:…`.
fn version(ciphertext: &str) -> Option<u64> {
    let (version, _) = ciphertext.strip_prefix("vault:v")?.split_once(':')?;
    version.parse().ok()
}

/// One call to Postgres, within the upstream timeout.
async fn within<T>(
    limit: Duration,
    call: impl Future<Output = Result<T, DbErr>>,
) -> Result<T, Box<dyn Error>> {
    Ok(tokio::time::timeout(limit, call)
        .await
        .map_err(|_| "postgres: timed out")??)
}
