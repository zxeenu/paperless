use app::features;
use app::jobs::SendHeartbeat;
use app::models::{Document, Tenant};
use app::ops;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::{db, feature};

fn with_ops_group() -> Application {
    app::testing::configure()
        .with_envs([
            ("TELEGRAM_BOT_TOKEN", "test-token"),
            ("TELEGRAM_OPS_CHAT_ID", "-1001234"),
            ("TELEGRAM_HEARTBEAT_TOPIC_ID", "7"),
            ("TELEGRAM_ALERTS_TOPIC_ID", "8"),
            ("APP_VERSION", "deploy-2026-12-09"),
            ("OPS_TIMEZONE", "Indian/Maldives"),
            ("OPS_HEARTBEAT_HOUR", "9"),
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

    let source = format!("🧪 <b>{}</b> · testing", laravel::config().app.name);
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
    });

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

    let source = format!("🧪 <b>{}</b> · testing · CI\n", laravel::config().app.name);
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
