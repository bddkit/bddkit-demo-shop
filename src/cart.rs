//! The cart of a customer or of a guest. A request with an `Authorization`
//! header is a customer's and is checked with Hawk; any other names its cart
//! with `X-Cart-Token`. The database keeps the SHA-256 of a token only. Every
//! write locks the row of its cart first, so writes to one cart take turns.
//!
//! ponytail: a guest's cart never expires; a sweep by `created_at` if they pile
//! up.

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr, QueryResult, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::customers::invalid;
use crate::error::ApiError;
use crate::sessions::{Caller, unauthorized};
use crate::{AppState, column, statement};

const TOKEN: HeaderName = HeaderName::from_static("x-cart-token");
const MAX_QUANTITY: i64 = 10;
const MAX_ITEMS: i64 = 50;
const DELIVERY_CENTS: i64 = 490;
const FREE_DELIVERY_FROM_CENTS: i64 = 10_000;
/// The one currency of the seed.
const CURRENCY: &str = "EUR";

#[derive(PartialEq, Deserialize, Serialize)]
pub struct Item {
    pub sku: String,
    /// Of the product, for a link to it.
    pub slug: String,
    pub name: String,
    pub price_cents: i64,
    pub quantity: i32,
    /// Of the variant, and those of the product that its drawing needs.
    pub attributes: Value,
}

/// The columns of an `Item`, over `cart_items i`, its variant `v` and product `p`.
pub const ITEM_COLUMNS: &str = "i.sku, p.slug, p.name, p.price_cents, i.quantity,
    jsonb_strip_nulls(jsonb_build_object('author', p.attributes -> 'author',
        'material', p.attributes -> 'material', 'screen_size', p.attributes -> 'screen_size'))
    || v.attributes AS attributes";

impl Item {
    pub fn read(row: &QueryResult) -> Result<Self, DbErr> {
        Ok(Self {
            sku: row.try_get("", "sku")?,
            slug: row.try_get("", "slug")?,
            name: row.try_get("", "name")?,
            price_cents: row.try_get("", "price_cents")?,
            quantity: row.try_get("", "quantity")?,
            attributes: row.try_get("", "attributes")?,
        })
    }
}

#[derive(Serialize)]
pub struct Cart {
    pub items: Vec<Item>,
    pub items_cents: i64,
    pub delivery_cents: i64,
    pub total_cents: i64,
    pub vat_cents: i64,
    pub currency: &'static str,
}

impl Cart {
    pub fn new(items: Vec<Item>) -> Self {
        let items_cents = items
            .iter()
            .map(|item| item.price_cents * i64::from(item.quantity))
            .sum();
        let delivery_cents = if items.is_empty() || items_cents >= FREE_DELIVERY_FROM_CENTS {
            0
        } else {
            DELIVERY_CENTS
        };
        let total_cents = items_cents + delivery_cents;
        Self {
            items,
            items_cents,
            delivery_cents,
            total_cents,
            vat_cents: vat(total_cents),
            currency: CURRENCY,
        }
    }
}

/// The 21% VAT inside a price, rounded half up.
fn vat(total_cents: i64) -> i64 {
    (total_cents * 42 + 121) / 242
}

pub enum Owner {
    Customer(String),
    /// The hash of the token the guest sent, if any.
    Guest(Option<String>),
}

fn hashed(token: &[u8]) -> String {
    crate::hex(&Sha256::digest(token))
}

fn owner(caller: &Caller) -> Owner {
    match &caller.customer {
        Some(customer) => Owner::Customer(customer.id.clone()),
        None => Owner::Guest(
            caller
                .headers
                .get(TOKEN)
                .map(|token| hashed(token.as_bytes())),
        ),
    }
}

/// Why a transaction is left without a commit.
enum Refusal {
    NoCart,
    NoProduct,
    Full,
}

impl From<Refusal> for ApiError {
    fn from(refusal: Refusal) -> Self {
        let (status, code, message) = match refusal {
            Refusal::NoCart => (StatusCode::NOT_FOUND, "cart_not_found", "no such cart"),
            Refusal::NoProduct => (
                StatusCode::NOT_FOUND,
                "product_not_found",
                "no such product",
            ),
            Refusal::Full => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "cart_full",
                "a cart holds up to 50 different items",
            ),
        };
        Self::new(status, code, message)
    }
}

