use std::collections::HashSet;

use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::{TenantUserRemoval, User, UserCreationRequest, UserPolicy};
use crate::tenancy::CurrentTenant;

#[derive(Serialize, schemars::JsonSchema)]
pub struct RemovedUsersPageProps {
    pub title: String,
    pub users: Vec<RemovedUser>,
    /// Whether the viewer may invite them back: `UserPolicy::manage`.
    pub can_reactivate: bool,
}

/// Someone removed from the organization who isn't a member again.
#[derive(Serialize, schemars::JsonSchema)]
pub struct RemovedUser {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
    pub removed_at: String,
    /// Who removed them; `None` once that account is gone.
    pub removed_by: Option<String>,
    /// Whether they have an invitation waiting to be accepted.
    pub invited: bool,
    /// Their account is disabled, so they couldn't sign in even if let back in.
    pub disabled: bool,
    /// Roles and direct grants the removal switched off, which they get back by accepting an
    /// invitation to reactivate them.
    pub roles_to_restore: u64,
    pub grants_to_restore: u64,
}

/// The organization's former members, most recently removed first, for whoever may see its users.
#[get(path = "/users/removed", group = Web, props = RemovedUsersPageProps)]
pub async fn handler(viewer: Authenticated<User>, CurrentTenant(tenant): CurrentTenant) -> laravel::Result<Page> {
    viewer.authorize(UserPolicy::view_any, ()).await?;

    let invited: HashSet<String> = UserCreationRequest::open_in(tenant.id)
        .await?
        .into_iter()
        .map(|invitation| invitation.email)
        .collect();

    let mut users = Vec::new();
    for removal in TenantUserRemoval::former_members(tenant.id).await? {
        users.push(RemovedUser {
            id: removal.user_id,
            name: removal.user.name.clone(),
            email: removal.user.email.clone(),
            removed_at: removal.removed_at.to_string(),
            removed_by: removal.removed_by_user.as_ref().map(|user| user.name.clone()),
            invited: invited.contains(&removal.user.email),
            disabled: removal.user.is_disabled(),
            roles_to_restore: removal.roles_taken().count().await?,
            grants_to_restore: removal.grants_taken().count().await?,
        });
    }

    Ok(inertia::render(
        "Users/Removed",
        RemovedUsersPageProps {
            title: "Removed users".to_string(),
            users,
            can_reactivate: viewer.can(UserPolicy::manage, ()).await?,
        },
    ))
}
