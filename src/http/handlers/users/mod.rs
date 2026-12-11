pub mod access;
pub mod access_page;
pub mod log_page;
pub mod membership_destroy_action;
pub mod membership_store_action;
pub mod password_reset_link_store_action;
pub mod password_reset_store_action;
pub mod pending_signatures_query;
pub mod removed_users_page;
pub mod store_action;
pub mod two_factor_destroy_action;
pub mod update_action;
pub mod users_page;

use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;

use laravel::auth::Authorizable;

use crate::models::{TenantUser, User, UserPolicy};

/// The organization's member, whose account the viewer may change: `UserPolicy::update_member`.
async fn managed_member(viewer: &User, tenant_id: uuid::Uuid, user: &User) -> laravel::Result<()> {
    if !TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(StatusCode::NOT_FOUND);
    }

    viewer.authorize(UserPolicy::update_member, user).await
}

/// Why a reset link for a member would be no use, if it would: a disabled account can't sign in
/// with a new password, and only the platform can enable it again.
fn reset_link_problem(user: &User) -> Option<String> {
    user.is_disabled().then(|| {
        format!(
            "{}'s account is disabled, so they couldn't sign in with a new password. Contact support to have it enabled, then reset the password.",
            user.name
        )
    })
}