/// The id of the owner's cart, its row locked until the transaction ends.
pub async fn lock(db: &impl ConnectionTrait, owner: &Owner) -> Result<Option<String>, DbErr> {
    let (sql, value) = match owner {
        Owner::Customer(id) => (
            "SELECT id::text AS id FROM carts WHERE customer_id = $1::uuid FOR UPDATE",
            id,
        ),
        Owner::Guest(Some(hash)) => (
            "SELECT id::text AS id FROM carts WHERE token_hash = $1 FOR UPDATE",
            hash,
        ),
        Owner::Guest(None) => return Ok(None),
    };
    let row = db
        .query_one_raw(statement(sql, vec![value.clone().into()]))
        .await?;
    row.map(|row| row.try_get("", "id")).transpose()
}

/// The customer's cart, made if there is none, its row locked. One statement,
/// so that two first requests sent at the same time share the cart.
async fn customer_cart(db: &impl ConnectionTrait, customer: &str) -> Result<String, DbErr> {
    let row = db
        .query_one_raw(statement(
            "INSERT INTO carts (customer_id) VALUES ($1::uuid)
             ON CONFLICT (customer_id) DO UPDATE SET customer_id = excluded.customer_id
             RETURNING id::text AS id",
            vec![customer.into()],
        ))
        .await?;
    returned(row)
}

fn returned(row: Option<sea_orm::QueryResult>) -> Result<String, DbErr> {
    row.ok_or_else(|| DbErr::RecordNotFound("no cart returned".to_owned()))?
        .try_get("", "id")
}

async fn is_over_full(db: &impl ConnectionTrait, cart: &str) -> Result<bool, DbErr> {
    let row = db
        .query_one_raw(statement(
            "SELECT count(*) > $2 AS over FROM cart_items WHERE cart_id = $1::uuid",
            vec![cart.into(), MAX_ITEMS.into()],
        ))
        .await?;
    row.map_or(Ok(false), |row| row.try_get("", "over"))
}

/// The cart that was written and, for a new guest's cart, its token.
type Written = Result<(String, Option<String>), Refusal>;

/// Sets the quantity of one item, in a new cart if the owner has none. A
/// refusal drops the transaction, so it leaves no cart behind.
async fn set(
    db: &DatabaseConnection,
    owner: &Owner,
    sku: &str,
    quantity: i32,
) -> Result<Written, DbErr> {
    let transaction = db.begin().await?;
    let (cart, token) = match owner {
        Owner::Customer(id) => (customer_cart(&transaction, id).await?, None),
        Owner::Guest(Some(_)) => match lock(&transaction, owner).await? {
            Some(cart) => (cart, None),
            None => return Ok(Err(Refusal::NoCart)),
        },
        Owner::Guest(None) => {
            let token = crate::hex(&rand::random::<[u8; 16]>());
            let row = transaction
                .query_one_raw(statement(
                    "INSERT INTO carts (token_hash) VALUES ($1) RETURNING id::text AS id",
                    vec![hashed(token.as_bytes()).into()],
                ))
                .await?;
            (returned(row)?, Some(token))
        }
    };
    let written = transaction
        .execute_raw(statement(
            "INSERT INTO cart_items (cart_id, sku, quantity)
             SELECT $1::uuid, sku, $3 FROM product_variants WHERE sku = $2
             ON CONFLICT (cart_id, sku) DO UPDATE SET quantity = excluded.quantity",
            vec![cart.clone().into(), sku.into(), quantity.into()],
        ))
        .await?;
    if written.rows_affected() == 0 {
        return Ok(Err(Refusal::NoProduct));
    }
    if is_over_full(&transaction, &cart).await? {
        return Ok(Err(Refusal::Full));
    }
    transaction.commit().await?;
    Ok(Ok((cart, token)))
}

