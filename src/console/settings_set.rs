use crate::text;
use laravel::console::{Console, command};
use serde_json::Value;

use crate::models::{ConfigKeyDefinition, ConfigType, DynamicPlatformConfig, PlatformConfigKey};

/// Set one platform setting, with the same checks as the Platform settings page. Text is stored
/// as given (`""` empties it); numbers, true/false and objects are read as JSON.
#[command("settings:set")]
async fn settings_set(
    /// The setting's key, such as `telegram_server_name`.
    key: String,
    /// Its new value.
    value: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(key) = PlatformConfigKey::from_name(&key) else {
        let keys: Vec<&str> = PlatformConfigKey::ALL.iter().map(|key| key.name()).collect();
        console.error(format!(
            "No platform setting is called `{key}`. Settings: {}.",
            keys.join(", ")
        ));
        return Ok(1);
    };

    let value = match key.value_type() {
        ConfigType::String => Value::String(text::clean_text(&value)),
        _ => match serde_json::from_str(&value) {
            Ok(value) => value,
            Err(_) => {
                console.error(format!("`{value}` isn't a valid value for {}.", key.label()));
                return Ok(1);
            }
        },
    };
    if let Err(message) = key.check(&value) {
        console.error(format!("{}: {message}", key.label()));
        return Ok(1);
    }

    DynamicPlatformConfig::set(key, value.clone(), None).await?;
    console.success(format!("{} is now {value}.", key.label()));

    Ok(0)
}
