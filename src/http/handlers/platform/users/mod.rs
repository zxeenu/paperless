pub mod impersonation_store_action;
pub mod index_page;
pub mod password_reset_link_store_action;
pub mod password_reset_store_action;
pub mod show_page;
pub mod update_action;

use crate::config::domains::Domains;
use crate::models::{Tenant, TenantUser, User};

/// Where `user`'s password links open: their first organization's domain, where they sign in, or
/// the platform domain if they belong to none.
async fn sign_in_domain(user: &User, domains: &Domains) -> laravel::Result<String> {
    let tenant_id = TenantUser::query()
        .filter(TenantUser::user_id.eq(user.id))
        .order_by(TenantUser::created_at.asc())
        .pluck(TenantUser::tenant_id)
        .await?
        .into_iter()
        .next();

    Ok(match tenant_id {
        Some(tenant_id) => Tenant::find_or_fail(tenant_id).await?.domain,
        None => domains.platform.clone(),
    })
}
