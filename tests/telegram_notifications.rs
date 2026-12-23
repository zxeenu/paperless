// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::features;
use app::models::{
    DeliveryStatus, NotificationChannel, NotificationDelivery, NotificationType, SkipReason, TelegramAccount,
    TelegramConnection, Tenant, User,
};
use app::notifications::{Notification, notify, outbox};
use app::testing::member_of;
use laravel::feature::{self, HasFeatures as _};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

const CHAT: i64 = 4242;
const CHAT_ID: &str = "4242";

fn with_bot() -> Application {
    app::testing::configure()
        .with_envs([
            ("TELEGRAM_BOT_TOKEN", "test-token"),
            ("TELEGRAM_BOT_USERNAME", "paperless_ops_bot"),
        ])
        .create()
}

/// What the bot saw: `username` pressing Start through the link carrying `start_token`.
fn started(start_token: &str, username: &str) -> serde_json::Value {
    json!({ "ok": true, "result": [{ "update_id": 1, "message": {
        "from": { "id": 99, "username": username },
        "chat": { "id": CHAT, "type": "private" },
        "text": format!("/start {start_token}"),
    } }] })
}

/// The code in the last message the bot sent.
fn sent_code(http: &client::HttpFake) -> String {
    let message = http
        .sent()
        .into_iter()
        .rev()
        .find(|request| request.url().ends_with("/sendMessage"))
        .expect("the bot sent a message");
    let text = message.data()["text"].as_str().unwrap_or_default().to_string();

    text.split("<b>")
        .last()
        .unwrap_or_default()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect()
}

