use laravel::abort;
use laravel::http::{Next, Request, Response};
use laravel::{
    http::middleware::Throttle,
    inertia::{self, Page},
};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct DashboardPageProps {
    pub title: String,
}

// NOTE: HOW TO USE INLINE MIDDLEWARE

#[laravel::http::middleware]
async fn ensure_api_key(request: Request, next: Next) -> laravel::Result<Response> {
    if request.header("X-API-Key") == Some("secret") {
        abort!(422)
    }

    // Pass the request to the next middleware/handler
    let response = next.run(request).await;

    Ok(response)
}

#[get(path = "/",
      group = Web,
      middleware(Throttle::per_minute(60)),
      middleware(ensure_api_key),
      props = DashboardPageProps
)]
#[laravel::auth::page(home)]
pub async fn handler() -> Page {
    // Placeholder: the overview has no data yet.
    let props = DashboardPageProps {
        title: "Overview".to_string(),
    };

    inertia::render("Overview", props)
}
