//! The invented catalog of `seed/products.yaml`, built into the binary.

use sea_orm::TransactionTrait;
use sea_orm::sea_query::OnConflict;
use sea_orm::{
    ColumnTrait, ConnectionTrait, DatabaseConnection, EntityTrait, IntoActiveModel, QueryFilter,
};
use serde::Deserialize;
use serde_json::Value;

use crate::entity::{category, product, variant};

const PRODUCTS: &str = include_str!("../seed/products.yaml");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seed {
    currency: String,
    categories: Vec<category::Model>,
    products: Vec<Product>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Product {
    slug: String,
    category: String,
    name: String,
    description: String,
    price_cents: i64,
    attributes: Value,
    variants: Vec<Variant>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Variant {
    sku: String,
    stock: i32,
    attributes: Value,
}

/// Brings the catalog up to date with the seed: rows are inserted or updated by
/// their key, and those that left the seed are deleted. The stock of a variant
/// that is already there stays, so a restart does not put sold items back.
/// Returns the number of products.
pub async fn load(db: &DatabaseConnection) -> Result<usize, Box<dyn std::error::Error>> {
    let seed: Seed = serde_yaml_ng::from_str(PRODUCTS)?;
    let count = seed.products.len();
    let mut products = Vec::new();
    let mut variants = Vec::new();
    let mut product_slugs = Vec::new();
    let mut skus = Vec::new();
    for item in seed.products {
        product_slugs.push(item.slug.clone());
        skus.extend(item.variants.iter().map(|one| one.sku.clone()));
        variants.extend(item.variants.into_iter().map(|one| {
            variant::Model {
                sku: one.sku,
                product: item.slug.clone(),
                attributes: one.attributes,
                stock: one.stock,
            }
            .into_active_model()
        }));
        products.push(
            product::Model {
                slug: item.slug,
                category: item.category,
                name: item.name,
                description: item.description,
                price_cents: item.price_cents,
                currency: seed.currency.clone(),
                attributes: item.attributes,
            }
            .into_active_model(),
        );
    }
    let category_slugs: Vec<String> = seed.categories.iter().map(|c| c.slug.clone()).collect();
    let categories = seed
        .categories
        .into_iter()
        .map(IntoActiveModel::into_active_model);

    let transaction = db.begin().await?;
    // Orders lock their variants in SKU order, and so does this, before the
    // upsert takes them in the order of the file: neither deadlocks the other.
    transaction
        .execute_unprepared("SELECT 1 FROM product_variants ORDER BY sku FOR NO KEY UPDATE")
        .await?;
    // Parents first, so that every reference of an upsert exists.
    category::Entity::insert_many(categories)
        .on_conflict(
            OnConflict::column(category::Column::Slug)
                .update_columns([category::Column::Name, category::Column::Filters])
                .to_owned(),
        )
        .exec(&transaction)
        .await?;
    product::Entity::insert_many(products)
        .on_conflict(
            OnConflict::column(product::Column::Slug)
                .update_columns([
                    product::Column::Category,
                    product::Column::Name,
                    product::Column::Description,
                    product::Column::PriceCents,
                    product::Column::Currency,
                    product::Column::Attributes,
                ])
                .to_owned(),
        )
        .exec(&transaction)
        .await?;
    variant::Entity::insert_many(variants)
        .on_conflict(
            OnConflict::column(variant::Column::Sku)
                // Not the stock.
                .update_columns([variant::Column::Product, variant::Column::Attributes])
                .to_owned(),
        )
        .exec(&transaction)
        .await?;
    // Children first.
    variant::Entity::delete_many()
        .filter(variant::Column::Sku.is_not_in(skus))
        .exec(&transaction)
        .await?;
    product::Entity::delete_many()
        .filter(product::Column::Slug.is_not_in(product_slugs))
        .exec(&transaction)
        .await?;
    category::Entity::delete_many()
        .filter(category::Column::Slug.is_not_in(category_slugs))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn the_seed_holds_what_the_catalog_promises() {
        let seed: Seed = serde_yaml_ng::from_str(PRODUCTS).unwrap();
        let categories: Vec<&str> = seed.categories.iter().map(|c| c.slug.as_str()).collect();
        assert_eq!(categories, ["electronics", "books", "clothing", "home"]);
        assert_eq!(seed.products.len(), 200);
        // The sold-out items of the scenarios; the rest do not run out.
        let stock = seed.products.iter().flat_map(|p| &p.variants);
        assert_eq!(stock.clone().filter(|v| v.stock == 0).count(), 6);
        assert!(stock.clone().all(|v| v.stock == 0 || v.stock >= 1000));
        // Two copies reach the limit of free delivery exactly.
        let handbook = seed.products.iter().find(|p| p.name == "Zephyr Handbook");
        assert_eq!(handbook.map(|p| p.price_cents), Some(5000));

        let mut slugs = HashSet::new();
        let mut skus = HashSet::new();
        for product in &seed.products {
            let slug = &product.slug;
            assert!(slugs.insert(slug), "{slug} twice");
            assert!(!product.variants.is_empty(), "{slug} has no variant");
            let (own, variant): (&[&str], &[&str]) = match product.category.as_str() {
                "electronics" => (&["brand", "screen_size", "warranty"], &[]),
                "books" => (&["author", "language", "pages"], &[]),
                "clothing" => (&["brand", "material"], &["color", "size"]),
                "home" => (&["dimensions", "material"], &[]),
                other => panic!("{slug}: unknown category {other}"),
            };
            assert_eq!(keys(&product.attributes), own, "{slug}");
            for one in &product.variants {
                assert!(skus.insert(&one.sku), "{} twice", one.sku);
                assert_eq!(keys(&one.attributes), variant, "{}", one.sku);
            }
        }
    }

    #[test]
    fn every_filter_of_a_category_is_an_attribute_of_its_products() {
        let seed: Seed = serde_yaml_ng::from_str(PRODUCTS).unwrap();
        for category in &seed.categories {
            let filters = category.filters.as_array().unwrap();
            assert!(!filters.is_empty(), "{}", category.slug);
            for filter in filters {
                let name = filter.as_str().unwrap();
                assert!(!["pages", "dimensions"].contains(&name), "{name}");
                // A filter with no value would be an empty list on the page.
                let used = seed.products.iter().any(|p| {
                    p.category == category.slug
                        && (p.attributes.get(name).is_some()
                            || p.variants.iter().any(|v| v.attributes.get(name).is_some()))
                });
                assert!(used, "{} has no {name}", category.slug);
            }
        }
    }

    fn keys(attributes: &Value) -> Vec<&str> {
        let mut keys: Vec<&str> = attributes
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        keys
    }
}
