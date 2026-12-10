use laravel::http::StatusCode;
use laravel::http::{Next, Request, Response, middleware};

/// Hides a route in production, as if it didn't exist: for development aids such as the API docs.
#[middleware]
pub async fn ensure_not_production(request: Request, next: Next) -> laravel::Result<Response> {
    if laravel::config().app.env.is_production() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    Ok(next.run(request).await)
}
