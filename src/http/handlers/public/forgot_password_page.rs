use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::Tenant;
use crate::tenancy::CurrentTenant;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct ForgotPasswordPageProps {
    /// The organization served at this host, whose members can reset their password here.
    /// `None` on the platform domain.
    pub organization_name: Option<String>,
    pub logo_url: Option<String>,
}

/// Asks for an email address to send a password reset link to.
#[get(
    path = "/forgot-password",
    group = Web,
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = ForgotPasswordPageProps
)]
pub async fn handler(tenant: Option<CurrentTenant>) -> laravel::Result<Page> {
    let tenant = tenant.map(|CurrentTenant(tenant)| tenant);

    Ok(inertia::render(
        "ForgotPassword",
        ForgotPasswordPageProps {
            organization_name: tenant.as_ref().map(|tenant| tenant.name.clone()),
            logo_url: tenant.as_ref().and_then(Tenant::logo_url),
        },
    ))
}
