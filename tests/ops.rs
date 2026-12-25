use app::features;
use app::jobs::SendHeartbeat;
use app::models::{
    Backup, CspViolation, DeliveryStatus, Document, DocumentWorkflow, DynamicPlatformConfig, NotificationChannel,
    NotificationDelivery, NotificationType, PlatformConfigKey, Tenant, User, WorkflowStatus,
};
use app::ops;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::{db, feature};
use serde_json::json;

fn with_ops_group() -> Application {
    app::testing::configure()
        .with_envs([
            ("TELEGRAM_BOT_TOKEN", "test-token"),
            ("TELEGRAM_BOT_USERNAME", "paperless_ops_bot"),
            ("TELEGRAM_OPS_CHAT_ID", "-1001234"),
            ("TELEGRAM_HEARTBEAT_TOPIC_ID", "7"),
            ("TELEGRAM_ALERTS_TOPIC_ID", "8"),
            ("TELEGRAM_BILLING_TOPIC_ID", "9"),
            ("APP_VERSION", "deploy-2026-12-09"),
            ("OPS_TIMEZONE", "Indian/Maldives"),
            ("OPS_HEARTBEAT_HOUR", "9"),
            // As on a developer's machine, even on a CI runner, which sets `CI` for every job.
            ("CI", ""),
        ])
        .create()
}

#[laravel::test(app = with_ops_group)]
async fn the_heartbeat_posts_the_days_work_to_its_topic(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let tenant = Tenant::factory().create().await?;
    Document::factory().for_tenant(tenant.id).create().await?;

    app.job(SendHeartbeat).await.assert_succeeded();

    let source = format!("🧪 <b>{}</b>\n", laravel::config().app.name);
    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let message = request.data();
        let text = message["text"].as_str().unwrap_or_default();

        request.url() == "https://api.telegram.org/bottest-token/sendMessage"
            && message["chat_id"] == "-1001234"
            && message["message_thread_id"] == 7
            && text.starts_with(&source)
            && text.contains("Up")
            && text.contains("deploy-2026-12-09")
            && text.contains("1 uploads")
            && text.contains("Server time: <code>")
            && text.contains("timezone <code>")
            && text.contains("Backups: none recorded")
            && text.contains("Notifications: 0 waiting · 0 failed in the last 24h")
    });

    Ok(())
}

async fn backed_up(hours_ago: i64) -> laravel::Result<Backup> {
    let finished = laravel::now().minus(hours_ago.hours());
    create!(Backup {
        snapshot_id: "a51a5c1d",
        size_bytes: 1_500_000_000,
        started_at: finished.minus(5.minutes()),
        finished_at: finished,
    })
    .await
}

