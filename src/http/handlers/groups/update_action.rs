use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::patch;

use super::SaveGroupRequest;
use crate::http::middleware::EnsureTenantOwnership;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Group, GroupPolicy, User};

/// Renames a group, and changes its members and who may share with it.
#[patch(
    path = "/groups/{group}",
    group = Web,
    body = SaveGroupRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND),
    middleware(forbid_impersonation),
    middleware(EnsureTenantOwnership::<Group>::new())
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    Bound(mut group): Bound<Group>,
    request: ValidRequest<SaveGroupRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(GroupPolicy::manage, ()).await?;

    if group.deleted_at.is_some() {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    request.ensure_valid(group.tenant_id, Some(group.id)).await?;

    db::transaction(async |_| {
        group
            .update()
            .name(request.name.trim())
            .description(request.description())
            .await?;

        group.sync_members(&request.member_ids).await?;
        group.sync_share_grants(&request.sharer_ids).await
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.theGroupWasSaved", group = group.name)),
        )
        .back())
}
