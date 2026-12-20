use laravel::auth::{Authenticated, Authorizable};
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::create;
use laravel::validation::ValidRequest;
use route_macros::post;

use super::{SaveRoleRequest, ensure_allowed, ensure_name_is_free};
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{Role, RolePolicy, User};
use crate::tenancy::CurrentTenant;

/// Creates a role granting the chosen permissions.
#[post(
    path = "/roles",
    group = Web,
    body = SaveRoleRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    user: Authenticated<User>,
    CurrentTenant(tenant): CurrentTenant,
    inertia: Inertia,
    request: ValidRequest<SaveRoleRequest>,
) -> laravel::Result<HttpResponse> {
    user.authorize(RolePolicy::manage, ()).await?;

    let name = request.name.trim().to_string();

    ensure_name_is_free(tenant.id, &name, None).await?;
    ensure_allowed(tenant.id, &request.permissions).await?;

    let role = create!(Role {
        tenant_id: tenant.id,
        name: name,
        description: request
            .description
            .clone()
            .filter(|description| !description.trim().is_empty()),
    })
    .await?;

    role.sync_permissions(&request.permissions, user.id).await?;

    Ok(inertia
        .flash(
            "message",
            Message::info(crate::tr!("users.theRoleWasCreated", role = role.name)),
        )
        .back())
}