/// Takes one item out. An item that is not there, or no cart at all for a
/// customer or a guest without a token, is not an error.
async fn take(
    db: &DatabaseConnection,
    owner: &Owner,
    sku: &str,
) -> Result<Result<Option<String>, Refusal>, DbErr> {
    let transaction = db.begin().await?;
    let cart = lock(&transaction, owner).await?;
    let Some(id) = &cart else {
        return Ok(match owner {
            Owner::Guest(Some(_)) => Err(Refusal::NoCart),
            _ => Ok(None),
        });
    };
    transaction
        .execute_raw(statement(
            "DELETE FROM cart_items WHERE cart_id = $1::uuid AND sku = $2",
            vec![id.clone().into(), sku.into()],
        ))
        .await?;
    transaction.commit().await?;
    Ok(Ok(cart))
}

/// The items of a cart in SKU order.
async fn items(db: &impl ConnectionTrait, cart: &str) -> Result<Vec<Item>, DbErr> {
    let sql = format!(
        "SELECT {ITEM_COLUMNS}
         FROM cart_items i
         JOIN product_variants v ON v.sku = i.sku
         JOIN products p ON p.slug = v.product
         WHERE i.cart_id = $1::uuid
         ORDER BY i.sku"
    );
    let rows = db.query_all_raw(statement(&sql, vec![cart.into()])).await?;
    rows.iter().map(Item::read).collect()
}

/// Moves the items of a guest's cart into the customer's; for an item in both
/// the larger quantity stays. New items come in SKU order until the cart is
/// full and the rest are dropped with the guest's cart. The guest's cart is
/// locked first, so of two merges of one token the second finds no cart.
async fn move_items(
    db: &DatabaseConnection,
    customer: &str,
    hash: String,
) -> Result<Result<Merged, Refusal>, DbErr> {
    let transaction = db.begin().await?;
    let Some(guest) = lock(&transaction, &Owner::Guest(Some(hash))).await? else {
        return Ok(Err(Refusal::NoCart));
    };
    let cart = customer_cart(&transaction, customer).await?;
    // The items in both carts take no new place, so they go first.
    transaction
        .execute_raw(statement(
            "UPDATE cart_items c SET quantity = greatest(c.quantity, g.quantity)
             FROM cart_items g
             WHERE g.cart_id = $1::uuid AND c.cart_id = $2::uuid AND c.sku = g.sku",
            vec![guest.clone().into(), cart.clone().into()],
        ))
        .await?;
    // `set` keeps a cart within the limit, so LIMIT is never negative.
    transaction
        .execute_raw(statement(
            "INSERT INTO cart_items (cart_id, sku, quantity)
             SELECT $2::uuid, sku, quantity FROM cart_items
             WHERE cart_id = $1::uuid
               AND sku NOT IN (SELECT sku FROM cart_items WHERE cart_id = $2::uuid)
             ORDER BY sku
             LIMIT $3 - (SELECT count(*) FROM cart_items WHERE cart_id = $2::uuid)",
            vec![guest.clone().into(), cart.clone().into(), MAX_ITEMS.into()],
        ))
        .await?;
    let mut dropped = items(&transaction, &guest).await?;
    let kept = items(&transaction, &cart).await?;
    dropped.retain(|item| !kept.iter().any(|one| one.sku == item.sku));
    transaction
        .execute_raw(statement(
            "DELETE FROM carts WHERE id = $1::uuid",
            vec![guest.into()],
        ))
        .await?;
    transaction.commit().await?;
    Ok(Ok(Merged {
        cart: Cart::new(kept),
        dropped,
    }))
}

impl AppState {
    /// The cart as it is answered; no id is an empty cart.
    async fn cart(&self, id: Option<String>) -> Result<Json<Cart>, ApiError> {
        let Some(id) = id else {
            return Ok(Json(Cart::new(Vec::new())));
        };
        let items = self.query(items(&self.db, &id)).await?;
        Ok(Json(Cart::new(items)))
    }
}

