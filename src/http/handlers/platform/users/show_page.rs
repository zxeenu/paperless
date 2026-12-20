use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::inertia::{self, Page};
use laravel::routing::Bound;
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::platform::TenantOption;
use crate::http::handlers::users::access::{TenantAccess, tenant_access};
use crate::http::invitations::InvitationListItem;
use crate::models::{DocumentWorkflowParticipant, Tenant, TenantUser, User, UserCreationRequest};

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformUserPageProps {
    pub title: String,
    pub user: PlatformUser,
    pub memberships: Vec<PlatformMembership>,
    /// Invitations waiting for them to accept, soonest to expire first.
    pub invitations: Vec<PlatformUserInvitation>,
    /// Organizations the user doesn't belong to, and isn't invited to yet.
    pub tenant_options: Vec<TenantOption>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformUser {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
    pub platform_admin: bool,
    pub disabled_at: Option<String>,
    pub created_at: String,
    /// The signed-in admin's own account, which they can't disable, demote or impersonate.
    pub is_you: bool,
    /// Whether signing in asks them for a code from an authenticator app.
    pub two_factor: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformUserInvitation {
    pub organization: String,
    #[serde(flatten)]
    pub invitation: InvitationListItem,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformMembership {
    pub id: uuid::Uuid,
    pub tenant: TenantOption,
    pub joined_at: String,
    pub access: TenantAccess,
    /// Running workflows here they still have to sign, which wait on them if they're removed or
    /// disabled.
    pub pending_signatures: u64,
}

/// One user across the platform: their details, organizations, and access in each.
#[get(path = "/platform/users/{user}", group = Platform, props = PlatformUserPageProps)]
pub async fn handler(admin: Authenticated<User>, Bound(user): Bound<User>) -> laravel::Result<Page> {
    let memberships = TenantUser::query()
        .filter(TenantUser::user_id.eq(user.id))
        .with(TenantUser::tenant)
        .get()
        .await?;

    let mut items = Vec::with_capacity(memberships.len());
    for membership in &memberships {
        items.push(PlatformMembership {
            id: membership.id,
            tenant: TenantOption::from(&*membership.tenant),
            joined_at: membership.created_at.to_string(),
            access: tenant_access(membership.tenant_id, &user).await?,
            pending_signatures: DocumentWorkflowParticipant::awaiting(membership.tenant_id, user.id)
                .await?
                .len() as u64,
        });
    }
    items.sort_by(|a, b| a.tenant.name.cmp(&b.tenant.name));

    let mut taken: Vec<uuid::Uuid> = memberships.iter().map(|membership| membership.tenant_id).collect();
    let mut invitations = Vec::new();
    for invitation in UserCreationRequest::open_for(&user.email).await? {
        taken.push(invitation.tenant_id);
        invitations.push(PlatformUserInvitation {
            organization: Tenant::find_or_fail(invitation.tenant_id).await?.name,
            invitation: invitation.into(),
        });
    }
    let tenant_options = Tenant::query()
        .filter(Tenant::id.is_not_in(&taken))
        .order_by(Tenant::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|tenant| TenantOption {
            id: tenant.id,
            name: tenant.name,
            domain: tenant.domain,
        })
        .collect();

    Ok(inertia::render(
        "Platform/Users/Show",
        PlatformUserPageProps {
            title: user.name.clone(),
            user: PlatformUser {
                id: user.id,
                platform_admin: user.is_platform_admin(),
                disabled_at: user.disabled_at.as_ref().map(ToString::to_string),
                created_at: user.created_at.to_string(),
                is_you: user.id == admin.id,
                two_factor: user.has_two_factor(),
                name: user.name,
                email: user.email,
            },
            memberships: items,
            invitations,
            tenant_options,
        },
    ))
}
