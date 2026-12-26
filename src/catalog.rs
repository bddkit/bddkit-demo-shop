//! The read-only catalog, open to guests.

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder};
use sea_orm::{QuerySelect, Value as SqlValue};
use serde::Serialize;
use serde_json::Value;

use crate::entity::{product, variant};
use crate::error::ApiError;
use crate::{AppState, column};

const MAX_PER_PAGE: u64 = 100;
/// Each `attr.*` filter is one more condition of the query.
const MAX_ATTRIBUTES: usize = 10;

#[derive(Default)]
enum Sort {
    #[default]
    Name,
    Price,
    PriceDown,
}

struct Filter {
    category: Option<String>,
    q: Option<String>,
    price_min: Option<i64>,
    price_max: Option<i64>,
    /// `attr.<name>=<value>`, of the product or of one of its variants.
    attributes: Vec<(String, String)>,
    sort: Sort,
    page: u32,
    per_page: u64,
}

impl Filter {
    fn parse(pairs: Vec<(String, String)>) -> Result<Self, ApiError> {
        let mut filter = Self {
            category: None,
            q: None,
            price_min: None,
            price_max: None,
            attributes: Vec::new(),
            sort: Sort::default(),
            page: 1,
            per_page: 20,
        };
        let mut seen = Vec::new();
        for (name, value) in pairs {
            // Postgres takes no NUL in a text.
            if name.contains('\0') || value.contains('\0') {
                return Err(invalid("a parameter holds a NUL character"));
            }
            if seen.contains(&name) {
                return Err(invalid(format!("{name} is given twice")));
            }
            seen.push(name.clone());
            match name.as_str() {
                "category" => filter.category = Some(value),
                "q" => filter.q = Some(value),
                "price_min" => filter.price_min = Some(cents(&name, &value)?),
                "price_max" => filter.price_max = Some(cents(&name, &value)?),
                "sort" => {
                    filter.sort = match value.as_str() {
                        "name" => Sort::Name,
                        "price" => Sort::Price,
                        "-price" => Sort::PriceDown,
                        _ => return Err(invalid("sort is one of name, price, -price")),
                    }
                }
                "page" => {
                    filter.page = value
                        .parse()
                        .ok()
                        .filter(|page| *page > 0)
                        .ok_or_else(|| invalid("page is a number from 1"))?;
                }
                "per_page" => {
                    filter.per_page = value
                        .parse()
                        .ok()
                        .filter(|size| (1..=MAX_PER_PAGE).contains(size))
                        .ok_or_else(|| invalid("per_page is a number from 1 to 100"))?;
                }
                _ => match name.strip_prefix("attr.") {
                    Some(attribute) if !attribute.is_empty() => {
                        if filter.attributes.len() == MAX_ATTRIBUTES {
                            return Err(invalid("at most 10 attr filters in one request"));
                        }
                        filter.attributes.push((attribute.to_owned(), value));
                    }
                    _ => return Err(invalid(format!("unknown parameter {name}"))),
                },
            }
        }
        Ok(filter)
    }

    fn select(&self) -> sea_orm::Select<product::Entity> {
        let mut select = product::Entity::find();
        if let Some(category) = &self.category {
            select = select.filter(product::Column::Category.eq(category));
        }
        if let Some(q) = &self.q {
            // `strpos`, so that `%` and `_` in `q` are plain characters.
            // One expression with its own parentheses: the `OR` stays inside.
            select = select.filter(Expr::cust_with_values(
                "(strpos(lower(products.name), lower($1)) > 0 OR EXISTS (SELECT 1 \
                 FROM product_variants s WHERE s.product = products.slug AND s.sku = $1))",
                [q.as_str()],
            ));
        }
        if let Some(min) = self.price_min {
            select = select.filter(product::Column::PriceCents.gte(min));
        }
        if let Some(max) = self.price_max {
            select = select.filter(product::Column::PriceCents.lte(max));
        }
        if !self.attributes.is_empty() {
            // One variant has to match them all: size M in red is one thing to buy.
            let mut tests = String::new();
            let mut values: Vec<SqlValue> = Vec::new();
            for (name, value) in &self.attributes {
                let n = values.len();
                tests += &format!(
                    " AND (products.attributes || v.attributes) ->> ${}::text = ${}",
                    n + 1,
                    n + 2
                );
                values.extend([name.as_str().into(), value.as_str().into()]);
            }
            select = select.filter(Expr::cust_with_values(
                format!(
                    "EXISTS (SELECT 1 FROM product_variants v WHERE v.product = products.slug{tests})"
                ),
                values,
            ));
        }
        select
    }
}