/// `GET /cart`
pub async fn show(State(state): State<AppState>, caller: Caller) -> Result<Json<Cart>, ApiError> {
    let id = match owner(&caller) {
        Owner::Customer(id) => {
            let row = state
                .one(
                    "SELECT id::text AS id FROM carts WHERE customer_id = $1::uuid",
                    vec![id.into()],
                )
                .await?;
            row.map(|row| column(&row, "id")).transpose()?
        }
        Owner::Guest(Some(hash)) => {
            let row = state
                .one(
                    "SELECT id::text AS id FROM carts WHERE token_hash = $1",
                    vec![hash.into()],
                )
                .await?
                .ok_or(Refusal::NoCart)?;
            Some(column(&row, "id")?)
        }
        Owner::Guest(None) => None,
    };
    state.cart(id).await
}

/// A SKU that the database can be asked about.
fn known(sku: Result<Path<String>, PathRejection>) -> Result<String, ApiError> {
    match sku {
        // Postgres takes no NUL in a text.
        Ok(Path(sku)) if !sku.contains('\0') => Ok(sku),
        _ => Err(Refusal::NoProduct.into()),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Quantity {
    quantity: i64,
}

pub fn read<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, ApiError> {
    serde_json::from_slice(body).map_err(|_| invalid("the body is not the expected JSON object"))
}

/// `PUT /cart/items/{sku}`
pub async fn put(
    State(state): State<AppState>,
    sku: Result<Path<String>, PathRejection>,
    caller: Caller,
) -> Result<(HeaderMap, Json<Cart>), ApiError> {
    let Quantity { quantity } = read(&caller.body)?;
    let quantity = i32::try_from(quantity)
        .ok()
        .filter(|_| (1..=MAX_QUANTITY).contains(&quantity))
        .ok_or_else(|| {
            ApiError::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_quantity",
                "quantity is a number from 1 to 10",
            )
        })?;
    let sku = known(sku)?;
    let owner = owner(&caller);
    let (cart, token) = state
        .query(set(&state.db, &owner, &sku, quantity))
        .await??;
    let mut headers = HeaderMap::new();
    if let Some(token) = token {
        let token = HeaderValue::from_str(&token).map_err(|_| ApiError::internal())?;
        headers.insert(TOKEN, token);
    }
    Ok((headers, state.cart(Some(cart)).await?))
}

/// `DELETE /cart/items/{sku}`
pub async fn delete(
    State(state): State<AppState>,
    sku: Result<Path<String>, PathRejection>,
    caller: Caller,
) -> Result<Json<Cart>, ApiError> {
    let sku = known(sku)?;
    let owner = owner(&caller);
    let cart = state.query(take(&state.db, &owner, &sku)).await??;
    state.cart(cart).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Merge {
    token: String,
}

#[derive(Serialize)]
pub struct Merged {
    #[serde(flatten)]
    cart: Cart,
    /// The guest's items that did not fit.
    dropped: Vec<Item>,
}

/// `POST /cart/merge`, signed.
pub async fn merge(
    State(state): State<AppState>,
    caller: Caller,
) -> Result<Json<Merged>, ApiError> {
    let customer = caller.customer.ok_or_else(unauthorized)?;
    let Merge { token } = read(&caller.body)?;
    let hash = hashed(token.as_bytes());
    let merged = state
        .query(move_items(&state.db, &customer.id, hash))
        .await??;
    Ok(Json(merged))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vat_is_rounded_half_up_on_the_total() {
        // 952.8, 1735.5…, and both sides of one half.
        for (total, expected) in [(0, 0), (5490, 953), (10_000, 1736), (2, 0), (3, 1)] {
            assert_eq!(vat(total), expected, "{total}");
        }
    }

    #[test]
    fn delivery_is_free_from_the_limit_and_for_an_empty_cart() {
        let cart = |price_cents| {
            Cart::new(vec![Item {
                sku: String::new(),
                slug: String::new(),
                name: String::new(),
                price_cents,
                quantity: 1,
                attributes: Value::Null,
            }])
        };
        assert_eq!(cart(9999).delivery_cents, 490);
        assert_eq!(cart(10_000).delivery_cents, 0);
        assert_eq!(Cart::new(Vec::new()).total_cents, 0);
    }
}
