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

/// Refuses a change to a setting the platform has hidden from the organization (`404`, as if it
/// didn't exist) or set for it (`409`).
async fn ensure_organization_may_change(tenant_id: uuid::Uuid, key: ConfigKey) -> laravel::Result<()> {
    let resolved = DynamicTenantConfig::resolved(tenant_id, key).await?;
    if resolved.hidden {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    if !resolved.organization_may_change {
        laravel::abort!(
            StatusCode::CONFLICT,
            "The platform has set this for your organization, so it can't be changed here."
        );
    }

    Ok(())
}
