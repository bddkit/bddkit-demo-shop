//! The invented catalog of `seed/products.yaml`, built into the binary.

use sea_orm::{DatabaseConnection, EntityTrait, IntoActiveModel, TransactionTrait};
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

/// Replaces the catalog with the seed, so every start has the same data.
/// Returns the number of products.
pub async fn load(db: &DatabaseConnection) -> Result<usize, Box<dyn std::error::Error>> {
    let seed: Seed = serde_yaml_ng::from_str(PRODUCTS)?;
    let count = seed.products.len();
    let mut products = Vec::new();
    let mut variants = Vec::new();
    for item in seed.products {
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
    let categories = seed
        .categories
        .into_iter()
        .map(IntoActiveModel::into_active_model);

    let transaction = db.begin().await?;
    variant::Entity::delete_many().exec(&transaction).await?;
    product::Entity::delete_many().exec(&transaction).await?;
    category::Entity::delete_many().exec(&transaction).await?;
    category::Entity::insert_many(categories)
        .exec(&transaction)
        .await?;
    product::Entity::insert_many(products)
        .exec(&transaction)
        .await?;
    variant::Entity::insert_many(variants)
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
