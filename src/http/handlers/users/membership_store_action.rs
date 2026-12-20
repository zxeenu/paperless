use laravel::auth::{Authenticated, Authorizable};
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use route_macros::post;

use crate::events::workflows::WorkflowChanged;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{TenantUser, TenantUserRemoval, User, UserPolicy};
use crate::tenancy::current_tenant_id;

/// Lets someone removed from the organization back in, with the role, role assignments and direct
/// grants they had when removed. Only for former members; others are added by email.
#[post(
    path = "/users/{user}/membership",
    group = Web,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(user): Bound<User>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    if TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(
            StatusCode::CONFLICT,
            crate::tr!("users.alreadyBelongsToThe", name = user.name)
        );
    }
    let removal = TenantUserRemoval::latest(tenant_id, user.id)
        .await?
        .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;

    TenantUser::reactivate(&removal, viewer.id).await?;
    WorkflowChanged::announce_for_signatory(tenant_id, user.id).await;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.isAMemberAgain", user = user.name)),
        )
        .back())
}
