use std::collections::HashMap;

use laravel::Result;
use laravel::console::{Console, command};
use laravel::db::sqlx::types::uuid;
use laravel::model::create;
use serde_json::Value;

use crate::models::{
    ConfigKeyDefinition, DynamicPlatformConfig, NotificationType, PlatformConfigKey, PlatformNotificationSetting, Rule,
};

/// Stores the built-in defaults as real values: each notification's default on each channel at
/// the platform level, and every platform setting.
///
/// Only missing values are written unless `--force` is given. Organization and member settings,
/// for notifications or anything else, are never written: a row there is a choice, and would stop
/// later platform values from reaching that organization or member.
#[command("settings:defaults")]
async fn store_defaults(
    /// Put values that are already stored back to their defaults.
    #[arg(long)]
    force: bool,
    console: &mut Console,
) -> Result<()> {
    let (written, reset) = platform_notifications(force).await?;
    console.info(format!(
        "Platform notifications: {written} stored, {reset} reset to the default."
    ));

    let (written, reset) = platform_configs(force).await?;
    console.info(format!(
        "Platform settings: {written} stored, {reset} reset to the default."
    ));

    if !force {
        console.info("Values that were already stored were left alone; pass --force to reset them.");
    }

    Ok(())
}

/// Stores [`Rule::default_for`] each notification and channel. Returns how many were stored
/// new, and how many existing ones were reset.
async fn platform_notifications(force: bool) -> Result<(usize, usize)> {
    let (mut written, mut reset) = (0, 0);
    let mut stored: HashMap<_, _> = PlatformNotificationSetting::query()
        .get()
        .await?
        .into_iter()
        .map(|setting| ((setting.r#type, setting.channel), setting))
        .collect();

    for r#type in NotificationType::ALL {
        for &channel in r#type.channels() {
            let default = Rule::default_for(r#type, channel);
            match stored.remove(&(r#type, channel)) {
                None => {
                    create!(PlatformNotificationSetting {
                        r#type: r#type,
                        channel: channel,
                        enabled: default.enabled,
                        overridable: default.overridable,
                        updated_by_user_id: None::<uuid::Uuid>,
                    })
                    .await?;
                    written += 1;
                }
                Some(mut setting)
                    if force && (setting.enabled, setting.overridable) != (default.enabled, default.overridable) =>
                {
                    setting
                        .update()
                        .enabled(default.enabled)
                        .overridable(default.overridable)
                        .updated_by_user_id(None::<uuid::Uuid>)
                        .await?;
                    reset += 1;
                }
                Some(_) => {}
            }
        }
    }

    Ok((written, reset))
}

async fn platform_configs(force: bool) -> Result<(usize, usize)> {
    let (mut written, mut reset) = (0, 0);
    let stored: HashMap<String, Value> = DynamicPlatformConfig::stored().await?.into_iter().collect();

    for &key in PlatformConfigKey::ALL {
        let default = key.default_value();
        let count = match stored.get(key.name()) {
            None => &mut written,
            Some(value) if force && *value != default => &mut reset,
            Some(_) => continue,
        };
        DynamicPlatformConfig::set(key, default, None).await?;
        *count += 1;
    }

    Ok((written, reset))
}
