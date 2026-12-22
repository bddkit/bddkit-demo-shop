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
                "CREATE TABLE categories (
                     slug text PRIMARY KEY,
                     name text NOT NULL
                 );
                 CREATE TABLE products (
                     slug text PRIMARY KEY,
                     category text NOT NULL REFERENCES categories,
                     name text NOT NULL,
                     description text NOT NULL,
                     price_cents bigint NOT NULL CHECK (price_cents >= 0),
                     currency text NOT NULL,
                     attributes jsonb NOT NULL
                 );
                 CREATE TABLE product_variants (
                     sku text PRIMARY KEY,
                     product text NOT NULL REFERENCES products,
                     attributes jsonb NOT NULL,
                     stock integer NOT NULL CHECK (stock >= 0)
                 );
                 CREATE INDEX product_variants_product ON product_variants (product);",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP TABLE product_variants, products, categories;")
            .await?;
        Ok(())
    }
}
