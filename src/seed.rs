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
    use std::ops::RangeInclusive;

    use super::*;

    /// What one kind of product, the last word of its name, may look like.
    struct Kind {
        name: &'static str,
        category: &'static str,
        price_cents: RangeInclusive<i64>,
        /// Inches; none for a kind without a screen.
        screens: &'static [u64],
        materials: &'static [&'static str],
        /// Width, depth and height (a rug: length, width, pile) in cm.
        size_cm: Option<[RangeInclusive<u32>; 3]>,
    }

    const PLAIN: Kind = Kind {
        name: "",
        category: "",
        price_cents: 0..=0,
        screens: &[],
        materials: &[],
        size_cm: None,
    };

    const fn electronics(
        name: &'static str,
        price_cents: RangeInclusive<i64>,
        screens: &'static [u64],
    ) -> Kind {
        Kind {
            name,
            category: "electronics",
            price_cents,
            screens,
            ..PLAIN
        }
    }

    const fn book(name: &'static str, price_cents: RangeInclusive<i64>) -> Kind {
        Kind {
            name,
            category: "books",
            price_cents,
            ..PLAIN
        }
    }

    const fn clothing(
        name: &'static str,
        price_cents: RangeInclusive<i64>,
        materials: &'static [&'static str],
    ) -> Kind {
        Kind {
            name,
            category: "clothing",
            price_cents,
            materials,
            ..PLAIN
        }
    }

    const fn home(
        name: &'static str,
        price_cents: RangeInclusive<i64>,
        materials: &'static [&'static str],
        size_cm: [RangeInclusive<u32>; 3],
    ) -> Kind {
        Kind {
            name,
            category: "home",
            price_cents,
            materials,
            size_cm: Some(size_cm),
            ..PLAIN
        }
    }

    const KINDS: [Kind; 20] = [
        electronics("Projector", 20_000..=150_000, &[]),
        electronics("Monitor", 10_000..=70_000, &[24, 27, 32]),
        electronics("Tablet", 10_000..=90_000, &[11]),
        electronics("Laptop", 35_000..=200_000, &[11, 14]),
        electronics("Television", 18_000..=150_000, &[32, 55]),
        book("Atlas", 2_500..=8_000),
        book("Almanac", 900..=3_500),
        book("Chronicle", 1_200..=4_000),
        book("Stories", 800..=2_500),
        book("Handbook", 1_500..=6_000),
        clothing("Shirt", 1_900..=7_000, &["cotton", "linen"]),
        clothing("Trousers", 3_500..=11_000, &["cotton", "linen", "wool"]),
        clothing("Sweater", 3_500..=12_000, &["cotton", "fleece", "wool"]),
        clothing(
            "Jacket",
            6_000..=22_000,
            &["cotton", "fleece", "linen", "wool"],
        ),
        clothing("Parka", 9_000..=30_000, &["cotton", "fleece", "wool"]),
        home(
            "Chair",
            4_000..=25_000,
            &["oak", "steel"],
            [40..=70, 40..=70, 75..=110],
        ),
        home(
            "Kettle",
            2_000..=9_000,
            &["ceramic", "glass", "steel"],
            [18..=30, 14..=22, 20..=30],
        ),
        home(
            "Shelf",
            2_500..=18_000,
            &["glass", "oak", "steel"],
            [50..=120, 18..=40, 30..=200],
        ),
        home(
            "Rug",
            4_000..=40_000,
            &["wool"],
            [120..=300, 80..=200, 1..=3],
        ),
        home(
            "Lamp",
            2_000..=15_000,
            &["ceramic", "glass", "oak", "steel"],
            [12..=45, 12..=45, 30..=180],
        ),
    ];

    #[test]
    fn the_seed_holds_what_the_catalog_promises() {
        let seed: Seed = serde_yaml_ng::from_str(PRODUCTS).unwrap();
        let categories: Vec<&str> = seed.categories.iter().map(|c| c.slug.as_str()).collect();
        assert_eq!(categories, ["electronics", "books", "clothing", "home"]);
        assert_eq!(seed.products.len(), 200);
        // The sold-out items of the scenarios; the rest do not run out.
        let stock = seed.products.iter().flat_map(|p| &p.variants);
        let sold_out: Vec<&str> = stock
            .clone()
            .filter(|v| v.stock == 0)
            .map(|v| v.sku.as_str())
            .collect();
        assert_eq!(
            sold_out,
            [
                "EL-003", "EL-034", "CL-012-L", "CL-021-M", "CL-039-L", "HM-001"
            ]
        );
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
            let variant: &[&str] = if product.category == "clothing" {
                &["color", "size"]
            } else {
                &[]
            };
            for one in &product.variants {
                assert!(skus.insert(&one.sku), "{} twice", one.sku);
                assert_eq!(keys(&one.attributes), variant, "{}", one.sku);
            }
        }
    }

    fn check_attributes(kind: &Kind, product: &Product) {
        let slug = &product.slug;
        let own: &[&str] = match kind.category {
            "electronics" if kind.screens.is_empty() => &["brand", "warranty"],
            "electronics" => &["brand", "screen_size", "warranty"],
            "books" => &["author", "language", "pages"],
            "clothing" => &["brand", "material"],
            _ => &["dimensions", "material"],
        };
        let attributes = &product.attributes;
        assert_eq!(keys(attributes), own, "{slug}");
        if let Some(screen) = attributes.get("screen_size") {
            let screen = screen.as_u64().unwrap();
            assert!(kind.screens.contains(&screen), "{slug}: {screen} inches");
            // The text names the size the attribute has.
            let named = format!("{screen}-inch");
            assert!(product.description.contains(&named), "{slug}: {named}");
        }
        if let Some(material) = attributes.get("material") {
            let material = material.as_str().unwrap();
            assert!(kind.materials.contains(&material), "{slug}: {material}");
        }
        if let Some(limits) = &kind.size_cm {
            let text = attributes["dimensions"].as_str().unwrap();
            let size: Vec<u32> = text
                .strip_suffix(" cm")
                .unwrap()
                .split(" x ")
                .map(|side| side.parse().unwrap())
                .collect();
            assert_eq!(size.len(), 3, "{slug}: {text}");
            for (side, limit) in size.iter().zip(limits) {
                assert!(limit.contains(side), "{slug}: {text}");
            }
        }
    }

    #[test]
    fn every_product_is_believable_for_its_kind() {
        let seed: Seed = serde_yaml_ng::from_str(PRODUCTS).unwrap();
        let mut descriptions = HashSet::new();
        for product in &seed.products {
            let slug = &product.slug;
            let name = product.name.rsplit(' ').next().unwrap();
            let kind = KINDS
                .iter()
                .find(|kind| kind.name == name)
                .unwrap_or_else(|| panic!("{slug}: unknown kind {name}"));
            assert_eq!(product.category, kind.category, "{slug}");
            assert!(
                kind.price_cents.contains(&product.price_cents),
                "{slug}: {} cents",
                product.price_cents
            );

            check_attributes(kind, product);

            // A sentence about the product, not only its kind and maker.
            let description = &product.description;
            assert!(
                description.split(' ').count() >= 7 && description.ends_with('.'),
                "{slug}: {description}"
            );
            assert!(descriptions.insert(description), "{slug}: a repeated text");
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
