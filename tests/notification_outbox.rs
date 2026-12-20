// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::features;
use app::jobs::SendNotification;
use app::models::{
    DeliveryStatus, NotificationChannel, NotificationDelivery, NotificationType, SkipReason, TelegramAccount, Tenant,
    TenantUser, User,
};
use app::notifications::outbox::{self, MAX_ATTEMPTS};
use app::notifications::{Notification, notify};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{db, feature};

const CHAT: i64 = 4242;

fn with_bot() -> Application {
    app::testing::configure()
        .with_envs([
            ("TELEGRAM_BOT_TOKEN", "test-token"),
            ("TELEGRAM_BOT_USERNAME", "paperless_bot"),
        ])
        .create()
}

/// A member of an organization that sends to Telegram, with Telegram connected.
async fn on_telegram() -> laravel::Result<(Tenant, User)> {
    feature::fake(features::telegram, true);
    let tenant = Tenant::factory().create().await?;
    tenant.features().activate(features::telegram_notifications).await?;
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;
    create!(TelegramAccount {
        user_id: user.id,
        username: "someone".to_string(),
        start_token: laravel::str::random(32),
        attempts: 0,
        chat_id: Some(CHAT),
        verified_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok((tenant, user))
}

fn signature_requested() -> Notification {
    Notification {
        r#type: NotificationType::SignatureRequested,
        title: app::text!("notifications.yourSignatureIsNeeded"),
        body: app::text!(
            "notifications.askedYouToSign",
            actor = "Ada",
            filename = "contract.pdf",
            levelName = "Level 1"
        ),
        path: None,
    }
}

async fn telegram_delivery(user: &User) -> laravel::Result<NotificationDelivery> {
    Ok(NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(user.id) & NotificationDelivery::channel.eq(NotificationChannel::Telegram),
        )
        .first()
        .await?
        .expect("a Telegram delivery"))
}

fn later(app: &Application, by: laravel::time::Span) {
    app.travel_to(laravel::now().plus(by).timestamp());
}

#[laravel::test(app = with_bot)]
async fn a_rolled_back_change_leaves_nothing_to_send(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let (tenant, user) = on_telegram().await?;

    let result: laravel::Result<()> = db::transaction(async |_| {
        notify(tenant.id, &[user.id], signature_requested()).await?;
        Err(laravel::Error::msg("the approval failed"))
    })
    .await;
    assert!(result.is_err());

    assert_eq!(NotificationDelivery::query().count().await?, 0);
    outbox::relay().await?;
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn a_failed_send_is_tried_again_later_until_it_goes_through(app: Application) -> laravel::Result<()> {
    let _down = client::fake().with("api.telegram.org/*", client::failed_connection());
    let (tenant, user) = on_telegram().await?;
    notify(tenant.id, &[user.id], signature_requested()).await?;

    outbox::relay().await?;
    let failed_once = telegram_delivery(&user).await?;
    assert_eq!(failed_once.status, DeliveryStatus::Pending);
    assert_eq!(failed_once.attempts, 1);
    assert!(
        failed_once
            .last_error
            .as_deref()
            .unwrap_or_default()
            .contains("<bot token>")
    );
    assert!(failed_once.claim_id.is_none());
    let retry_at = failed_once.next_attempt_at.expect("a time to try again");
    assert!(retry_at > laravel::now().timestamp());

    // Not before its time.
    outbox::relay().await?;
    assert_eq!(telegram_delivery(&user).await?.attempts, 1);

    let http = client::fake();
    later(&app, 2.minutes());
    outbox::relay().await?;

    let sent = telegram_delivery(&user).await?;
    assert_eq!(sent.status, DeliveryStatus::Sent);
    assert_eq!(sent.attempts, 2);
    assert!(sent.last_error.is_none() && sent.sent_at.is_some());
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn after_the_last_attempt_it_fails_for_good(app: Application) -> laravel::Result<()> {
    let _down = client::fake().with("api.telegram.org/*", client::failed_connection());
    let (tenant, user) = on_telegram().await?;
    notify(tenant.id, &[user.id], signature_requested()).await?;

    for _ in 0..MAX_ATTEMPTS {
        outbox::relay().await?;
        later(&app, 4.hours());
    }

    let failed = telegram_delivery(&user).await?;
    assert_eq!(failed.status, DeliveryStatus::Failed);
    assert_eq!(failed.attempts, MAX_ATTEMPTS);
    assert!(failed.next_attempt_at.is_none() && failed.last_error.is_some());

    outbox::relay().await?;
    assert_eq!(telegram_delivery(&user).await?.attempts, MAX_ATTEMPTS);

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn telegram_disconnected_before_sending_is_skipped_saying_so(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let (tenant, user) = on_telegram().await?;
    notify(tenant.id, &[user.id], signature_requested()).await?;
    TelegramAccount::query()
        .filter(TelegramAccount::user_id.eq(user.id))
        .delete()
        .await?;

    outbox::relay().await?;

    let skipped = telegram_delivery(&user).await?;
    assert_eq!(skipped.status, DeliveryStatus::Skipped);
    assert_eq!(skipped.skip_reason, Some(SkipReason::NotConnected));
    assert!(skipped.next_attempt_at.is_none());
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn a_lost_job_is_queued_again_once_its_claim_runs_out(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let (tenant, user) = on_telegram().await?;
    notify(tenant.id, &[user.id], signature_requested()).await?;
    // As if the relay queued it and the job never ran.
    let delivery = telegram_delivery(&user).await?;
    NotificationDelivery::query()
        .filter(NotificationDelivery::id.eq(delivery.id))
        .update()
        .claim_id(Some(laravel::str::uuid()))
        .claimed_until(Some(laravel::now().plus(outbox::CLAIM_MINUTES.minutes()).timestamp()))
        .await?;

    outbox::relay().await?;
    http.assert_nothing_sent();

    later(&app, (outbox::CLAIM_MINUTES + 1).minutes());
    outbox::relay().await?;

    assert_eq!(telegram_delivery(&user).await?.status, DeliveryStatus::Sent);
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn a_job_sends_only_while_it_holds_the_claim(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let (tenant, user) = on_telegram().await?;
    notify(tenant.id, &[user.id], signature_requested()).await?;
    let delivery = telegram_delivery(&user).await?;
    let claim_id = laravel::str::uuid();
    NotificationDelivery::query()
        .filter(NotificationDelivery::id.eq(delivery.id))
        .update()
        .claim_id(Some(claim_id))
        .claimed_until(Some(laravel::now().plus(outbox::CLAIM_MINUTES.minutes()).timestamp()))
        .await?;
    let job = || SendNotification {
        delivery_id: delivery.id,
        claim_id,
    };

    // A job queued before the relay took it over.
    app.job(SendNotification {
        delivery_id: delivery.id,
        claim_id: laravel::str::uuid(),
    })
    .await
    .assert_succeeded();
    http.assert_nothing_sent();

    app.job(job()).await.assert_succeeded();
    assert_eq!(telegram_delivery(&user).await?.status, DeliveryStatus::Sent);

    // Run again, as a retried queue job would be: already sent.
    app.job(job()).await.assert_succeeded();
    http.assert_sent_count(1);

    Ok(())
}
