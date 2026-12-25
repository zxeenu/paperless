use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::http::Query;
use laravel::inertia::{self, Page};
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::platform::TenantOption;
use crate::models::{Role, RoleAssignment, Tenant, TenantUser, User};

#[laravel::query]
#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformUsersQuery {
    #[default = 1]
    #[validate(min_value(1))]
    pub page: u64,
    /// Matches the user's name or email.
    #[default]
    #[validate(max_length(100))]
    pub search: String,
    /// Only members of this organization.
    pub tenant_id: Option<uuid::Uuid>,
    /// Only those holding an organization's Admin role: the chosen organization's, or any.
    #[default]
    pub admins: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformUsersPageProps {
    pub title: String,
    pub users: Vec<PlatformUserListItem>,
    pub filters: PlatformUsersQuery,
    /// Every organization, for the organization filter.
    pub tenant_options: Vec<TenantOption>,
    pub current_page: u64,
    pub last_page: u64,
    pub per_page: u64,
    pub total: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct PlatformUserListItem {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
    pub platform_admin: bool,
    pub disabled: bool,
    /// The organizations the user belongs to, by name.
    pub tenants: Vec<UserTenant>,
    pub created_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct UserTenant {
    pub name: String,
    /// Whether they hold the organization's Admin role.
    pub admin: bool,
}

/// Every user on the platform, alphabetically, with the organizations they belong to.
#[get(path = "/platform/users", group = Platform, props = PlatformUsersPageProps, query = PlatformUsersQuery)]
pub async fn handler(_admin: Authenticated<User>, Query(filters): Query<PlatformUsersQuery>) -> laravel::Result<Page> {
    let search = filters.search.trim();

    let members = match filters.tenant_id {
        Some(tenant_id) => Some(
            TenantUser::query()
                .filter(TenantUser::tenant_id.eq(tenant_id))
                .pluck(TenantUser::user_id)
                .await?,
        ),
        None => None,
    };

    // Who holds an Admin role, and where: every organization's, or the filtered one's.
    let admin_roles = Role::unscoped()
        .filter(Role::name.eq(Role::ADMIN) & Role::deleted_at.is_null())
        .filter(filters.tenant_id.map(|tenant_id| Role::tenant_id.eq(tenant_id)))
        .pluck(Role::id)
        .await?;
    // Across organizations, for platform admins.
    let admin_assignments = RoleAssignment::unscoped().filter(
        RoleAssignment::role_id.is_in(&admin_roles)
            & RoleAssignment::deactivated_at.is_null()
            & RoleAssignment::deleted_at.is_null()
            & (RoleAssignment::expires_at.is_null() | RoleAssignment::expires_at.gt(laravel::now())),
    );
    let admins = match filters.admins {
        true => Some(admin_assignments.clone().pluck(RoleAssignment::user_id).await?),
        false => None,
    };

    let paginator = User::query()
        .filter((!search.is_empty()).then(|| User::name.contains(search) | User::email.contains(search)))
        .filter(members.as_ref().map(|members| User::id.is_in(members)))
        .filter(admins.as_ref().map(|admins| User::id.is_in(admins)))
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
        .filter(TenantUser::user_id.is_in(&user_ids))
        .with(TenantUser::tenant)
        .get()
        .await?;
    let administers: Vec<(uuid::Uuid, uuid::Uuid)> = admin_assignments
        .filter(RoleAssignment::user_id.is_in(&user_ids))
        .get()
        .await?
        .into_iter()
        .map(|assignment| (assignment.user_id, assignment.tenant_id))
        .collect();

    let users = users
        .into_iter()
        .map(|user| {
            let mut tenants: Vec<UserTenant> = memberships
                .iter()
                .filter(|membership| membership.user_id == user.id)
                .map(|membership| UserTenant {
                    name: membership.tenant.name.clone(),
                    admin: administers.contains(&(user.id, membership.tenant_id)),
                })
                .collect();
            tenants.sort_by(|one, other| one.name.cmp(&other.name));

            PlatformUserListItem {
                id: user.id,
                platform_admin: user.is_platform_admin(),
                disabled: user.is_disabled(),
                tenants,
                created_at: user.created_at.to_string(),
                name: user.name,
                email: user.email,
            }
        })
        .collect();

    Ok(inertia::render(
        "Platform/Users/Index",
        PlatformUsersPageProps {
            title: "All users".to_string(),
            users,
            filters,
            tenant_options: Tenant::query()
                .order_by(Tenant::name.asc())
                .get()
                .await?
                .iter()
                .map(TenantOption::from)
                .collect(),
            current_page,
            last_page,
            per_page,
            total,
        },
    ))
}
