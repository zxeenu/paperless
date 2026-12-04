use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct LoginPageProps {}

#[get(
    path = "/login",
    group = Web,
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LoginPageProps
)]
#[laravel::auth::page(login)]
pub async fn handler() -> Page {
    let props = LoginPageProps {};

    inertia::render("Login", props)
}
