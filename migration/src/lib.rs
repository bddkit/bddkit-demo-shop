pub use sea_orm_migration::MigratorTrait;
use sea_orm_migration::prelude::*;

mod m20261222_000001_init;
mod m20261222_000002_catalog;
mod m20261222_000003_customers;
mod m20261224_000004_carts;
mod m20261224_000005_orders;
mod m20261224_000006_decline_events;
mod m20261225_000007_page_fields;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261222_000001_init::Migration),
            Box::new(m20261222_000002_catalog::Migration),
            Box::new(m20261222_000003_customers::Migration),
            Box::new(m20261224_000004_carts::Migration),
            Box::new(m20261224_000005_orders::Migration),
            Box::new(m20261224_000006_decline_events::Migration),
            Box::new(m20261225_000007_page_fields::Migration),
        ]
    }
}
