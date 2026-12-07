use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct LandingPageProps {}

#[get(
    path = "/",
    group = Web,
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LandingPageProps
)]
pub async fn handler() -> Page {
    let props = LandingPageProps {};

    inertia::render("Landing", props)
}
