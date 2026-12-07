use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::config::domains::Domains;
use crate::http::cross_domain::url_on;
use crate::impersonation::IMPERSONATOR_SESSION_KEY;
use crate::models::{PermissionName, Tenant, TenantUser, User};
use crate::tenancy::is_platform_only;

pub struct HandleInertiaRequests;

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct SharedPageProps {
    pub name: String,
    pub status: Option<String>,
    pub environment: String,
    /// The signed-in user, whose `users.{id}` channel carries their notifications.
    pub user_id: Option<laravel::db::sqlx::types::uuid::Uuid>,
    pub user_name: Option<String>,
    /// The organization being viewed, whose `tenants.{id}.documents` channel carries document changes.
    pub tenant_id: Option<laravel::db::sqlx::types::uuid::Uuid>,
    /// The real user's name, while they act as `user_id`.
    pub impersonator_name: Option<String>,
    /// Whether to offer the Users page; mirrors `UserPolicy::view_any`.
    pub can_view_users: bool,
    /// Whether to offer the Roles page; mirrors `RolePolicy::manage`.
    pub can_manage_roles: bool,
    /// Whether this host serves only the platform admin pages, so the tenant pages are left out.
    pub on_platform: bool,
    /// Where platform admins manage every tenant's users; `None` for everyone else.
    pub platform_url: Option<String>,
}

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let environment = &laravel::config().app.env.to_string();
        let user: Option<User> = request.user().await?;

        // Shared props are built before route middleware such as `identify_tenant` runs, so the
        // tenant is looked up from the host here rather than read from the request context.
        let tenant_id = match &user {
            Some(user) => member_tenant_id(&request.host().to_lowercase(), user).await?,
            None => None,
        };

        // The policy reads the tenant from the request context, which isn't set yet.
        let held = match (&user, tenant_id) {
            (Some(user), Some(tenant_id)) => user.held_permissions(tenant_id).await?,
            _ => Vec::new(),
        };

        let impersonator_id = request
            .session()
            .ok()
            .and_then(|session| session.get::<laravel::db::sqlx::types::uuid::Uuid>(IMPERSONATOR_SESSION_KEY));
        let impersonator_name = match impersonator_id {
            Some(id) => User::find(id).await?.map(|user| user.name),
            None => None,
        };

        let platform_domain = &laravel::config().section::<Domains>().platform.clone();
        let on_platform = is_platform_only(&request.host()).await?;
        let platform_url = user
            .as_ref()
            .filter(|user| user.is_platform_admin())
            .map(|_| url_on(&request.url(), platform_domain, "/platform/users"));

        Ok(props! {
            name => laravel::config().app.name.clone(),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
            environment => environment,
            user_id => user.as_ref().map(|user| user.id),
            user_name => user.as_ref().map(|user| user.name.clone()),
            tenant_id => tenant_id,
            impersonator_name => impersonator_name,
            can_view_users => held.contains(&PermissionName::ViewUsers),
            can_manage_roles => held.contains(&PermissionName::ManageRoles),
            on_platform => on_platform,
            platform_url => platform_url
        })
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}

/// The organization at `domain`, but only when the user is one of its members.
async fn member_tenant_id(domain: &str, user: &User) -> laravel::Result<Option<laravel::db::sqlx::types::uuid::Uuid>> {
    let Some(tenant_id) = Tenant::query()
        .filter(Tenant::domain.eq(domain))
        .pluck(Tenant::id)
        .await?
        .into_iter()
        .next()
    else {
        return Ok(None);
    };

    let member = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.eq(user.id))
        .exists()
        .await?;

    Ok(member.then_some(tenant_id))
}
