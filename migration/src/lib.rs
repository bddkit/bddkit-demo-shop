pub use sea_orm_migration::MigratorTrait;
use sea_orm_migration::prelude::*;

mod m20261222_000001_init;
mod m20261222_000002_catalog;
mod m20261222_000003_customers;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261222_000001_init::Migration),
            Box::new(m20261222_000002_catalog::Migration),
            Box::new(m20261222_000003_customers::Migration),
        ]
    }
}
