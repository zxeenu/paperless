use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::super::membership_tenant;
use crate::config::domains::Domains;
use crate::http::cross_domain::url_on;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::impersonation::{Handoff, issue_handoff};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct PlatformImpersonationRequest {
    /// The organization to see the user in.
    #[validate(required)]
    pub tenant_id: uuid::Uuid,
}

/// Sends the platform admin to the user's organization, signed in as them. A single-use link
/// carries the impersonation across, because each domain keeps its own sign-in.
#[post(
    path = "/platform/users/{user}/impersonation",
    group = Platform,
    body = PlatformImpersonationRequest,
    responses(StatusCode::FOUND, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    domains: laravel::config::Section<Domains>,
    Bound(target): Bound<User>,
    request: ValidRequest<PlatformImpersonationRequest>,
) -> laravel::Result<HttpResponse> {
    if target.id == admin.id {
        laravel::abort!(StatusCode::CONFLICT, "You can't impersonate yourself.");
    }
    if target.is_disabled() {
        laravel::abort!(StatusCode::CONFLICT, "Enable this user before impersonating them.");
    }

    let tenant = membership_tenant(request.tenant_id, target.id).await?;
    let current_url = request.request().url();

    let token = issue_handoff(&Handoff {
        impersonator_id: admin.id,
        user_id: target.id,
        tenant_id: tenant.id,
        return_url: url_on(
            &current_url,
            &domains.platform,
            &format!("/platform/users/{}", target.id),
        ),
    })
    .await?;

    Ok(inertia.location(url_on(
        &current_url,
        &tenant.domain,
        &format!("/impersonation/handoff/{token}"),
    )))
}
