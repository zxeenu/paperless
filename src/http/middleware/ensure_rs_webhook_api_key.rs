use laravel::http::StatusCode;
use laravel::{
    config::Section,
    http::{Next, Request, Response, middleware},
};

use crate::config::rustfs::RustFs;

/// Accepts only RustFS webhook deliveries that carry the shared webhook token.
#[middleware]
pub async fn ensure_rs_webhook_api_key(
    config: Section<RustFs>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let authorization = request.header("authorization").unwrap_or_default();

    if authorization != format!("Bearer {}", config.webhook_token) {
        laravel::abort!(StatusCode::UNAUTHORIZED);
    }

    Ok(next.run(request).await)
}
