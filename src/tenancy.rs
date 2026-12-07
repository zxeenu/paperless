use laravel::context;
use laravel::db::sqlx::types::uuid;

use crate::config::domains::Domains;
use crate::models::Tenant;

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
