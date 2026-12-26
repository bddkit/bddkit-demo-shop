//! Orders. An order is the cart copied at its prices, its stock taken and the
//! cart emptied in one transaction. The payment is made at the provider first,
//! so a provider that does not answer leaves nothing to undo; a transaction
//! that fails closes the payment. The address is one ciphertext under the
//! customer id.
//!
//! An order ends without a payment by the customer's cancel or at its deadline.
//! Both close the payment at the provider first, and only then change the status
//! and return the stock. A payment the provider does not close at the deadline is
//! asked for: a paid one pays the order, so a lost webhook is made good.

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbErr, QueryResult, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::cart::{self, Cart, ITEM_COLUMNS, Item, Owner};
use crate::customers::{invalid, text};
use crate::error::ApiError;
use crate::payment::{Closing, Payment};
use crate::sessions::{Caller, Customer, unauthorized};
use crate::{AppState, column, statement};

/// One order as it is answered, without its address.
pub(crate) const ORDER: &str = "SELECT json_build_object(
        'id', o.id, 'status', o.status,
        'items', (SELECT coalesce(json_agg(json_build_object(
                'sku', sku, 'slug', slug, 'name', name, 'price_cents', price_cents,
                'quantity', quantity, 'attributes', attributes)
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
    /// The amount the customer saw.
    total_cents: Option<i64>,
}

/// An item of the cart and what is left of it.
struct Line {
    item: Item,
    stock: i32,
}

/// The customer's cart in SKU order, `lock` appended to the query.
async fn lines(db: &impl ConnectionTrait, customer: &str, lock: &str) -> Result<Vec<Line>, DbErr> {
    let sql = format!(
        "SELECT {ITEM_COLUMNS}, v.stock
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
                item: Item::read(row)?,
                stock: row.try_get("", "stock")?,
            })
        })
        .collect()
}

/// The SKUs there is not enough of.
fn check_stock(lines: &[Line]) -> Result<(), ApiError> {
    let short: Vec<String> = lines
        .iter()
        .filter(|line| line.stock < line.item.quantity)
        .map(|line| line.item.sku.clone())
        .collect();
    if short.is_empty() {
        return Ok(());
    }
    let mut refusal = ApiError::new(
        StatusCode::CONFLICT,
        "out_of_stock",
        format!("out of stock: {}", short.join(", ")),
    );
    refusal.skus = short;
    Err(refusal)
}

