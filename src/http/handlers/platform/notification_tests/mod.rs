//! Test notifications a platform admin sends themself, from the platform's Notifications page.

use laravel::db::sqlx::types::uuid;

use crate::http::handlers::platform::TenantOption;
use crate::models::{Tenant, TenantUser};

pub mod store_action;

/// The organizations `user_id` belongs to, which their test notifications can be sent in: a
/// delivery belongs to an organization, and reaches only its members.
pub async fn organizations_of(user_id: uuid::Uuid) -> laravel::Result<Vec<TenantOption>> {
    let tenant_ids = TenantUser::query()
        .filter(TenantUser::user_id.eq(user_id))
        .pluck(TenantUser::tenant_id)
        .await?;
    let tenants = Tenant::query()
        .filter(Tenant::id.is_in(&tenant_ids))
        .order_by(Tenant::name.asc())
        .get()
        .await?;

    Ok(tenants.iter().map(TenantOption::from).collect())
}
