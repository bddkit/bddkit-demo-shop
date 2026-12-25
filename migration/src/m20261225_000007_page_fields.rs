use sea_orm_migration::prelude::*;
use sea_orm_migration::sea_orm::ConnectionTrait;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // The defaults are for rows that exist: an old order links to no product.
        manager
            .get_connection()
            .execute_unprepared(
                "ALTER TABLE order_items
                     ADD COLUMN slug text NOT NULL DEFAULT '',
                     ADD COLUMN attributes jsonb NOT NULL DEFAULT '{}';
                 ALTER TABLE categories ADD COLUMN filters jsonb NOT NULL DEFAULT '[]';",
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                "ALTER TABLE order_items DROP COLUMN slug, DROP COLUMN attributes;
                 ALTER TABLE categories DROP COLUMN filters;",
            )
            .await?;
        Ok(())
    }
}
