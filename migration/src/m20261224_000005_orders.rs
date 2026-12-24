use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // An item is a copy, with no foreign key to the catalog: an order keeps
        // what was bought after the variant has left the seed.
        manager
            .get_connection()
            .execute_unprepared(
                "CREATE TABLE orders (
                     id uuid PRIMARY KEY,
                     customer_id uuid NOT NULL REFERENCES customers ON DELETE CASCADE,
                     status text NOT NULL
                         CHECK (status IN ('awaiting_payment', 'paid', 'cancelled', 'expired')),
                     address_enc text NOT NULL,
                     items_cents bigint NOT NULL,
                     delivery_cents bigint NOT NULL,
                     total_cents bigint NOT NULL,
                     vat_cents bigint NOT NULL,
                     currency text NOT NULL,
                     payment_id text NOT NULL UNIQUE,
                     payment_url text NOT NULL,
                     last_decline_at timestamptz,
                     expires_at timestamptz NOT NULL,
                     created_at timestamptz NOT NULL DEFAULT now(),
                     paid_at timestamptz
                 );
                 CREATE INDEX orders_customer ON orders (customer_id, created_at);
                 CREATE TABLE order_items (
                     order_id uuid REFERENCES orders ON DELETE CASCADE,
                     sku text NOT NULL,
                     name text NOT NULL,
                     price_cents bigint NOT NULL,
                     quantity integer NOT NULL CHECK (quantity > 0),
                     PRIMARY KEY (order_id, sku)
                 );",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP TABLE order_items, orders;")
            .await?;
        Ok(())
    }
}
