//! The organization's values for the settings in `ConfigKey`.

pub mod destroy_action;
pub mod update_action;

use crate::models::{ConfigKey, ConfigKeyDefinition};

/// The setting named in the path, or `404`.
fn config_key(name: &str) -> laravel::Result<ConfigKey> {
    ConfigKey::from_name(name).ok_or_else(|| laravel::abort(404))
}
