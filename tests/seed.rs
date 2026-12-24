//! A second load of the seed over the stand's catalog.

mod common;

use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};

async fn run(db: &DatabaseConnection, sql: &str) {
    db.execute_unprepared(sql).await.unwrap();
}

async fn number(db: &DatabaseConnection, sql: &str) -> i64 {
    let statement = Statement::from_string(DbBackend::Postgres, sql);
    let row = db.query_one_raw(statement).await.unwrap().unwrap();
    row.try_get_by_index(0).unwrap()
}

// One test: loads in parallel would see each other's rows.
#[tokio::test]
async fn what_left_the_seed_is_deleted_and_stock_stays() {
    let db = Database::connect(common::database_url()).await.unwrap();
    shop::seed::load(&db).await.unwrap();
    let stock = "SELECT stock::bigint FROM product_variants WHERE sku = 'BK-034'";
    let seeded = number(&db, stock).await;
    run(
        &db,
        "INSERT INTO categories VALUES ('gone', 'Gone');
         INSERT INTO products VALUES ('gone', 'gone', 'Gone', '', 1, 'EUR', '{}');
         INSERT INTO product_variants VALUES ('GONE-1', 'gone', '{}', 1);
         INSERT INTO product_variants VALUES ('GONE-2', 'zephyr-handbook', '{}', 1);
         UPDATE products SET price_cents = 1 WHERE slug = 'zephyr-handbook';
         UPDATE product_variants SET stock = 7 WHERE sku = 'BK-034';
         DELETE FROM carts WHERE token_hash = 'seed-test';
         INSERT INTO carts (token_hash) VALUES ('seed-test');
         INSERT INTO cart_items SELECT id, 'GONE-2', 1 FROM carts WHERE token_hash = 'seed-test';
         INSERT INTO cart_items SELECT id, 'BK-035', 1 FROM carts WHERE token_hash = 'seed-test';",
    )
    .await;

    shop::seed::load(&db).await.unwrap();

    let gone = "SELECT (SELECT count(*) FROM categories WHERE slug = 'gone')
                     + (SELECT count(*) FROM products WHERE slug = 'gone')
                     + (SELECT count(*) FROM product_variants WHERE sku LIKE 'GONE-%')";
    assert_eq!(number(&db, gone).await, 0);
    let price = "SELECT price_cents FROM products WHERE slug = 'zephyr-handbook'";
    assert_eq!(number(&db, price).await, 5000);
    assert_eq!(number(&db, stock).await, 7);
    // A cart loses the item whose variant left, and keeps the rest.
    let left = "SELECT count(*) FROM cart_items i JOIN carts c ON c.id = i.cart_id
                WHERE c.token_hash = 'seed-test'";
    assert_eq!(number(&db, left).await, 1);
    run(&db, "DELETE FROM carts WHERE token_hash = 'seed-test'").await;
    run(
        &db,
        &format!("UPDATE product_variants SET stock = {seeded} WHERE sku = 'BK-034'"),
    )
    .await;
}
