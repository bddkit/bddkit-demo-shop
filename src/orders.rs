//! Orders. An order is the cart copied at its prices, its stock taken and the
//! cart emptied in one transaction. The payment is made at the provider first,
//! so a provider that does not answer leaves nothing to undo; a transaction
//! that fails closes the payment. The address is one ciphertext under the
//! customer id.

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::cart::{self, Cart, Item, Owner};
use crate::customers::{invalid, text};
use crate::error::ApiError;
use crate::payment::Payment;
use crate::sessions::{Caller, Customer, unauthorized};
use crate::{AppState, column, statement};

/// One order as it is answered, without its address.
pub(crate) const ORDER: &str = "SELECT json_build_object(
        'id', o.id, 'status', o.status,
        'items', (SELECT coalesce(json_agg(json_build_object(
                'sku', sku, 'name', name, 'price_cents', price_cents, 'quantity', quantity)
            ORDER BY sku), '[]') FROM order_items WHERE order_id = o.id),
        'items_cents', o.items_cents, 'delivery_cents', o.delivery_cents,
        'total_cents', o.total_cents, 'vat_cents', o.vat_cents, 'currency', o.currency,
        'payment_url', o.payment_url, 'expires_at', o.expires_at, 'created_at', o.created_at
    ) AS body, o.address_enc, o.customer_id::text AS customer, o.payment_id FROM orders o";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Address {
    pub recipient: String,
    pub line1: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line2: Option<String>,
    pub city: String,
    pub postcode: String,
    /// Two letters.
    pub country: String,
}

impl Address {
    fn check(&self) -> Result<(), ApiError> {
        let lines = [&self.recipient, &self.line1, &self.city];
        if !lines.into_iter().chain(&self.line2).all(|l| text(l, 200)) {
            return Err(invalid(
                "recipient, line1, line2 and city are 1 to 200 characters",
            ));
        }
        if !text(&self.postcode, 32) {
            return Err(invalid("postcode is 1 to 32 characters"));
        }
        if self.country.len() != 2 || !self.country.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Err(invalid("country is two letters"));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewOrder {
    address: Address,
}

/// An item of the cart and what is left of it.
struct Line {
    item: Item,
    stock: i32,
}

/// The customer's cart in SKU order, `lock` appended to the query.
async fn lines(db: &impl ConnectionTrait, customer: &str, lock: &str) -> Result<Vec<Line>, DbErr> {
    let sql = format!(
        "SELECT i.sku, p.name, p.price_cents, i.quantity, v.stock
         FROM carts c
         JOIN cart_items i ON i.cart_id = c.id
         JOIN product_variants v ON v.sku = i.sku
         JOIN products p ON p.slug = v.product
         WHERE c.customer_id = $1::uuid
         ORDER BY i.sku {lock}"
    );
    let rows = db
        .query_all_raw(statement(&sql, vec![customer.into()]))
        .await?;
    rows.iter()
        .map(|row| {
            Ok(Line {
                item: Item {
                    sku: row.try_get("", "sku")?,
                    name: row.try_get("", "name")?,
                    price_cents: row.try_get("", "price_cents")?,
                    quantity: row.try_get("", "quantity")?,
                },
                stock: row.try_get("", "stock")?,
            })
        })
        .collect()
}

/// The SKUs there is not enough of.
fn check_stock(lines: &[Line]) -> Result<(), ApiError> {
    let short: Vec<&str> = lines
        .iter()
        .filter(|line| line.stock < line.item.quantity)
        .map(|line| line.item.sku.as_str())
        .collect();
    if short.is_empty() {
        return Ok(());
    }
    Err(ApiError::new(
        StatusCode::CONFLICT,
        "out_of_stock",
        format!("out of stock: {}", short.join(", ")),
    ))
}

fn cart_changed() -> ApiError {
    ApiError::new(
        StatusCode::CONFLICT,
        "cart_changed",
        "the cart or a price changed while the order was placed",
    )
}

/// What the transaction writes, read before it.
struct Placing<'a> {
    id: &'a str,
    customer: &'a str,
    cart: Cart,
    address_enc: String,
    payment: &'a Payment,
    lifetime: f64,
}

/// Takes the stock, writes the order and empties the cart. A refusal or a
/// failure drops the transaction. The cart row is locked first, like every
/// write of a cart, then the variants in SKU order, so that two orders over the
/// same items do not deadlock.
async fn write(
    db: &DatabaseConnection,
    new: &Placing<'_>,
) -> Result<Result<Value, ApiError>, DbErr> {
    let transaction = db.begin().await?;
    let owner = Owner::Customer(new.customer.to_owned());
    let Some(cart) = cart::lock(&transaction, &owner).await? else {
        return Ok(Err(cart_changed()));
    };
    // A statement of its own: it sees what was committed before the lock. `NO
    // KEY` lets the foreign key of another cart's item take the variant.
    let lines = lines(&transaction, new.customer, "FOR NO KEY UPDATE OF v").await?;
    // The amount of the payment is that of these items and prices.
    if !lines.iter().map(|line| &line.item).eq(&new.cart.items) {
        return Ok(Err(cart_changed()));
    }
    if let Err(refusal) = check_stock(&lines) {
        return Ok(Err(refusal));
    }
    transaction
        .execute_raw(statement(
            "UPDATE product_variants v SET stock = v.stock - i.quantity
             FROM cart_items i WHERE i.cart_id = $1::uuid AND v.sku = i.sku",
            vec![cart.clone().into()],
        ))
        .await?;
    transaction
        .execute_raw(statement(
            "INSERT INTO orders (id, customer_id, status, address_enc, items_cents,
                 delivery_cents, total_cents, vat_cents, currency, payment_id, payment_url,
                 expires_at)
             VALUES ($1::uuid, $2::uuid, 'awaiting_payment', $3, $4, $5, $6, $7, $8, $9, $10,
                 now() + make_interval(secs => $11))",
            vec![
                new.id.into(),
                new.customer.into(),
                new.address_enc.clone().into(),
                new.cart.items_cents.into(),
                new.cart.delivery_cents.into(),
                new.cart.total_cents.into(),
                new.cart.vat_cents.into(),
                new.cart.currency.into(),
                new.payment.id.clone().into(),
                new.payment.url.clone().into(),
                new.lifetime.into(),
            ],
        ))
        .await?;
    for item in &new.cart.items {
        transaction
            .execute_raw(statement(
                "INSERT INTO order_items (order_id, sku, name, price_cents, quantity)
                 VALUES ($1::uuid, $2, $3, $4, $5)",
                vec![
                    new.id.into(),
                    item.sku.clone().into(),
                    item.name.clone().into(),
                    item.price_cents.into(),
                    item.quantity.into(),
                ],
            ))
            .await?;
    }
    transaction
        .execute_raw(statement(
            "DELETE FROM cart_items WHERE cart_id = $1::uuid",
            vec![cart.into()],
        ))
        .await?;
    let row = transaction
        .query_one_raw(statement(
            &format!("{ORDER} WHERE o.id = $1::uuid"),
            vec![new.id.into()],
        ))
        .await?
        .ok_or_else(|| DbErr::RecordNotFound("no order written".to_owned()))?;
    let order = row.try_get("", "body")?;
    transaction.commit().await?;
    Ok(Ok(order))
}

