pub mod access;
pub mod access_page;
pub mod membership_destroy_action;
pub mod password_reset_store_action;
pub mod store_action;
pub mod update_action;
pub mod users_page;

use laravel::db::sqlx::types::uuid;

use crate::models::{TenantUser, User};

/// The organization's member, whose account its admins may change.
async fn managed_member(tenant_id: uuid::Uuid, user: &User) -> laravel::Result<()> {
    if !TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(404);
    }
    if !user.is_managed_by(tenant_id).await? {
        laravel::abort!(
            403,
            "Their account is shared with other organizations, so only platform admins can change it."
        );
    }

    Ok(())
}
