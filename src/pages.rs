//! The built storefront, served beside the API.

use std::path::Path;

use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use tower_http::compression::{CompressionLayer, DefaultPredicate, Predicate, predicate};
use tower_http::services::{ServeDir, ServeFile};

/// Own scripts and styles only, nothing inline.
const POLICY: &str = "default-src 'self'; object-src 'none'; base-uri 'none'; \
    frame-ancestors 'none'; form-action 'self'";

/// For an asset: the build names it by its content.
const FOR_EVER: &str = "public, max-age=31536000, immutable";

/// The files of `dir`. A path without a file gets `index.html` with 200, so a
/// deep link survives a reload. Under `/assets/` a missing file is a 404, so
/// that no page is ever kept under an asset's name.
pub(crate) fn router(dir: &Path) -> Result<Router, crate::Error> {
    let index = dir.join("index.html");
    if !index.is_file() {
        return Err("SHOP_WEB_DIR has no index.html".into());
    }
    // The fonts are compressed already.
    let compress = CompressionLayer::new().compress_when(
        DefaultPredicate::new().and(predicate::NotForContentType::const_new("font/")),
    );
    Ok(Router::new()
        // The route keeps the whole path, so the files are those of `dir`.
        .route_service("/assets/{*file}", ServeDir::new(dir))
        .fallback_service(
            ServeDir::new(dir)
                // A folder is a page too, not a redirect to its own `index.html`.
                .append_index_html_on_directories(false)
                .fallback(ServeFile::new(index)),
        )
        // Before `page`, so that the refusals of `page` are not compressed.
        .layer(compress)
        .layer(middleware::from_fn(page)))
}

/// Keeps the API's paths out of the pages and sets the headers of a page.
async fn page(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let reserved = ["/api", "/webhooks", "/healthz"].iter().any(|prefix| {
        path.strip_prefix(prefix)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    });
    if reserved || !matches!(*request.method(), Method::GET | Method::HEAD) {
        return crate::no_route().into_response();
    }
    // `/assets/` itself is a page.
    let asset = path
        .strip_prefix("/assets/")
        .is_some_and(|file| !file.is_empty());
    let mut response = next.run(request).await;
    let found = response.status().is_success() || response.status() == StatusCode::NOT_MODIFIED;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(POLICY),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    // A page is asked again every time: an old one names scripts that a new
    // build lacks.
    let cache = if asset && found { FOR_EVER } else { "no-cache" };
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    response
}