/// `POST /orders`, signed.
pub async fn place(
    State(state): State<AppState>,
    caller: Caller,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let customer = caller.customer.ok_or_else(unauthorized)?.id;
    let NewOrder { address } = cart::read(&caller.body)?;
    address.check()?;
    // Read once without a lock, to refuse early and to know the amount.
    let lines = state.query(lines(&state.db, &customer, "")).await?;
    if lines.is_empty() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "cart_empty",
            "the cart is empty",
        ));
    }
    check_stock(&lines)?;
    let cart = Cart::new(lines.into_iter().map(|line| line.item).collect());
    let address = serde_json::to_string(&address).map_err(|_| ApiError::internal())?;
    let address_enc = state.vault.encrypt(&customer, &address).await?;
    let secret = state.payments.secrets(&state.vault).await?.api_secret;
    let id = Uuid::now_v7().to_string();
    let payment = state
        .payments
        .create(&secret, &id, cart.total_cents, cart.currency)
        .await?;
    let new = Placing {
        id: &id,
        customer: &customer,
        cart,
        address_enc,
        payment: &payment,
        lifetime: state.order_ttl.as_secs_f64(),
    };
    // ponytail: a commit that is sent and times out leaves an order whose payment
    // is closed, for the expiry of #26 to end; a client that disconnects before
    // the commit leaves a payment open that nobody was told of.
    match state.query(write(&state.db, &new)).await.flatten() {
        Ok(order) => Ok((StatusCode::CREATED, Json(order))),
        Err(error) => {
            state.payments.close(&secret, &payment.id).await;
            Err(error)
        }
    }
}

/// `GET /orders`, signed: newest first, without addresses.
pub async fn list(
    State(state): State<AppState>,
    customer: Customer,
) -> Result<Json<Value>, ApiError> {
    // ponytail: all of them; pages when one customer has many.
    let sql =
        format!("{ORDER} WHERE o.customer_id = $1::uuid ORDER BY o.created_at DESC, o.id DESC");
    let rows = state
        .query(
            state
                .db
                .query_all_raw(statement(&sql, vec![customer.id.into()])),
        )
        .await?;
    let items = rows
        .iter()
        .map(|row| column::<Value>(row, "body"))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(json!({"items": items})))
}

/// `GET /orders/{id}`, signed: with the address. Another's order is not there.
pub async fn show(
    State(state): State<AppState>,
    id: Result<Path<String>, PathRejection>,
    customer: Customer,
) -> Result<Json<Value>, ApiError> {
    let unknown = || ApiError::new(StatusCode::NOT_FOUND, "order_not_found", "no such order");
    let Ok(Path(id)) = id else {
        return Err(unknown());
    };
    let id = Uuid::parse_str(&id).map_err(|_| unknown())?.to_string();
    let row = state
        .one(
            &format!("{ORDER} WHERE o.id = $1::uuid AND o.customer_id = $2::uuid"),
            vec![id.into(), customer.id.clone().into()],
        )
        .await?
        .ok_or_else(unknown)?;
    let mut order: Value = column(&row, "body")?;
    let address_enc: String = column(&row, "address_enc")?;
    let address = state.vault.decrypt(&customer.id, &address_enc).await?;
    order["address"] = serde_json::from_str(&address).map_err(|_| ApiError::internal())?;
    Ok(Json(order))
}
