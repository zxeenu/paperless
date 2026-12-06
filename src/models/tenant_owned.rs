//! Tenant ownership support for models.

use laravel::db::sqlx::types::uuid::Uuid;

/// Marks a model as belonging to a tenant.
pub trait TenantOwned {
    fn tenant_id(&self) -> Uuid;
}
