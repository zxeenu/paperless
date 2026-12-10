//! The organization's values for the settings in `ConfigKey`.

pub mod destroy_action;
pub mod update_action;

use crate::models::{ConfigKey, ConfigKeyDefinition, DynamicTenantConfig};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;

/// The setting named in the path, or `404`.
fn config_key(name: &str) -> laravel::Result<ConfigKey> {
    ConfigKey::from_name(name).ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))
}

/// Refuses (`409`) a change to a setting the platform has set for the organization.
async fn ensure_organization_may_change(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<()> {
    if !DynamicTenantConfig::resolved(tenant_id, key)
        .await?
        .organization_may_change
    {
        laravel::abort!(
            StatusCode::CONFLICT,
            "The platform has set this for your organization, so it can't be changed here."
        );
    }

    Ok(())
}