#[laravel::test(app = with_ops_group)]
async fn the_heartbeat_gives_the_last_backup(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    backed_up(30).await?;
    backed_up(3).await?;

    app.job(SendHeartbeat).await.assert_succeeded();

    http.assert_sent(|request| {
        let text = request.data()["text"].as_str().unwrap_or_default().to_string();
        text.contains("\nLast backup: 3h ago · 1.5 GB · <code>a51a5c1d</code>") && !text.contains("⚠️")
    });

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn a_stale_backup_is_warned_in_the_heartbeat_and_alerted_once_an_hour(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    backed_up(ops::BACKUP_STALE_AFTER_HOURS + 30).await?;

    ops::check_health().await?;
    ops::check_health().await?;
    app.job(SendHeartbeat).await.assert_succeeded();

    http.assert_sent_count(2);
    http.assert_sent(|request| {
        request.data()["message_thread_id"] == 8
            && request.data()["text"]
                .as_str()
                .unwrap_or_default()
                .contains("No backup for 2 days")
    });
    http.assert_sent(|request| {
        request.data()["message_thread_id"] == 7
            && request.data()["text"]
                .as_str()
                .unwrap_or_default()
                .contains("⚠️ Last backup: 2 days ago")
    });

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn a_recent_backup_or_none_at_all_is_not_alerted(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);

    ops::check_health().await?;
    backed_up(ops::BACKUP_STALE_AFTER_HOURS - 1).await?;
    ops::check_health().await?;

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn nothing_is_sent_without_a_bot(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);

    app.job(SendHeartbeat).await.assert_succeeded();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn failed_jobs_are_alerted_once_an_hour(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let failed_at = laravel::now().minus(5.minutes()).timestamp();
    db::query!(
        "INSERT INTO failed_jobs (job_id, connection, queue, payload, error, failed_at)
         VALUES ('a1b2', 'database', 'default', '{{}}', 'boom', {failed_at})"
    )
    .insert()
    .await?;

    ops::check_health().await?;
    ops::check_health().await?;

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let message = request.data();
        message["message_thread_id"] == 8 && message["text"].as_str().unwrap_or_default().contains("1 job(s) failed")
    });

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn an_alert_that_couldnt_be_posted_is_tried_again_at_the_next_check(_app: Application) -> laravel::Result<()> {
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let failed_at = laravel::now().minus(5.minutes()).timestamp();
    db::query!(
        "INSERT INTO failed_jobs (job_id, connection, queue, payload, error, failed_at)
         VALUES ('a1b2', 'database', 'default', '{{}}', 'boom', {failed_at})"
    )
    .insert()
    .await?;

    {
        let _down = client::fake().with("api.telegram.org/*", client::failed_connection());
        assert!(ops::check_health().await.is_err());
    }

    let http = client::fake();
    ops::check_health().await?;
    ops::check_health().await?;
    http.assert_sent_count(1);

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn a_stuck_queue_is_alerted(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let waiting_since = laravel::now().minus(15.minutes()).timestamp();
    db::query!(
        "INSERT INTO jobs (queue, payload, attempts, available_at, created_at)
         VALUES ('default', '{{}}', 0, {waiting_since}, {waiting_since})"
    )
    .insert()
    .await?;

    ops::check_health().await?;

    http.assert_sent(|request| {
        request.data()["text"]
            .as_str()
            .unwrap_or_default()
            .contains("queue is stuck")
    });

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn an_approved_workflow_without_its_signed_copy_is_alerted(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    DocumentWorkflow::factory()
        .state(|workflow, _| {
            workflow
                .status(WorkflowStatus::Approved)
                .completed_at(Some(laravel::now()))
        })
        .create()
        .await?;

    // The queue usually makes it within a minute.
    ops::check_health().await?;
    http.assert_nothing_sent();

    app.travel(20.minutes());
    ops::check_health().await?;
    http.assert_sent(|request| {
        request.data()["text"]
            .as_str()
            .unwrap_or_default()
            .contains("1 approved workflow(s) have no signed copy")
    });

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn a_healthy_platform_sends_no_alerts(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);

    ops::check_health().await?;

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn the_heartbeat_goes_out_at_nine_in_the_ops_timezone(app: Application) -> laravel::Result<()> {
    // 04:00 UTC is 09:00 in the Maldives, five hours ahead.
    app.travel_to("2026-12-10T04:15:00Z".parse::<laravel::time::Timestamp>()?);
    assert!(ops::is_heartbeat_hour().await?);

    app.travel_to("2026-12-10T09:15:00Z".parse::<laravel::time::Timestamp>()?);
    assert!(!ops::is_heartbeat_hour().await?);

    Ok(())
}

fn with_empty_ops_settings() -> Application {
    // Production compose passes unset settings through as empty strings.
    app::testing::configure()
        .with_envs([
            ("TELEGRAM_BOT_TOKEN", ""),
            ("TELEGRAM_OPS_CHAT_ID", ""),
            ("TELEGRAM_HEARTBEAT_TOPIC_ID", ""),
            ("TELEGRAM_ALERTS_TOPIC_ID", ""),
            ("TELEGRAM_BILLING_TOPIC_ID", ""),
            ("APP_VERSION", ""),
        ])
        .create()
}

#[laravel::test(app = with_empty_ops_settings)]
async fn empty_settings_send_nothing(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);

    app.job(SendHeartbeat).await.assert_succeeded();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn ops_test_posts_to_both_topics(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);

    app.command("ops:test").await.assert_successful();

    http.assert_sent(|request| request.data()["message_thread_id"] == 7);
    http.assert_sent(|request| request.data()["message_thread_id"] == 8);

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn nothing_is_sent_while_the_feature_is_off(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    app.job(SendHeartbeat).await.assert_succeeded();
    app.command("ops:test").await.assert_failed();

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn the_feature_is_switched_from_the_console(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    feature::fake(features::telegram, true);
    app.command("feature:enable ops_telegram").await.assert_successful();
    app.job(SendHeartbeat).await.assert_succeeded();
    http.assert_sent_count(1);

    app.command("feature:disable ops_telegram").await.assert_successful();
    app.job(SendHeartbeat).await.assert_succeeded();
    http.assert_sent_count(1);

    app.command("feature:enable nonsense").await.assert_failed();

    Ok(())
}

fn on_a_ci_runner() -> Application {
    app::testing::configure()
        .with_envs([
            ("TELEGRAM_BOT_TOKEN", "test-token"),
            ("TELEGRAM_OPS_CHAT_ID", "-1001234"),
            ("CI", "true"),
        ])
        .create()
}

#[laravel::test(app = on_a_ci_runner)]
async fn messages_from_a_ci_runner_say_so(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);

    app.job(SendHeartbeat).await.assert_succeeded();

    let source = format!("🧪 <b>{}</b> · CI\n", laravel::config().app.name);
    http.assert_sent(|request| request.data()["text"].as_str().unwrap_or_default().starts_with(&source));

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn a_server_with_its_name_switched_on_says_which_it_is(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    feature::fake(features::telegram_server_name, true);

    app.job(SendHeartbeat).await.assert_succeeded();

    let source = format!("🟡 <b>{}</b> · platform.paperless.test\n", laravel::config().app.name);
    http.assert_sent(|request| request.data()["text"].as_str().unwrap_or_default().starts_with(&source));

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn the_server_goes_by_the_name_platform_admins_give_it(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    feature::fake(features::telegram_server_name, true);
    let admin = User::factory().admin().create().await?;
    DynamicPlatformConfig::set(PlatformConfigKey::TelegramServerName, json!("staging"), admin.id).await?;

    app.job(SendHeartbeat).await.assert_succeeded();

    let source = format!("🟡 <b>{}</b> · staging\n", laravel::config().app.name);
    http.assert_sent(|request| request.data()["text"].as_str().unwrap_or_default().starts_with(&source));

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn switching_telegram_off_silences_the_ops_group_too(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, false);
    feature::fake(features::ops_telegram, true);

    app.job(SendHeartbeat).await.assert_succeeded();
    app.command("ops:test").await.assert_failed();

    http.assert_nothing_sent();

    Ok(())
}

fn telegram_replies(updates: serde_json::Value) -> client::HttpFake {
    client::fake()
        .with(
            "api.telegram.org/*/getMe",
            json!({ "ok": true, "result": { "username": "paperless_ops_bot" } }),
        )
        .with(
            "api.telegram.org/*/getUpdates",
            json!({ "ok": true, "result": updates }),
        )
}

fn in_topic(chat_id: i64, topic: i64, name: &str) -> serde_json::Value {
    json!({ "message": {
        "chat": { "id": chat_id, "title": "Paperless ops", "type": "supergroup", "is_forum": true },
        "message_thread_id": topic,
        "reply_to_message": { "forum_topic_created": { "name": name } },
    } })
}

#[laravel::test(app = with_ops_group)]
async fn telegram_setup_confirms_a_finished_setup(app: Application) -> laravel::Result<()> {
    let _http = telegram_replies(json!([
        in_topic(-1001234, 7, "Heartbeat"),
        in_topic(-1001234, 8, "Alerts"),
        in_topic(-1001234, 9, "Billing")
    ]));
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);

    app.command("telegram:setup")
        .await
        .assert_successful()
        .assert_output_contains("✓ The token belongs to @paperless_ops_bot")
        .assert_output_contains("✓ Topics: Heartbeat is 7, Alerts is 8, Billing is 9")
        .assert_output_contains("✓ .env has the bot and these ids")
        .assert_error_output_contains("All set. Run `laravel ops:test`")
        .assert_output_missing("✗");

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn telegram_setup_says_what_is_missing_and_what_to_paste(app: Application) -> laravel::Result<()> {
    let _http = telegram_replies(json!([
        in_topic(-1009999, 3, "Heartbeat"),
        { "message": { "chat": { "id": 5801171778_i64, "first_name": "Ada", "type": "private" } } },
    ]));

    app.command("telegram:setup")
        .await
        .assert_successful()
        .assert_output_contains("✗ Alerts and Billing topics")
        .assert_output_contains("Send /start@paperless_ops_bot inside the Alerts and Billing topics")
        .assert_output_contains(
            "TELEGRAM_BOT_USERNAME=paperless_ops_bot\nTELEGRAM_OPS_CHAT_ID=-1009999\nTELEGRAM_HEARTBEAT_TOPIC_ID=3\nTELEGRAM_ALERTS_TOPIC_ID=\nTELEGRAM_BILLING_TOPIC_ID=\n",
        )
        .assert_output_contains("✗ The `telegram` feature")
        .assert_output_contains("Run `laravel feature:enable ops_telegram`")
        .assert_error_output_missing("All set");

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn telegram_setup_explains_how_to_reach_the_bot(app: Application) -> laravel::Result<()> {
    let _http = telegram_replies(json!([]));

    app.command("telegram:setup")
        .await
        .assert_successful()
        .assert_output_contains("✗ Ops group")
        .assert_output_contains(
            "Send /start@paperless_ops_bot inside each of the Heartbeat, Alerts and Billing topics",
        );

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn telegram_setup_says_why_telegram_refused_the_token(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.telegram.org/*",
        client::response()
            .status(401)
            .json(json!({ "ok": false, "description": "Unauthorized" })),
    );

    app.command("telegram:setup")
        .await
        .assert_failed()
        .assert_output_contains("Telegram refused the token: Unauthorized.");

    Ok(())
}

#[laravel::test(app = with_empty_ops_settings)]
async fn telegram_setup_starts_with_making_a_bot(app: Application) -> laravel::Result<()> {
    let http = client::fake();

    app.command("telegram:setup")
        .await
        .assert_failed()
        .assert_output_contains("✗ Bot token")
        .assert_output_contains("@BotFather");
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn telegram_errors_never_carry_the_bot_token(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("api.telegram.org/*", client::failed_connection());
    feature::fake(features::telegram, true);

    let error = app::telegram::send_message("-1001234", None, "hello")
        .await
        .expect_err("the connection fails");
    let message = error.to_string();
    assert!(message.contains("<bot token>"), "{message}");
    assert!(!message.contains("test-token"), "{message}");

    let error = app::telegram::find_start("start", "someone")
        .await
        .err()
        .expect("the connection fails");
    assert!(!error.to_string().contains("test-token"));

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn new_kinds_of_csp_violation_are_alerted_once(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let report = |blocked: &str| {
        app::models::CspReport::parse(
            format!(r#"{{"csp-report":{{"document-uri":"https://x.test/folders","effective-directive":"script-src-elem","blocked-uri":"{blocked}"}}}}"#).as_bytes(),
        )
        .expect("a report")
    };

    ops::check_health().await?;
    http.assert_nothing_sent();

    CspViolation::record(report("https://evil.example/x.js"), b"{}", None, None).await?;
    CspViolation::record(report("inline"), b"{}", None, None).await?;
    ops::check_health().await?;
    ops::check_health().await?;

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let text = request.data()["text"].as_str().unwrap_or_default().to_string();
        request.data()["message_thread_id"] == 8
            && text.contains("2 new Content-Security-Policy violation(s)")
            && text.contains("CSP_MODE=report")
            && text.contains("<code>https://evil.example</code> on <code>/folders</code>")
    });

    Ok(())
}

async fn email_delivery(
    tenant: &Tenant,
    status: DeliveryStatus,
    due: laravel::time::Timestamp,
) -> laravel::Result<NotificationDelivery> {
    let user = User::factory().create().await?;
    create!(NotificationDelivery {
        tenant_id: tenant.id,
        user_id: user.id,
        r#type: NotificationType::SignatureRequested,
        channel: NotificationChannel::Email,
        status: status,
        skipped_by: None::<app::models::SettingLevel>,
        title: "Your signature is needed",
        body: "Please sign.",
        path: None::<String>,
        language: "en",
        next_attempt_at: (status == DeliveryStatus::Pending).then_some(due),
        last_error: (status == DeliveryStatus::Failed).then(|| "Mailer refused it".to_string()),
    })
    .await
}

#[laravel::test(app = with_ops_group)]
async fn notifications_that_failed_or_wait_too_long_are_alerted(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let tenant = Tenant::factory().create().await?;
    let now = laravel::now().timestamp();

    // Due just now: the relay will get to it.
    email_delivery(&tenant, DeliveryStatus::Pending, now).await?;
    ops::check_health().await?;
    http.assert_nothing_sent();

    email_delivery(&tenant, DeliveryStatus::Failed, now).await?;
    let overdue = laravel::now()
        .minus((ops::NOTIFICATIONS_WAITING_AFTER_MINUTES + 1).minutes())
        .timestamp();
    email_delivery(&tenant, DeliveryStatus::Pending, overdue).await?;
    ops::check_health().await?;
    ops::check_health().await?;

    http.assert_sent_count(2);
    http.assert_sent(|request| {
        request.data()["text"]
            .as_str()
            .unwrap_or_default()
            .contains("1 notification(s) couldn't be sent")
    });
    http.assert_sent(|request| {
        request.data()["text"]
            .as_str()
            .unwrap_or_default()
            .contains("1 notification(s) are waiting to be sent")
    });

    app.job(SendHeartbeat).await.assert_succeeded();
    http.assert_sent(|request| {
        request.data()["text"]
            .as_str()
            .unwrap_or_default()
            .contains("Notifications: 2 waiting · 1 failed in the last 24h")
    });

    Ok(())
}