fn cart_changed() -> ApiError {
    ApiError::new(
        StatusCode::CONFLICT,
        "cart_changed",
        "the cart or a price changed",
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
                "INSERT INTO order_items
                     (order_id, sku, slug, name, price_cents, quantity, attributes)
                 VALUES ($1::uuid, $2, $3, $4, $5, $6, $7)",
                vec![
                    new.id.into(),
                    item.sku.clone().into(),
                    item.slug.clone().into(),
                    item.name.clone().into(),
                    item.price_cents.into(),
                    item.quantity.into(),
                    item.attributes.clone().into(),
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
    let NewOrder {
        address,
        total_cents,
    } = cart::read(&caller.body)?;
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
    if total_cents.is_some_and(|seen| seen != cart.total_cents) {
        return Err(cart_changed());
    }
    let address = serde_json::to_string(&address).map_err(|_| ApiError::internal())?;
    let address_enc = state.vault.encrypt(&customer, &address).await?;
    let secret = state.payments.secrets(&state.vault).await?.api_secret;
    let id = Uuid::now_v7().to_string();
    let payment = state
        .payments
        .create(
            &secret,
            &id,
            cart.total_cents,
            cart.currency,
            &format!("{}/orders/{id}", state.public_url),
        )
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
    // is closed, which the expiry ends; a client that disconnects before the
    // commit leaves a payment open that nobody was told of.
    match state.query(write(&state.db, &new)).await.flatten() {
        Ok(order) => Ok((StatusCode::CREATED, Json(order))),
        Err(error) => {
            // Nobody was told where to pay it: a failure is logged only.
            state.payments.cancel(&secret, &payment.id).await;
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

fn unknown() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "order_not_found", "no such order")
}

/// The id as the database writes it.
fn order_id(id: Result<Path<String>, PathRejection>) -> Result<String, ApiError> {
    let Ok(Path(id)) = id else {
        return Err(unknown());
    };
    let id = Uuid::parse_str(&id).map_err(|_| unknown())?;
    Ok(id.to_string())
}

/// The order of this customer. Another's order is not there.
async fn own(state: &AppState, id: &str, customer: &str) -> Result<QueryResult, ApiError> {
    state
        .one(
            &format!("{ORDER} WHERE o.id = $1::uuid AND o.customer_id = $2::uuid"),
            vec![id.into(), customer.into()],
        )
        .await?
        .ok_or_else(unknown)
}

/// `GET /orders/{id}`, signed: with the address.
pub async fn show(
    State(state): State<AppState>,
    id: Result<Path<String>, PathRejection>,
    customer: Customer,
) -> Result<Json<Value>, ApiError> {
    let row = own(&state, &order_id(id)?, &customer.id).await?;
    let mut order: Value = column(&row, "body")?;
    let address_enc: String = column(&row, "address_enc")?;
    let address = state.vault.decrypt(&customer.id, &address_enc).await?;
    order["address"] = serde_json::from_str(&address).map_err(|_| ApiError::internal())?;
    Ok(Json(order))
}

/// `POST /orders/{id}/cancel`, signed: the order without its address, also when
/// it was cancelled before.
pub async fn cancel(
    State(state): State<AppState>,
    id: Result<Path<String>, PathRejection>,
    customer: Customer,
) -> Result<Json<Value>, ApiError> {
    let id = order_id(id)?;
    let mut row = own(&state, &id, &customer.id).await?;
    if column::<Value>(&row, "body")?["status"] == "awaiting_payment" {
        let secret = state.payments.secrets(&state.vault).await?.api_secret;
        let payment: String = column(&row, "payment_id")?;
        match state.payments.cancel(&secret, &payment).await {
            Closing::Closed => state.query(end(&state.db, &id, "cancelled")).await?,
            Closing::NotOpen => {}
            Closing::Unavailable => return Err(crate::payment::unavailable()),
        }
        // The expiry or the webhook may have been first.
        row = own(&state, &id, &customer.id).await?;
    }
    let order: Value = column(&row, "body")?;
    if order["status"] != "cancelled" {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            "order_not_open",
            "the order is paid, expired or being paid",
        ));
    }
    Ok(Json(order))
}

/// Ends an order whose payment is closed: the status and the stock change
/// together, and only for the first caller.
async fn end(db: &DatabaseConnection, id: &str, status: &str) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let ended = transaction
        .execute_raw(statement(
            "UPDATE orders SET status = $2 WHERE id = $1::uuid AND status = 'awaiting_payment'",
            vec![id.into(), status.into()],
        ))
        .await?;
    if ended.rows_affected() == 0 {
        return Ok(());
    }
    // In SKU order, as `write` takes them, so that the two do not deadlock.
    transaction
        .query_all_raw(statement(
            "SELECT 1 FROM product_variants
             WHERE sku IN (SELECT sku FROM order_items WHERE order_id = $1::uuid)
             ORDER BY sku FOR NO KEY UPDATE",
            vec![id.into()],
        ))
        .await?;
    transaction
        .execute_raw(statement(
            "UPDATE product_variants v SET stock = v.stock + i.quantity
             FROM order_items i WHERE i.order_id = $1::uuid AND v.sku = i.sku",
            vec![id.into()],
        ))
        .await?;
    transaction.commit().await
}

impl AppState {
    /// One pass of the expiry. What it cannot end waits for the next pass.
    pub(crate) async fn expire(&self) {
        // ponytail: a scan of all orders; a partial index when there are many.
        let due = self.query(self.db.query_all_raw(statement(
            "SELECT id::text AS id, payment_id FROM orders
             WHERE status = 'awaiting_payment' AND expires_at <= now() ORDER BY expires_at",
            Vec::new(),
        )));
        let Ok(due) = due.await else { return };
        if due.is_empty() {
            return;
        }
        let secrets = match self.payments.secrets(&self.vault).await {
            Ok(secrets) => secrets,
            Err(error) => {
                // Converting it logs it.
                let _ = ApiError::from(error);
                return;
            }
        };
        for row in &due {
            let (Ok(id), Ok(payment)) = (
                column::<String>(row, "id"),
                column::<String>(row, "payment_id"),
            ) else {
                return;
            };
            match self.payments.cancel(&secrets.api_secret, &payment).await {
                // A failure is logged by `query`.
                Closing::Closed => drop(self.query(end(&self.db, &id, "expired")).await),
                // A failure does not hold up the other orders.
                Closing::NotOpen => {
                    if self.reconcile(&secrets.api_secret, &payment).await.is_err() {
                        eprintln!("order {id}: payment {payment} not reconciled");
                    }
                }
                // ponytail: taken to be the provider, not this payment: the others
                // would get the same. Go on to the next if one payment can fail alone.
                Closing::Unavailable => return,
            }
        }
    }
}
