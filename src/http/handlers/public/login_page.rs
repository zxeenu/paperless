use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::models::Tenant;
use laravel::http::Request;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

#[derive(Serialize, schemars::JsonSchema)]
pub struct LoginPageProps {
    /// The organization served at this host, so people know whose sign-in page this is.
    /// `None` on the platform domain.
    pub organization_name: Option<String>,
    pub logo_url: Option<String>,
}

#[get(
    path = "/login",
    group = Web,
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership),
    props = LoginPageProps
)]
#[laravel::auth::page(login)]
pub async fn handler(request: Request) -> laravel::Result<Page> {
    let tenant = Tenant::for_host(&request.host()).await?;

    Ok(inertia::render(
        "Login",
        LoginPageProps {
            organization_name: tenant.as_ref().map(|tenant| tenant.name.clone()),
            logo_url: tenant.as_ref().and_then(Tenant::logo_url),
        },
    ))
}
