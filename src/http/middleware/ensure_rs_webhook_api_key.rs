use laravel::http::StatusCode;
use laravel::{
    config::Section,
    http::{Next, Request, Response, middleware},
};
use subtle::ConstantTimeEq;

use crate::config::rustfs::RustFs;

/// Accepts only RustFS webhook deliveries that carry the shared webhook token.
#[middleware]
pub async fn ensure_rs_webhook_api_key(
    config: Section<RustFs>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let authorization = request.header("authorization").unwrap_or_default();
    let expected = format!("Bearer {}", config.webhook_token);

    // In constant time, so how long a refusal takes can't reveal how much of a guess was right.
    if !bool::from(authorization.as_bytes().ct_eq(expected.as_bytes())) {
        laravel::abort!(StatusCode::UNAUTHORIZED);
    }

    Ok(next.run(request).await)
}
