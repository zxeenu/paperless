pub mod impersonation_store_action;
pub mod index_page;
pub mod log_page;
pub mod password_reset_link_store_action;
pub mod password_reset_store_action;
pub mod show_page;
pub mod two_factor_destroy_action;
pub mod update_action;

use crate::config::domains::Domains;
use crate::models::{Tenant, TenantUser, User, UserCreationRequest};

/// Where `user`'s password links open: their first organization's domain, where they sign in, or
/// the platform domain for a platform admin in none, or else that of one they're invited to. `Err` says why a link would be no use, so the
/// admin fixes that first.
async fn reset_link_domain(user: &User, domains: &Domains) -> laravel::Result<Result<String, String>> {
    if user.is_disabled() {
        return Ok(Err(format!(
            "{}'s account is disabled, so they couldn't sign in with a new password. Enable the account first, then reset the password.",
            user.name
        )));
    }

    let mut tenant_id = TenantUser::query()
        .filter(TenantUser::user_id.eq(user.id))
        .order_by(TenantUser::created_at.asc())
        .pluck(TenantUser::tenant_id)
        .await?
        .into_iter()
        .next();
    if tenant_id.is_none() && !user.is_platform_admin() {
        tenant_id = UserCreationRequest::open_for(&user.email)
            .await?
            .first()
            .map(|invitation| invitation.tenant_id);
    }

    Ok(match tenant_id {
        Some(tenant_id) => Ok(Tenant::find_or_fail(tenant_id).await?.domain),
        None if user.is_platform_admin() => Ok(domains.platform.clone()),
        None => Err(format!(
            "{} doesn't belong to any organization, so there's nowhere to sign in with a new password. Invite them to an organization first, then reset the password.",
            user.name
        )),
    })
}
