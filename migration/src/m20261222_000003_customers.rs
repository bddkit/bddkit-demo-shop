use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "CREATE TABLE customers (
                     id uuid PRIMARY KEY,
                     email_hmac text NOT NULL UNIQUE,
                     email_enc text NOT NULL,
                     name_enc text NOT NULL,
                     phone_enc text NOT NULL,
                     srp_salt text NOT NULL,
                     srp_verifier_enc text NOT NULL,
                     status text NOT NULL CHECK (status IN ('pending', 'confirmed')),
                     created_at timestamptz NOT NULL DEFAULT now(),
                     confirmed_at timestamptz
                 );
                 CREATE TABLE email_confirmations (
                     customer_id uuid PRIMARY KEY REFERENCES customers ON DELETE CASCADE,
                     code_hmac text NOT NULL,
                     expires_at timestamptz NOT NULL,
                     attempts_left integer NOT NULL CHECK (attempts_left >= 0)
                 );",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP TABLE email_confirmations, customers;")
            .await?;
        Ok(())
    }
}
