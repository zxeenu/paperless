use app::features;
use app::models::{Tenant, TenantUser, User};
use laravel::http::client;
use laravel::rate_limit::{self, Limit};
use laravel::testing::prelude::*;
use laravel::{db, feature};

fn with_ops_group() -> Application {
    app::testing::configure()
        .with_envs([
            ("TELEGRAM_BOT_TOKEN", "test-token"),
            ("TELEGRAM_BOT_USERNAME", "paperless_ops_bot"),
            ("TELEGRAM_OPS_CHAT_ID", "-1001234"),
            ("TELEGRAM_HEARTBEAT_TOPIC_ID", "7"),
            ("TELEGRAM_ALERTS_TOPIC_ID", "8"),
            // Errors render as they would in production, not as the debug page.
            ("APP_DEBUG", "false"),
            ("CI", ""),
        ])
        .create()
}

async fn member() -> laravel::Result<(Tenant, User)> {
    let tenant = Tenant::factory().create().await?;
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok((tenant, user))
}

#[laravel::test(app = with_ops_group)]
async fn a_server_error_tells_the_ops_group_once_an_hour(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let (tenant, user) = member().await?;
    // The folders page can't load its folders.
    db::query!("ALTER TABLE folders RENAME TO folders_gone")
        .statement()
        .await?;

    let response = app
        .get("/folders")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await;
    response.assert_status(500);
    let request_id = response.header("x-request-id").expect("a request id").to_string();
    app.get("/folders")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_status(500);

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let message = request.data();
        let text = message["text"].as_str().unwrap_or_default();

        message["message_thread_id"] == 8
            && text.contains("Server error")
            && text.contains("<code>/folders</code>")
            && text.contains(&tenant.id.to_string())
            && text.contains(&request_id)
    });

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn an_outage_sends_at_most_five_alerts_an_hour(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let (tenant, user) = member().await?;
    db::query!("ALTER TABLE folders RENAME TO folders_gone")
        .statement()
        .await?;
    for _ in 0..5 {
        rate_limit::attempt("ops-server-errors", Limit::per_hour(5)).await??;
    }

    app.get("/folders")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_status(500);

    http.assert_sent_count(0);

    Ok(())
}

#[laravel::test(app = with_ops_group)]
async fn client_errors_tell_nobody(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let (tenant, user) = member().await?;

    app.get(format!("/folders/{}", laravel::str::uuid()))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    http.assert_sent_count(0);

    Ok(())
}
