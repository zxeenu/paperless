use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use super::access::{TenantAccess, tenant_access};
use crate::models::{TenantUser, User, UserPolicy};
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct UserAccessPageProps {
    pub title: String,
    pub user: AccessUser,
    pub access: TenantAccess,
    /// Whether the viewer may delete access, which only platform admins can.
    pub can_delete: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct AccessUser {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
}

/// A member's roles and direct permissions, for assigning, changing and revoking them.
#[get(path = "/users/{user}/access", group = Web, props = UserAccessPageProps)]
pub async fn handler(viewer: Authenticated<User>, Bound(user): Bound<User>) -> laravel::Result<Page> {
    viewer.authorize(UserPolicy::manage_access, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;

    if !TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    Ok(inertia::render(
        "Users/Access",
        UserAccessPageProps {
            title: format!("{}'s access", user.name),
            access: tenant_access(tenant_id, &user).await?,
            user: AccessUser {
                id: user.id,
                name: user.name,
                email: user.email,
            },
            can_delete: viewer.can(UserPolicy::delete_access, ()).await?,
        },
    ))
}
