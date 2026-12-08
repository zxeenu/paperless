//! The platform's values for the settings in `PlatformConfigKey`.

pub mod destroy_action;
pub mod update_action;

use crate::models::{ConfigKeyDefinition, PlatformConfigKey};

/// The setting named in the path, or `404`.
fn config_key(name: &str) -> laravel::Result<PlatformConfigKey> {
    PlatformConfigKey::from_name(name).ok_or_else(|| laravel::abort(404))
}
