use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // An item goes with its variant: a variant that leaves the seed is not
        // for sale, and the load of the seed must not be blocked by a cart.
        manager
            .get_connection()
            .execute_unprepared(
                "CREATE TABLE carts (
                     id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
                     customer_id uuid UNIQUE REFERENCES customers ON DELETE CASCADE,
                     token_hash text UNIQUE,
                     created_at timestamptz NOT NULL DEFAULT now(),
                     CHECK (num_nonnulls(customer_id, token_hash) = 1)
                 );
                 CREATE TABLE cart_items (
                     cart_id uuid REFERENCES carts ON DELETE CASCADE,
                     sku text REFERENCES product_variants ON DELETE CASCADE,
                     quantity integer NOT NULL CHECK (quantity BETWEEN 1 AND 10),
                     PRIMARY KEY (cart_id, sku)
                 );
                 CREATE INDEX cart_items_sku ON cart_items (sku);",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP TABLE cart_items, carts;")
            .await?;
        Ok(())
    }
}
