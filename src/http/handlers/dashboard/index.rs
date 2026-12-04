use laravel::abort;
use laravel::http::{Next, Request, Response};
use laravel::{
    http::middleware::Throttle,
    inertia::{self, Page},
};
use route_macros::get;
use serde::Serialize;
use ts_rs::TS;

#[derive(Serialize, TS, schemars::JsonSchema)]
#[ts(export, rename = "DashboardProps")]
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

    // Pass the request to the next middleware/handler
    let response = next.run(request).await;

    Ok(response)
}

#[get(path = "/",
      group = Web,
      middleware(Throttle::per_minute(60)),
      middleware(ensure_api_key),
      props = ListProps
)]
pub async fn handler() -> Page {
    let props = ListProps {
        laravel_version: laravel::VERSION.to_string(),
        welcome_text: "Hello World I am finally here!!!!!!".to_string(),
        title: "Dashboard".to_string(),
    };

    inertia::render("Welcome", props)
}
