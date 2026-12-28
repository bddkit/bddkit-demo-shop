//! The customer's page: another company's site, which takes nothing from the
//! shop. The return address is the one the merchant gave with the payment, never
//! one from the request.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::{
    CACHE_CONTROL, CONTENT_SECURITY_POLICY, CONTENT_TYPE, REFERRER_POLICY, X_CONTENT_TYPE_OPTIONS,
};
use axum::response::IntoResponse;
use serde_json::{Value, json};

use crate::{App, CardResult, Payment, Refusal, Status, not_found};

/// Own files only, nothing inline. `data:` is the empty icon.
const POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
     connect-src 'self'; img-src data:; base-uri 'none'; form-action 'none'; \
     frame-ancestors 'none'";

/// The page of a payment, in whatever state it is.
pub(crate) async fn show(State(app): State<App>, Path(id): Path<String>) -> impl IntoResponse {
    let payment = app.payments().get(&id).cloned();
    let (status, content) = match payment {
        Some(payment) => (StatusCode::OK, known(&payment, &app.merchant_name)),
        None => (
            StatusCode::NOT_FOUND,
            "<h2>Payment not found</h2>\n\
             <p>Return to the shop and start the payment again from your order.</p>"
                .to_owned(),
        ),
    };
    let headers = [
        (CONTENT_TYPE, "text/html; charset=utf-8"),
        (CONTENT_SECURITY_POLICY, POLICY),
        // Back must not show a form for a payment that is over.
        (CACHE_CONTROL, "no-store"),
        // The address of the page is all it takes to pay.
        (REFERRER_POLICY, "no-referrer"),
        (X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    let page = format!(
        "<!doctype html>\n\
         <html lang=\"en\">\n\
         <meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n\
         <title>Tollgate Pay</title>\n\
         <link rel=\"icon\" href=\"data:,\">\n\
         <link rel=\"stylesheet\" href=\"/assets/pay.css\">\n\
         <script src=\"/assets/pay.js\" defer></script>\n\
         <main>\n\
         <h1>Tollgate Pay</h1>\n\
         <div class=\"bar\"></div>\n\
         {content}\n\
         </main>\n"
    );
    (status, headers, page)
}

fn known(payment: &Payment, merchant: &str) -> String {
    let amount = format!(
        "{}.{:02} {}",
        payment.amount_cents / 100,
        payment.amount_cents % 100,
        escape(&payment.currency)
    );
    let state = match payment.status {
        Status::Open | Status::Processing => form(payment, &amount),
        Status::Paid => "<h2>Already paid</h2>\n\
             <p>This payment is complete. No card is charged again.</p>"
            .to_owned(),
        Status::Cancelled => "<h2>Payment cancelled</h2>\n<p>It takes no card.</p>".to_owned(),
    };
    let back = match &payment.return_url {
        Some(url) => format!("<a href=\"{}\">Back to the shop</a>", escape(url)),
        None => "Return to the shop to see your order.".to_owned(),
    };
    format!(
        "<p class=\"mute\">Order reference {reference}</p>\n\
         <p>Payment to {merchant}</p>\n\
         <p class=\"amount\">{amount}</p>\n\
         {state}\n\
         <p class=\"back\">{back}</p>",
        reference = escape(&payment.reference),
        merchant = escape(merchant),
    )
}

/// The card field, for a payment that is open or processing.
fn form(payment: &Payment, amount: &str) -> String {
    let status = if payment.status == Status::Processing {
        "processing"
    } else {
        "open"
    };
    let (message, invalid) = if payment.last_result == Some(CardResult::Declined) {
        (
            "The card was declined. Try another card.",
            " aria-invalid=\"true\"",
        )
    } else {
        ("", "")
    };
    format!(
        "<form method=\"post\" data-status=\"{status}\">\n\
         <p id=\"message\" role=\"alert\">{message}</p>\n\
         <label for=\"card\">Card number</label>\n\
         <input id=\"card\" inputmode=\"numeric\" autocomplete=\"cc-number\" \
         placeholder=\"0000 0000 0000 0000\" aria-describedby=\"message\" required{invalid}>\n\
         <button>Pay {amount}</button>\n\
         <p role=\"status\" class=\"unseen\"></p>\n\
         </form>\n\
         <ul class=\"mute\">\n\
         <li>Test card that pays: 4242 4242 4242 4242</li>\n\
         <li>Test card that is declined: 4000 0000 0000 0002</li>\n\
         </ul>"
    )
}

fn escape(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => safe.push_str("&amp;"),
            '<' => safe.push_str("&lt;"),
            '>' => safe.push_str("&gt;"),
            '"' => safe.push_str("&quot;"),
            '\'' => safe.push_str("&#39;"),
            c => safe.push(c),
        }
    }
    safe
}

/// What the page asks while it waits: open, like the page, and no more than it
/// needs.
pub(crate) async fn status(
    State(app): State<App>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, Refusal> {
    let answer: Option<Value> = app
        .payments()
        .get(&id)
        .map(|payment| json!({"status": payment.status, "last_result": payment.last_result}));
    let answer = answer.ok_or_else(not_found)?;
    Ok(([(CACHE_CONTROL, "no-store")], Json(answer)))
}

pub(crate) async fn script() -> impl IntoResponse {
    let kind = (CONTENT_TYPE, "text/javascript; charset=utf-8");
    ([kind], include_str!("pay.js"))
}

pub(crate) async fn style() -> impl IntoResponse {
    let kind = (CONTENT_TYPE, "text/css; charset=utf-8");
    ([kind], include_str!("pay.css"))
}
