use laravel::inertia;
use laravel::prelude::*;
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::public::login_page;
use crate::http::middleware::ensure_tenant_membership::ensure_tenant_membership;
use crate::http::middleware::ensure_two_factor::ensure_two_factor;
use crate::models::Tenant;
use crate::tenancy::CurrentTenant;
use crate::two_factor;

#[derive(Serialize, schemars::JsonSchema)]
pub struct TwoFactorChallengePageProps {
    /// The organization served at this host, as on the sign-in page. `None` on the platform domain.
    pub organization_name: Option<String>,
    pub logo_url: Option<String>,
}

/// Asks for the code once the password was right. Without a password step in progress (or one
/// too long ago), it's back to the sign-in page.
#[get(
    path = "/two-factor-challenge",
    group = Web,
    responses(StatusCode::OK, StatusCode::FOUND),
    middleware(laravel::auth::RedirectIfAuthenticated),
    without_middleware(laravel::auth::Authenticate, ensure_tenant_membership, ensure_two_factor),
    props = TwoFactorChallengePageProps
)]
pub async fn handler(session: Session, tenant: Option<CurrentTenant>) -> laravel::Result<Response> {
    if two_factor::pending(&session).await?.is_none() {
        return Ok(Redirect::to(login_page::path()).into_response());
    }

    let tenant = tenant.map(|CurrentTenant(tenant)| tenant);

    Ok(inertia::render(
        "TwoFactorChallenge",
        TwoFactorChallengePageProps {
            organization_name: tenant.as_ref().map(|tenant| tenant.name.clone()),
            logo_url: tenant.as_ref().and_then(Tenant::logo_url),
        },
    )
    .into_response())
}
