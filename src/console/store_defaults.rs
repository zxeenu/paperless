use laravel::Result;
use laravel::console::{Console, command};
use laravel::db::sqlx::types::uuid;
use laravel::model::create;

use crate::models::{
    ConfigKey, ConfigKeyDefinition, DynamicPlatformConfig, DynamicTenantConfig, NotificationType, PlatformConfigKey,
    PlatformNotificationSetting, Rule, Tenant,
};

/// Stores the built-in defaults as real values: every notification on every channel at the
/// platform level, every platform setting and, with `--tenants`, every organization's settings.
///
/// Only missing values are written unless `--force` is given. Organization and member
/// notification settings are never written: a row there is a choice, and would stop later
/// platform changes from reaching that organization or member.
#[command("settings:defaults")]
async fn store_defaults(
    /// Also store each organization's settings.
    #[arg(long)]
    tenants: bool,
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

    if tenants {
        let mut totals = (0, 0);
        let all = Tenant::query().get().await?;
        for tenant in &all {
            let (written, reset) = tenant_configs(tenant.id, force).await?;
            totals = (totals.0 + written, totals.1 + reset);
        }
        console.info(format!(
            "Organization settings for {} organizations: {} stored, {} reset to the default.",
            all.len(),
            totals.0,
            totals.1
        ));
    }

    if !force {
        console.info("Values that were already stored were left alone; pass --force to reset them.");
    }

    Ok(())
}

/// Stores [`Rule::DEFAULT`] for every notification and channel. Returns how many were stored
/// new, and how many existing ones were reset.
async fn platform_notifications(force: bool) -> Result<(usize, usize)> {
    let (mut written, mut reset) = (0, 0);

    for r#type in NotificationType::ALL {
        for &channel in r#type.channels() {
            let existing = PlatformNotificationSetting::query()
                .filter(
                    PlatformNotificationSetting::r#type.eq(r#type) & PlatformNotificationSetting::channel.eq(channel),
                )
                .first()
                .await?;

            match existing {
                None => {
                    create!(PlatformNotificationSetting {
                        r#type: r#type,
                        channel: channel,
                        enabled: Rule::DEFAULT.enabled,
                        overridable: Rule::DEFAULT.overridable,
                        updated_by_user_id: None::<uuid::Uuid>,
                    })
                    .await?;
                    written += 1;
                }
                Some(mut setting)
                    if force
                        && (setting.enabled, setting.overridable)
                            != (Rule::DEFAULT.enabled, Rule::DEFAULT.overridable) =>
                {
                    setting
                        .update()
                        .enabled(Rule::DEFAULT.enabled)
                        .overridable(Rule::DEFAULT.overridable)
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

    for &key in PlatformConfigKey::ALL {
        let existing = DynamicPlatformConfig::query()
            .filter(DynamicPlatformConfig::key.eq(key.name()))
            .first()
            .await?;

        match existing {
            None => {
                create!(DynamicPlatformConfig {
                    key: key.name(),
                    value: key.default_value(),
                    updated_by_user_id: None::<uuid::Uuid>,
                })
                .await?;
                written += 1;
            }
            Some(mut config) if force && config.value != key.default_value() => {
                config
                    .update()
                    .value(key.default_value())
                    .updated_by_user_id(None::<uuid::Uuid>)
                    .await?;
                reset += 1;
            }
            Some(_) => {}
        }
    }

    Ok((written, reset))
}

async fn tenant_configs(tenant_id: uuid::Uuid, force: bool) -> Result<(usize, usize)> {
    let (mut written, mut reset) = (0, 0);

    for &key in ConfigKey::ALL {
        let existing = DynamicTenantConfig::query()
            .filter(DynamicTenantConfig::tenant_id.eq(tenant_id) & DynamicTenantConfig::key.eq(key.name()))
            .first()
            .await?;

        match existing {
            None => {
                create!(DynamicTenantConfig {
                    tenant_id: tenant_id,
                    key: key.name(),
                    value: key.default_value(),
                    updated_by_user_id: None::<uuid::Uuid>,
                })
                .await?;
                written += 1;
            }
            Some(mut config) if force && config.value != key.default_value() => {
                config
                    .update()
                    .value(key.default_value())
                    .updated_by_user_id(None::<uuid::Uuid>)
                    .await?;
                reset += 1;
            }
            Some(_) => {}
        }
    }

    Ok((written, reset))
}
