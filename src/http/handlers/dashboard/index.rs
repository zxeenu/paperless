use laravel::abort;
use laravel::http::{Next, Request, Response, middleware::Throttle};
use laravel::inertia;
use laravel::inertia::Page;
use route_macros::get;
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, rename = "DashboardPageProps")]
pub struct ListProps {
    pub laravel_version: String,
    pub welcome_text: String,
    pub title: String,
}

// NOTE: HOW TO USE INLINE MIDDLEWARE

#[laravel::http::middleware]
async fn ensure_api_key(request: Request, next: Next) -> laravel::Result<Response> {
    if request.header("X-API-Key") != Some("secret") {
        abort!(599)
    }

    // Pass the request to the next middleware/handler.
    let response = next.run(request).await;

    Ok(response)
}

#[get(
    path = "/",
    group = Web,
    response = ListProps,
    middleware(Throttle::per_minute(60)),
    middleware(ensure_api_key)
)]
pub async fn handler() -> laravel::Result<Page> {
    let props = ListProps {
        laravel_version: laravel::VERSION.to_string(),
        welcome_text: "Hello World I am finally here!!!!!!".to_string(),
        title: "Dashboard".to_string(),
    };

    Ok(inertia::render("Welcome", props))
}
