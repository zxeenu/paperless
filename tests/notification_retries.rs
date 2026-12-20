// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    DeliveryStatus, NotificationChannel, NotificationDelivery, NotificationType, PermissionName, SkipReason, Tenant,
    TenantUser, User, UserRole,
};
use app::notifications::{Notification, notify, outbox};
use app::testing::grant;
use laravel::testing::prelude::*;
use laravel::{broadcast, mail};

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

/// A failed email to a new member of `tenant`.
async fn failed_email(tenant: &Tenant) -> laravel::Result<NotificationDelivery> {
    let user = member_of(tenant).await?;
    notify(
        tenant.id,
        &[user.id],
        Notification {
            r#type: NotificationType::SignatureRequested,
            title: app::text!("notifications.yourSignatureIsNeeded"),
            body: app::text!(
                "notifications.isReadyForYour",
                workflow = "Contract",
                levelName = "Level 1"
            ),
            path: None,
        },
    )
    .await?;
    let email = NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(user.id) & NotificationDelivery::channel.eq(NotificationChannel::Email),
        )
        .first()
        .await?
        .expect("an email delivery");
    NotificationDelivery::query()
        .filter(NotificationDelivery::id.eq(email.id))
        .update()
        .status(DeliveryStatus::Failed)
        .attempts(outbox::MAX_ATTEMPTS)
        .last_error(Some("Mailer refused it".to_string()))
        .next_attempt_at(None::<laravel::time::Timestamp>)
        .await?;

    Ok(email)
}

async fn reloaded(delivery: &NotificationDelivery) -> laravel::Result<NotificationDelivery> {
    Ok(NotificationDelivery::find(delivery.id).await?.expect("the delivery"))
}

#[laravel::test]
async fn admins_send_a_failed_notification_again(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let _broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ManageNotifications).await?;
    let email = failed_email(&tenant).await?;
    let retry = || {
        app.post(format!("/notification-deliveries/{}/retries", email.id))
            .header("Host", &tenant.domain)
            .acting_as(&admin)
    };

    retry().await.assert_redirect();
    let pending = reloaded(&email).await?;
    assert_eq!(pending.status, DeliveryStatus::Pending);
    assert_eq!(pending.attempts, 0);
    assert!(pending.last_error.is_none() && pending.next_attempt_at.is_some());

    outbox::relay().await?;
    assert_eq!(reloaded(&email).await?.status, DeliveryStatus::Sent);
    mail.assert_sent_times::<app::notifications::NotificationEmail>(1);

    // Only a failed one can be sent again.
    retry().await.assert_status(409);

    Ok(())
}

#[laravel::test]
async fn retrying_needs_the_permission_and_the_organizations_own_notification(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let _broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;
    let admin = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ManageNotifications).await?;
    let ours = failed_email(&tenant).await?;
    let elsewhere = Tenant::factory().create().await?;
    let theirs = failed_email(&elsewhere).await?;

    app.post(format!("/notification-deliveries/{}/retries", ours.id))
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post(format!("/notification-deliveries/{}/retries", theirs.id))
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_not_found();

    assert_eq!(reloaded(&ours).await?.status, DeliveryStatus::Failed);
    assert_eq!(reloaded(&theirs).await?.status, DeliveryStatus::Failed);

    Ok(())
}

#[laravel::test]
async fn platform_admins_send_any_organizations_failed_notification_again(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let _broadcasts = broadcast::fake();
    let platform_admin = User::factory()
        .state(|user, _| user.role(UserRole::PlatformAdmin))
        .create()
        .await?;
    let tenant = Tenant::factory().create().await?;
    let email = failed_email(&tenant).await?;
    let platform = laravel::config()
        .section::<app::config::domains::Domains>()
        .platform
        .clone();

    app.post(format!("/platform/notification-deliveries/{}/retries", email.id))
        .header("Host", &platform)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();
    assert_eq!(reloaded(&email).await?.status, DeliveryStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn telegram_switched_off_on_the_platform_is_skipped_saying_so(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let _broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let email = failed_email(&tenant).await?;

    let telegram = NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(email.user_id)
                & NotificationDelivery::channel.eq(NotificationChannel::Telegram),
        )
        .first()
        .await?
        .expect("Telegram is recorded");
    assert_eq!(telegram.status, DeliveryStatus::Skipped);
    assert_eq!(telegram.skip_reason, Some(SkipReason::TelegramOff));
    assert!(telegram.skipped_by.is_none());

    Ok(())
}
