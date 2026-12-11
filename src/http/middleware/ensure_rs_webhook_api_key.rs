use laravel::http::StatusCode;
use laravel::{
    config::Section,
    http::{Next, Request, Response, middleware},
};

use crate::config::rustfs::RustFs;

/// Accepts only RustFS webhook deliveries that carry the shared webhook token (or, during a
/// rotation, the previous one).
#[middleware]
pub async fn ensure_rs_webhook_api_key(
    config: Section<RustFs>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if !config.accepts(request.header("authorization").unwrap_or_default()) {
        laravel::abort!(StatusCode::UNAUTHORIZED);
    }

    Ok(next.run(request).await)
}