#[laravel::test(app = with_bot)]
async fn people_connect_telegram_with_a_code_from_the_bot(app: Application) -> laravel::Result<()> {
    feature::fake(features::telegram, true);
    let tenant = Tenant::factory().create().await?;
    let ada = member_of(&tenant).await?;
    let request = |method: &str, path: &str| {
        match method {
            "post" => app.post(path),
            _ => app.get(path),
        }
        .header("Host", &tenant.domain)
        .acting_as(&ada)
    };

    request("post", "/settings/telegram")
        .json(json!({ "username": "@Ada_Lovelace" }))
        .await
        .assert_redirect();
    let account = TelegramAccount::for_user(ada.id).await?.expect("a connection");
    assert_eq!(account.username, "ada_lovelace");
    request("get", "/settings")
        .await
        .assert_inertia()
        .equals("telegram.status", "waiting_for_start")
        .equals(
            "telegram.start_url",
            format!("https://t.me/paperless_ops_bot?start={}", account.start_token),
        );

    let http = client::fake().with(
        "api.telegram.org/*/getUpdates",
        started(&account.start_token, "ada_lovelace"),
    );
    request("post", "/settings/telegram/code").await.assert_redirect();
    http.assert_sent(|request| {
        request.url().ends_with("/sendMessage")
            && request.data()["chat_id"].as_str() == Some(CHAT_ID)
            && request.data()["text"]
                .as_str()
                .unwrap_or_default()
                .contains("Your code to connect Telegram")
    });
    let code = sent_code(&http);
    assert_eq!(code.len(), 6);

    request("post", "/settings/telegram/verification")
        .json(json!({ "code": "000000" }))
        .await
        .assert_invalid_messages(&[(
            "code",
            "That code isn't right. Check the message from the bot and try again.",
        )]);
    request("post", "/settings/telegram/verification")
        .json(json!({ "code": code }))
        .await
        .assert_redirect();

    let account = TelegramAccount::for_user(ada.id).await?.expect("a connection");
    assert_eq!(account.status(), TelegramConnection::Connected);
    assert_eq!(account.chat_id, Some(CHAT));
    request("get", "/settings")
        .await
        .assert_inertia()
        .equals("telegram.status", "connected")
        .equals("telegram.start_url", serde_json::Value::Null);

    app.delete("/settings/telegram")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .await
        .assert_redirect();
    assert!(TelegramAccount::for_user(ada.id).await?.is_none());

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn five_wrong_codes_need_a_new_one(app: Application) -> laravel::Result<()> {
    feature::fake(features::telegram, true);
    let tenant = Tenant::factory().create().await?;
    let ada = member_of(&tenant).await?;
    let post = |path: &str| app.post(path).header("Host", &tenant.domain).acting_as(&ada);
    let verify = |code: &str| post("/settings/telegram/verification").json(json!({ "code": code }));

    post("/settings/telegram")
        .json(json!({ "username": "@Ada_Lovelace" }))
        .await
        .assert_redirect();
    let account = TelegramAccount::for_user(ada.id).await?.expect("a connection");
    let http = client::fake().with(
        "api.telegram.org/*/getUpdates",
        started(&account.start_token, "ada_lovelace"),
    );
    post("/settings/telegram/code").await.assert_redirect();
    let code = sent_code(&http);
    let wrong = if code == "000000" { "111111" } else { "000000" };

    for _ in 0..5 {
        verify(wrong).await.assert_invalid(&["code"]);
    }
    verify(&code)
        .await
        .assert_invalid_messages(&[("code", "Too many wrong codes. Send a new one.")]);

    let http = client::fake().with(
        "api.telegram.org/*/getUpdates",
        started(&account.start_token, "ada_lovelace"),
    );
    post("/settings/telegram/code").await.assert_redirect();
    verify(&sent_code(&http)).await.assert_redirect();
    assert_eq!(
        TelegramAccount::for_user(ada.id).await?.expect("a connection").status(),
        TelegramConnection::Connected
    );

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn only_the_named_account_gets_the_code(app: Application) -> laravel::Result<()> {
    feature::fake(features::telegram, true);
    let tenant = Tenant::factory().create().await?;
    let ada = member_of(&tenant).await?;
    let account = TelegramAccount::start(ada.id, "ada_lovelace").await?;

    let http = client::fake().with(
        "api.telegram.org/*/getUpdates",
        started(&account.start_token, "someone_else"),
    );
    app.post("/settings/telegram/code")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .await
        .assert_redirect();

    http.assert_not_sent(|request| request.url().ends_with("/sendMessage"));
    assert_eq!(
        TelegramAccount::for_user(ada.id).await?.expect("a connection").status(),
        TelegramConnection::WaitingForStart
    );

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn telegram_cannot_be_connected_while_it_is_switched_off(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let ada = member_of(&tenant).await?;

    app.get("/settings")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("telegram", serde_json::Value::Null);
    app.post("/settings/telegram")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .json(json!({ "username": "ada_lovelace" }))
        .await
        .assert_not_found();

    Ok(())
}

async fn connected(user: &User) -> laravel::Result<()> {
    create!(TelegramAccount {
        user_id: user.id,
        username: "someone".to_string(),
        start_token: laravel::str::random(32),
        attempts: 0,
        chat_id: Some(CHAT),
        verified_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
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
        path: Some("/workflows/1/review".to_string()),
    }
}

async fn telegram_deliveries(user: &User) -> laravel::Result<Vec<NotificationDelivery>> {
    NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(user.id) & NotificationDelivery::channel.eq(NotificationChannel::Telegram),
        )
        .get()
        .await
}

#[laravel::test(app = with_bot)]
async fn connected_members_of_organizations_that_opted_in_get_telegram_messages(
    _app: Application,
) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    let tenant = Tenant::factory().create().await?;
    tenant.features().activate(features::telegram_notifications).await?;
    let ada = member_of(&tenant).await?;
    let bob = member_of(&tenant).await?;
    connected(&ada).await?;

    notify(tenant.id, &[ada.id, bob.id], signature_requested()).await?;
    http.assert_nothing_sent();
    outbox::relay().await?;

    let deliveries = telegram_deliveries(&ada).await?;
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].status, DeliveryStatus::Sent);
    // Bob never connected Telegram, so it's skipped for him, saying so.
    let skipped = telegram_deliveries(&bob).await?;
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].status, DeliveryStatus::Skipped);
    assert_eq!(skipped[0].skip_reason, Some(SkipReason::NotConnected));

    http.assert_sent_count(1);
    http.assert_sent(|request| {
        let text = request.data()["text"].as_str().unwrap_or_default().to_string();
        request.data()["chat_id"].as_str() == Some(CHAT_ID)
            && text.contains(&format!("<b>{}</b>", tenant.name))
            && text.contains("Your signature is needed")
            && text.contains(&format!("://{}", tenant.domain))
    });

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn organizations_that_did_not_opt_in_send_nothing_to_telegram(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    let tenant = Tenant::factory().create().await?;
    let ada = member_of(&tenant).await?;
    connected(&ada).await?;

    notify(tenant.id, &[ada.id], signature_requested()).await?;
    outbox::relay().await?;

    let deliveries = telegram_deliveries(&ada).await?;
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].status, DeliveryStatus::Skipped);
    assert_eq!(deliveries[0].skip_reason, Some(SkipReason::NotOptedIn));
    http.assert_nothing_sent();

    // Nor do their settings offer it.
    app.get("/settings")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("notifications.1.channel", "email")
        .equals("notifications.2.channel", "in_app")
        .equals("telegram.organization_allows", false);
    app.put("/settings/notifications/signature_requested/telegram")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .json(json!({ "enabled": false }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn members_choose_which_notifications_go_to_telegram(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    feature::fake(features::telegram, true);
    let tenant = Tenant::factory().create().await?;
    tenant.features().activate(features::telegram_notifications).await?;
    let ada = member_of(&tenant).await?;
    connected(&ada).await?;

    app.get("/settings")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("notifications.2.type", "signature_requested")
        .equals("notifications.2.channel", "telegram")
        .equals("telegram.organization_allows", true);
    app.put("/settings/notifications/signature_requested/telegram")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .json(json!({ "enabled": false }))
        .await
        .assert_redirect();

    notify(tenant.id, &[ada.id], signature_requested()).await?;

    let deliveries = telegram_deliveries(&ada).await?;
    assert_eq!(deliveries[0].status, DeliveryStatus::Skipped);
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = with_bot)]
async fn the_inbox_lists_what_went_to_telegram_where_the_organization_sends_there(
    app: Application,
) -> laravel::Result<()> {
    let _http = client::fake();
    feature::fake(features::telegram, true);
    let tenant = Tenant::factory().create().await?;
    let ada = member_of(&tenant).await?;
    connected(&ada).await?;
    let inbox = || {
        app.get("/notifications?channel=telegram")
            .header("Host", &tenant.domain)
            .acting_as(&ada)
    };

    inbox().await.assert_inertia().equals("telegram_available", false);

    tenant.features().activate(features::telegram_notifications).await?;
    notify(tenant.id, &[ada.id], signature_requested()).await?;
    outbox::relay().await?;

    inbox()
        .await
        .assert_inertia()
        .equals("telegram_available", true)
        .equals("total", 1)
        .equals("notifications.0.channel", "telegram");

    Ok(())
}
