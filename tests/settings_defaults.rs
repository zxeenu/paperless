use app::models::{
    ConfigKey, ConfigKeyDefinition, DynamicPlatformConfig, DynamicTenantConfig, NotificationChannel, NotificationType,
    PlatformConfigKey, PlatformNotificationSetting, Rule, Tenant, TenantNotificationSetting, User,
};
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn missing_defaults_are_stored_and_choices_kept(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = User::factory().create().await?;
    let off = Rule {
        enabled: false,
        overridable: false,
    };
    PlatformNotificationSetting::set(
        NotificationType::WorkflowRejected,
        NotificationChannel::Email,
        off,
        admin.id,
    )
    .await?;
    DynamicPlatformConfig::set(PlatformConfigKey::MaxPdfUploadMb, json!(5), admin.id).await?;

    app.command("settings:defaults").await.assert_successful();

    let notification_rows = NotificationType::ALL
        .iter()
        .map(|r#type| r#type.channels().len())
        .sum::<usize>();
    assert_eq!(
        PlatformNotificationSetting::query().count().await?,
        notification_rows as u64
    );
    assert_eq!(
        DynamicPlatformConfig::query().count().await?,
        PlatformConfigKey::ALL.len() as u64
    );
    // Organizations are only filled in when asked, and their notification choices never are.
    assert_eq!(DynamicTenantConfig::query().count().await?, 0);
    assert_eq!(TenantNotificationSetting::query().count().await?, 0);

    // What admins chose stays.
    let rejected_email = PlatformNotificationSetting::query()
        .filter(
            PlatformNotificationSetting::r#type.eq(NotificationType::WorkflowRejected)
                & PlatformNotificationSetting::channel.eq(NotificationChannel::Email),
        )
        .first()
        .await?
        .expect("the platform's choice");
    assert!(!rejected_email.enabled);
    assert_eq!(
        DynamicPlatformConfig::current(PlatformConfigKey::MaxPdfUploadMb).await?,
        json!(5)
    );

    app.command("settings:defaults --tenants").await.assert_successful();
    assert_eq!(
        DynamicTenantConfig::query()
            .filter(DynamicTenantConfig::tenant_id.eq(tenant.id))
            .count()
            .await?,
        ConfigKey::ALL.len() as u64
    );

    // --force puts everything back.
    app.command("settings:defaults --force").await.assert_successful();
    let rejected_email = PlatformNotificationSetting::find_or_fail(rejected_email.id).await?;
    assert_eq!(
        Rule {
            enabled: rejected_email.enabled,
            overridable: rejected_email.overridable
        },
        Rule::default_for(NotificationType::WorkflowRejected, NotificationChannel::Email)
    );
    assert_eq!(
        DynamicPlatformConfig::current(PlatformConfigKey::MaxPdfUploadMb).await?,
        PlatformConfigKey::MaxPdfUploadMb.default_value()
    );

    Ok(())
}
