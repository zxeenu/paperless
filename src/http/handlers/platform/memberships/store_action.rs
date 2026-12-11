use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::routing::Bound;
use laravel::validation::{InvalidInput, ValidRequest};
use route_macros::post;

use crate::events::workflows::WorkflowChanged;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Tenant, TenantUser, User, UserLog};

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct AddMembershipRequest {
    #[validate(required)]
    pub tenant_id: uuid::Uuid,
}

/// Adds the user to an organization.
#[post(
    path = "/platform/users/{user}/memberships",
    group = Platform,
    body = AddMembershipRequest,
    responses(StatusCode::FOUND, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    admin: Authenticated<User>,
    inertia: Inertia,
    Bound(user): Bound<User>,
    request: ValidRequest<AddMembershipRequest>,
) -> laravel::Result<HttpResponse> {
    let mut errors = InvalidInput::new();

    let Some(tenant) = Tenant::find(request.tenant_id).await? else {
        errors.add("tenant_id", "Choose an organization.");
        return Err(errors.into());
    };
    if TenantUser::is_member(tenant.id, user.id).await? {
        errors.add("tenant_id", "They already belong to this organization.");
        return Err(errors.into());
    }

    create!(TenantUser {
        tenant_id: tenant.id,
        user_id: user.id,
        role: "member",
    })
    .await?;
    UserLog::record(user.id, Some(tenant.id), Some(admin.id), "membership.added", None).await?;
    WorkflowChanged::announce_for_signatory(tenant.id, user.id).await;

    Ok(inertia
        .flash(
            "message",
            Message::info(format!("{} now belongs to {}.", user.name, tenant.name)),
        )
        .back())
}
