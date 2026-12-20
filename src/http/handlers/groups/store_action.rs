use laravel::auth::{Authenticated, Authorizable};
use laravel::db;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::SaveGroupRequest;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Group, GroupPolicy, User};
use crate::tenancy::current_tenant_id;

/// Creates a group with its members and the people who may share with it.
#[post(
    path = "/groups",
    group = Web,
    body = SaveGroupRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    inertia: Inertia,
    request: ValidRequest<SaveGroupRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(GroupPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    request.ensure_valid(tenant_id, None).await?;

    let group = db::transaction(async |_| {
        let group = create!(Group {
            tenant_id: tenant_id,
            name: request.name.trim(),
            description: request.description(),
        })
        .await?;

        group.sync_members(&request.member_ids).await?;
        group.sync_share_grants(&request.sharer_ids).await?;

        Ok(group)
    })
    .await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.theGroupWasCreated", group = group.name)),
        )
        .back())
}
