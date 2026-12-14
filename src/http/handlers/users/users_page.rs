use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::http::StatusCode;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::{NotificationSettingPolicy, TenantUser, User, UserCreationRequest, UserPolicy, UserRole};
use crate::tenancy::current_tenant_id;

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct UsersQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Matches the user's name or email.
    #[default]
    #[validate(max_length(100))]
    pub search: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct UsersPageProps {
    pub title: String,
    pub users: Vec<UserListItem>,
    /// Invitations waiting to be accepted; empty unless the viewer may add people.
    pub invitations: Vec<InvitationListItem>,
    pub filters: UsersQuery,
    /// Whether the viewer may impersonate the users listed.
    pub can_impersonate: bool,
    /// Whether the viewer may open users' access pages.
    pub can_manage_access: bool,
    /// Whether the viewer may add, edit and remove members.
    pub can_manage_users: bool,
    /// See what was sent to members: `NotificationSettingPolicy::manage`.
    pub can_view_notifications: bool,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

/// What the viewer may do with the member, from the policies its actions are authorized by.
#[derive(Serialize, schemars::JsonSchema)]
pub struct UserAbilities {
    /// Edit their details and send them a password reset: `UserPolicy::update_member`.
    pub update: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct UserListItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
    /// The user's role in this organization.
    pub role: String,
    pub platform_admin: bool,
    pub joined_at: String,
    /// The signed-in user's own row, who can't impersonate themselves.
    pub is_you: bool,
    pub can: UserAbilities,
    /// Why the viewer can't impersonate this user, or `null` when they can. Only filled in when
    /// the viewer may impersonate at all.
    pub impersonation_refusal: Option<String>,
    /// Whether signing in asks them for a code from an authenticator app.
    pub two_factor: bool,
}

/// An invitation waiting to be accepted, known only by its email until then.
#[derive(Serialize, schemars::JsonSchema)]
pub struct InvitationListItem {
    pub id: uuid::Uuid,
    pub email: String,
    pub invited_at: String,
    pub expires_at: String,
}

/// The organization's members, alphabetically, and the invitations waiting to be accepted.
#[get(path = "/users", group = Web, props = UsersPageProps, query = UsersQuery)]
pub async fn handler(viewer: Authenticated<User>, Query(filters): Query<UsersQuery>) -> laravel::Result<Page> {
    viewer.authorize(UserPolicy::view_any, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    let search = filters.search.trim();

    let member_ids = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id))
        .pluck(TenantUser::user_id)
        .await?;

    let paginator = User::query()
        .filter(User::id.is_in(&member_ids))
        .filter((!search.is_empty()).then(|| User::name.contains(search) | User::email.contains(search)))
        .order_by(User::name.asc())
        .order_by(User::id.asc())
        .paginate(25)
        .await?;

    let current_page = paginator.current_page();
    let last_page = paginator.last_page();
    let per_page = paginator.per_page();
    let total = paginator.total();
    let users = paginator.into_items();

    let user_ids: Vec<uuid::Uuid> = users.iter().map(|user| user.id).collect();
    let all_memberships = TenantUser::query()
        .filter(TenantUser::user_id.is_in(&user_ids))
        .get()
        .await?;

    let can_impersonate = viewer.can(UserPolicy::impersonate, ()).await?;
    let mut refusals = Vec::with_capacity(users.len());
    let mut abilities = Vec::with_capacity(users.len());
    for user in &users {
        abilities.push(UserAbilities {
            update: viewer.can(UserPolicy::update_member, user).await?,
        });
        refusals.push(if can_impersonate {
            viewer.impersonation_refusal(user, tenant_id).await?.map(str::to_string)
        } else {
            None
        });
    }

    let users = users
        .into_iter()
        .zip(refusals)
        .zip(abilities)
        .filter_map(|((user, impersonation_refusal), can)| {
            let memberships: Vec<&TenantUser> = all_memberships
                .iter()
                .filter(|membership| membership.user_id == user.id)
                .collect();
            let membership = memberships
                .iter()
                .find(|membership| membership.tenant_id == tenant_id)?;

            Some(UserListItem {
                id: user.id,
                is_you: user.id == viewer.id,
                can,
                impersonation_refusal,
                two_factor: user.has_two_factor(),
                platform_admin: user.role == UserRole::PlatformAdmin,
                role: membership.role.clone(),
                joined_at: membership.created_at.to_string(),
                name: user.name,
                email: user.email,
            })
        })
        .collect();

    let can_manage_users = viewer.can(UserPolicy::manage, ()).await?;
    let invitations = if can_manage_users {
        UserCreationRequest::open_in(tenant_id)
            .await?
            .into_iter()
            .map(|invitation| InvitationListItem {
                id: invitation.id,
                invited_at: invitation.created_at.to_string(),
                expires_at: invitation.expires_at.to_string(),
                email: invitation.email,
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(inertia::render(
        "Users/Index",
        UsersPageProps {
            title: "Users".to_string(),
            users,
            invitations,
            filters,
            can_impersonate,
            can_manage_access: viewer.can(UserPolicy::manage_access, ()).await?,
            can_manage_users,
            can_view_notifications: viewer.can(NotificationSettingPolicy::manage, ()).await?,
            current_page,
            last_page,
            per_page,
            total,
        },
    ))
}
