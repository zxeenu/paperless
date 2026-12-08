use laravel::context;
use laravel::db::sqlx::types::uuid;

use crate::config::domains::Domains;
use crate::models::{Tenant, TenantUser, User};

pub fn current_tenant_id() -> Option<uuid::Uuid> {
    context::get_hidden("tenant_id")
}

/// Whether `host` serves only the platform admin pages. The platform domain may also be a
/// tenant's domain, as in local development, and then it serves that tenant's pages as usual.
pub async fn is_platform_only(host: &str) -> laravel::Result<bool> {
    if !host.eq_ignore_ascii_case(&laravel::config().section::<Domains>().platform) {
        return Ok(false);
    }

    Ok(!Tenant::query()
        .filter(Tenant::domain.eq(host.to_lowercase()))
        .exists()
        .await?)
}

/// Whether `user` may sign in at `host`: members at their organization's domain, and platform
/// admins at the platform domain.
pub async fn may_sign_in_at(user: &User, host: &str) -> laravel::Result<bool> {
    if user.is_platform_admin() && host.eq_ignore_ascii_case(&laravel::config().section::<Domains>().platform) {
        return Ok(true);
    }

    match Tenant::for_host(host).await? {
        Some(tenant) => TenantUser::is_member(tenant.id, user.id).await,
        None => Ok(false),
    }
}