fn cents(name: &str, value: &str) -> Result<i64, ApiError> {
    value
        .parse()
        .ok()
        .filter(|cents| *cents >= 0)
        .ok_or_else(|| invalid(format!("{name} is a whole number of cents")))
}

fn invalid(message: impl Into<String>) -> ApiError {
    ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, "invalid_filter", message)
}

/// The categories, each with its filters and their values. The values are
/// those `attr.<name>` matches; numbers sort as numbers and sizes by size.
const CATEGORIES: &str = "SELECT json_build_object('items', coalesce(json_agg(json_build_object(
        'slug', c.slug, 'name', c.name,
        'filters', (SELECT coalesce(json_agg(json_build_object(
                'name', f.name,
                'values', (SELECT coalesce(json_agg(a.value ORDER BY
                        array_position(ARRAY['XS', 'S', 'M', 'L', 'XL', 'XXL'], a.value #>> '{}'),
                        a.value), '[]')
                    FROM (SELECT DISTINCT (p.attributes || v.attributes) -> f.name AS value
                        FROM products p JOIN product_variants v ON v.product = p.slug
                        WHERE p.category = c.slug) a
                    WHERE a.value IS NOT NULL)
            ) ORDER BY f.position), '[]')
            FROM jsonb_array_elements_text(c.filters) WITH ORDINALITY AS f(name, position))
    ) ORDER BY c.slug), '[]')) AS body FROM categories c";

pub async fn categories(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let row = state.one(CATEGORIES, Vec::new()).await?;
    let row = row.ok_or_else(ApiError::internal)?;
    Ok(Json(column(&row, "body")?))
}

#[derive(Serialize)]
struct Listed {
    #[serde(flatten)]
    product: product::Model,
    /// Any of its variants can be bought.
    in_stock: bool,
    /// A page draws a product in one of their colours and names its SKU.
    variants: Vec<variant::Model>,
}

#[derive(Serialize)]
pub struct Page {
    items: Vec<Listed>,
    total: u64,
    page: u32,
    per_page: u64,
}

pub async fn products(
    State(state): State<AppState>,
    query: Result<Query<Vec<(String, String)>>, QueryRejection>,
) -> Result<Json<Page>, ApiError> {
    let Query(pairs) = query.map_err(|_| invalid("the query string cannot be read"))?;
    let filter = Filter::parse(pairs)?;
    let total = state.query(filter.select().count(&state.db)).await?;
    let select = match filter.sort {
        Sort::Name => filter.select().order_by_asc(product::Column::Name),
        Sort::Price => filter.select().order_by_asc(product::Column::PriceCents),
        Sort::PriceDown => filter.select().order_by_desc(product::Column::PriceCents),
    };
    let items = state
        .query(
            select
                // Equal names or prices keep their order from page to page.
                .order_by_asc(product::Column::Slug)
                .offset(u64::from(filter.page - 1) * filter.per_page)
                .limit(filter.per_page)
                .all(&state.db),
        )
        .await?;
    let mut variants = state
        .query(
            variant::Entity::find()
                .filter(variant::Column::Product.is_in(items.iter().map(|p| p.slug.as_str())))
                .order_by_asc(variant::Column::Sku)
                .all(&state.db),
        )
        .await?;
    let items = items
        .into_iter()
        .map(|product| {
            let own: Vec<_> = variants
                .extract_if(.., |variant| variant.product == product.slug)
                .collect();
            Listed {
                in_stock: own.iter().any(|variant| variant.stock > 0),
                variants: own,
                product,
            }
        })
        .collect();
    Ok(Json(Page {
        items,
        total,
        page: filter.page,
        per_page: filter.per_page,
    }))
}

#[derive(Serialize)]
pub struct Detail {
    #[serde(flatten)]
    product: product::Model,
    variants: Vec<variant::Model>,
}

pub async fn product(
    State(state): State<AppState>,
    slug: Result<Path<String>, PathRejection>,
) -> Result<Json<Detail>, ApiError> {
    let unknown = || ApiError::new(StatusCode::NOT_FOUND, "not_found", "no such product");
    let Path(slug) = slug.map_err(|_| unknown())?;
    if slug.contains('\0') {
        return Err(unknown());
    }
    let product = state
        .query(product::Entity::find_by_id(&slug).one(&state.db))
        .await?
        .ok_or_else(unknown)?;
    let variants = state
        .query(
            variant::Entity::find()
                .filter(variant::Column::Product.eq(&slug))
                .order_by_asc(variant::Column::Sku)
                .all(&state.db),
        )
        .await?;
    Ok(Json(Detail { product, variants }))
}
