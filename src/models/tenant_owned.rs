//! Tenant ownership support for models.

use laravel::db::sqlx::types::uuid::Uuid;

/// Marks a model as belonging to a tenant.
pub trait TenantOwned {
    fn tenant_id(&self) -> Uuid;

    /// Refuses this record unless it belongs to `tenant_id`. Code that follows ids from one
    /// record to the next, outside a request's tenant scoping (the signed copy, jobs, listeners),
    /// checks everything it loads, so a wrong id fails loudly instead of mixing organizations.
    /// The composite foreign keys should already make that impossible; this is the second lock.
    fn ensure_belongs_to(&self, tenant_id: Uuid) -> laravel::Result<()> {
        if self.tenant_id() == tenant_id {
            return Ok(());
        }

        let model = std::any::type_name::<Self>().rsplit("::").next().unwrap_or("record");
        Err(laravel::Error::msg(format!(
            "A {model} of organization {} was loaded for organization {tenant_id}.",
            self.tenant_id()
        )))
    }
}
