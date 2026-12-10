use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::validation::ValidRequest;
use route_macros::post;

use super::StoreLogoRequest;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, TenantPolicy, User};
use crate::tenancy::current_tenant_id;

/// Uploads the organization's logo, replacing the one it had.
#[post(
    path = "/organization/logo",
    group = Web,
    responses(302, 403, 422),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<StoreLogoRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(TenantPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
    Tenant::find_or_fail(tenant_id)
        .await?
        .replace_logo(&request.logo, &user)
        .await?;

    Ok(inertia.flash("message", Message::info("The logo was updated.")).back())
}
