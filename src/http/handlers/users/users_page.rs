use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::models::{TenantUser, User, UserRole};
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
    pub filters: UsersQuery,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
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
}

/// The organization's members, alphabetically.
#[get(path = "/users", group = Web, props = UsersPageProps, query = UsersQuery)]
pub async fn handler(viewer: Authenticated<User>, Query(filters): Query<UsersQuery>) -> laravel::Result<Page> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(500))?;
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
    let memberships = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.is_in(&user_ids))
        .get()
        .await?;

    let users = users
        .into_iter()
        .filter_map(|user| {
            let membership = memberships.iter().find(|membership| membership.user_id == user.id)?;

            Some(UserListItem {
                id: user.id,
                is_you: user.id == viewer.id,
                platform_admin: user.role == UserRole::PlatformAdmin,
                role: membership.role.clone(),
                joined_at: membership.created_at.to_string(),
                name: user.name,
                email: user.email,
            })
        })
        .collect();

    Ok(inertia::render(
        "Users/Index",
        UsersPageProps {
            title: "Users".to_string(),
            users,
            filters,
            current_page,
            last_page,
            per_page,
            total,
        },
    ))
}
