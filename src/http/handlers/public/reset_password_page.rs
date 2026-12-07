use laravel::inertia::{self, Page};
use laravel::prelude::*;
use route_macros::get;
use serde::Serialize;

use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct ResetLink {
    #[default]
    pub email: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ResetPasswordPageProps {
    pub token: String,
    pub email: String,
}

/// Where a password reset email leads: a form to choose a new password.
#[get(
    path = "/reset-password/{token}",
    group = Web,
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = ResetPasswordPageProps,
    query = ResetLink
)]
#[laravel::auth::page(reset_password)]
pub async fn handler(Params(token): Params<String>, Query(ResetLink { email }): Query<ResetLink>) -> Page {
    inertia::render("ResetPassword", ResetPasswordPageProps { token, email })
}
