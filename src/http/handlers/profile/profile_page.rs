use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::{PermissionName, Tenant, TenantUser, User};
use crate::tenancy::current_tenant_id;

#[derive(Serialize, schemars::JsonSchema)]
pub struct ProfilePageProps {
    pub title: String,
    pub user: ProfileUser,
    /// The organization being viewed, which the abilities apply to.
    pub organization: ProfileOrganization,
    /// Every organization the user belongs to, by name.
    pub organizations: Vec<String>,
    /// What the user can do in this organization, and why.
    pub abilities: Vec<Ability>,
    /// What the user can't do here, so they know what to ask for.
    pub missing: Vec<MissingAbility>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ProfileUser {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
    pub email_verified: bool,
    pub platform_admin: bool,
    pub joined_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ProfileOrganization {
    pub name: String,
    pub domain: String,
    pub joined_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct Ability {
    pub permission: PermissionName,
    pub label: String,
    pub description: String,
    pub sources: Vec<AbilitySource>,
}

/// Where an ability comes from.
#[derive(Serialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AbilitySource {
    /// Platform admins can do everything.
    PlatformAdmin,
    Role {
        name: String,
        expires_at: Option<String>,
    },
    Direct {
        expires_at: Option<String>,
    },
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct MissingAbility {
    pub permission: PermissionName,
    pub label: String,
    pub description: String,
}

/// The signed-in user's details, and what they can do in this organization.
#[get(path = "/profile", group = Web, props = ProfilePageProps)]
pub async fn handler(user: Authenticated<User>) -> laravel::Result<Page> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    let tenant = Tenant::find_or_fail(tenant_id).await?;

    let memberships = TenantUser::query()
        .filter(TenantUser::user_id.eq(user.id))
        .with(TenantUser::tenant)
        .get()
        .await?;
    let joined_at = memberships
        .iter()
        .find(|membership| membership.tenant_id == tenant_id)
        .map(|membership| membership.created_at.to_string())
        .unwrap_or_default();
    let mut organizations: Vec<String> = memberships
        .iter()
        .map(|membership| membership.tenant.name.clone())
        .collect();
    organizations.sort();

    let held = user.held_permissions(tenant_id).await?;
    let grants = user.active_grants(tenant_id).await?;

    let abilities = held
        .iter()
        .map(|&permission| {
            let mut sources: Vec<AbilitySource> = Vec::new();
            if user.is_platform_admin() {
                sources.push(AbilitySource::PlatformAdmin);
            }
            sources.extend(
                grants
                    .iter()
                    .filter(|grant| grant.permission == permission)
                    .map(|grant| {
                        let expires_at = grant.expires_at.as_ref().map(ToString::to_string);
                        match &grant.role {
                            Some(name) => AbilitySource::Role {
                                name: name.clone(),
                                expires_at,
                            },
                            None => AbilitySource::Direct { expires_at },
                        }
                    }),
            );

            Ability {
                permission,
                label: permission.label().to_string(),
                description: permission.description().to_string(),
                sources,
            }
        })
        .collect();

    let missing = PermissionName::ALL
        .into_iter()
        .filter(|permission| !held.contains(permission))
        .map(|permission| MissingAbility {
            permission,
            label: permission.label().to_string(),
            description: permission.description().to_string(),
        })
        .collect();

    Ok(inertia::render(
        "Profile/Show",
        ProfilePageProps {
            title: "Profile".to_string(),
            user: ProfileUser {
                id: user.id,
                name: user.name.clone(),
                email: user.email.clone(),
                email_verified: user.email_verified_at.is_some(),
                platform_admin: user.is_platform_admin(),
                joined_at: user.created_at.to_string(),
            },
            organization: ProfileOrganization {
                name: tenant.name,
                domain: tenant.domain,
                joined_at,
            },
            organizations,
            abilities,
            missing,
        },
    ))
}
