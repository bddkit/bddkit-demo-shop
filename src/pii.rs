//! `shop pii rewrap`: moves the stored ciphertexts, of customers and of the
//! addresses of orders, to the latest version of the key of personal data.
//! Vault does it, so no plaintext is seen here.

use std::error::Error;
use std::time::Duration;

use sea_orm::{ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbErr};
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
    for table in TABLES {
        updated += table.rewrap(&db, &vault, latest, limit).await?;
    }
    Ok(updated)
}

/// A table that holds ciphertexts of personal data.
struct Table {
    name: &'static str,
    /// What a row is called in an error.
    row: &'static str,
    /// The column with the customer id, the context of the row's ciphertexts.
    customer: &'static str,
    columns: &'static [&'static str],
}

const TABLES: [Table; 2] = [
    Table {
        name: "customers",
        row: "customer",
        customer: "id",
        columns: &["email_enc", "name_enc", "phone_enc", "srp_verifier_enc"],
    },
    Table {
        name: "orders",
        row: "order",
        customer: "customer_id",
        columns: &["address_enc"],
    },
];

impl Table {
    async fn rewrap(
        &self,
        db: &DatabaseConnection,
        vault: &Vault,
        latest: u64,
        limit: Duration,
    ) -> Result<u64, Box<dyn Error>> {
        let Self {
            name,
            row: what,
            customer,
            columns,
        } = self;
        let select = format!(
            "SELECT id::text AS id, {customer}::text AS customer, {} FROM {name}
             WHERE id > $1::uuid ORDER BY {name}.id LIMIT $2",
            columns.join(", ")
        );
        // `$1` is the id, then the new values, then the old ones.
        let sets: Vec<String> = (2..)
            .zip(*columns)
            .map(|(n, column)| format!("{column} = ${n}"))
            .collect();
        let same: Vec<String> = (columns.len() + 2..)
            .zip(*columns)
            .map(|(n, column)| format!("{column} = ${n}"))
            .collect();
        let update = format!(
            "UPDATE {name} SET {} WHERE id = $1::uuid AND {}",
            sets.join(", "),
            same.join(" AND ")
        );
        let mut updated = 0;
        // Below every id of the shop. Paged by id, so a skipped row is not read
        // again.
        let mut after = Uuid::nil().to_string();
        loop {
            let read =
                db.query_all_raw(statement(&select, vec![after.clone().into(), BATCH.into()]));
            let rows = within(limit, read).await?;
            let Some(last) = rows.last() else {
                return Ok(updated);
            };
            after = last.try_get("", "id")?;
            for row in &rows {
                let id: String = row.try_get("", "id")?;
                let context: String = row.try_get("", "customer")?;
                let old = columns
                    .iter()
                    .map(|column| row.try_get("", column))
                    .collect::<Result<Vec<String>, DbErr>>()?;
                let mut older = false;
                for value in &old {
                    older |= version(value)
                        .ok_or_else(|| format!("{what} {id}: a stored value is no ciphertext"))?
                        < latest;
                }
                if !older {
                    continue;
                }
                let mut values = vec![id.clone().into()];
                for value in &old {
                    let new = vault.rewrap(&context, value).await;
                    values.push(new.map_err(|error| format!("{what} {id}: {error}"))?.into());
                }
                values.extend(old.into_iter().map(Into::into));
                let write = db.execute_raw(statement(&update, values));
                if within(limit, write).await?.rows_affected() == 0 {
                    eprintln!("{what} {id}: changed since it was read; run again");
                } else {
                    updated += 1;
                }
            }
        }
    }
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
