//! The read-only catalog, open to guests.

use axum::Json;
use axum::extract::rejection::{PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use sea_orm::sea_query::Expr;
use sea_orm::{ColumnTrait, DbErr, EntityTrait, PaginatorTrait, QueryFilter, QueryOrder};
use sea_orm::{QuerySelect, Value as SqlValue};
use serde::Serialize;
use serde_json::{Value, json};

use crate::AppState;
use crate::entity::{category, product, variant};
use crate::error::ApiError;

const MAX_PER_PAGE: u64 = 100;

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
            select = select.filter(Expr::cust_with_values(
                "strpos(lower(products.name), lower($1)) > 0",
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

pub async fn categories(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let items = state
        .query(
            category::Entity::find()
                .order_by_asc(category::Column::Slug)
                .all(&state.db),
        )
        .await?;
    Ok(Json(json!({"items": items})))
}

#[derive(Serialize)]
pub struct Page {
    items: Vec<product::Model>,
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

impl AppState {
    /// One call to Postgres, within the upstream timeout. The cause of a
    /// failure goes to the log, not to the caller.
    async fn query<T>(&self, call: impl Future<Output = Result<T, DbErr>>) -> Result<T, ApiError> {
        let (status, cause) = match tokio::time::timeout(self.upstream_timeout, call).await {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(error @ (DbErr::Conn(_) | DbErr::ConnectionAcquire(_)))) => {
                (StatusCode::SERVICE_UNAVAILABLE, error.to_string())
            }
            Ok(Err(error)) => (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
            Err(_) => (StatusCode::SERVICE_UNAVAILABLE, "timed out".to_owned()),
        };
        eprintln!("catalog: postgres: {cause}");
        Err(if status == StatusCode::SERVICE_UNAVAILABLE {
            ApiError::new(status, "unavailable", "the catalog is unavailable")
        } else {
            ApiError::new(status, "internal", "the request failed")
        })
    }
}
