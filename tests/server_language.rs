// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::i18n;
use app::models::{
    NotificationChannel, NotificationDelivery, NotificationType, PermissionName, Tenant, TenantUser, User,
};
use app::notifications::{Notification, NotificationEmail, notify, outbox};
use app::testing::grant;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn member_of(tenant: &Tenant, permission: PermissionName) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;
    grant(tenant.id, &user, permission).await?;

    Ok(user)
}

fn dhivehi(key: &str) -> &'static str {
    i18n::message("dv", key).expect("the message has Dhivehi")
}

#[laravel::test]
async fn messages_come_back_in_the_language_the_page_is_shown_in(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let manager = member_of(&acme, PermissionName::ManageGroups).await?;

    let created = app
        .post("/groups")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .cookie("language", "dv")
        .json(json!({ "name": "HR", "member_ids": [], "sharer_ids": [] }))
        .await;
    created.assert_redirect();

    let message = app
        .get("/groups")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .with_cookies_from(&created)
        .await
        .assert_inertia()
        .page()
        .flash
        .get("message")
        .expect("a message")
        .to_string();
    let expected = i18n::translate("dv", "users.theGroupWasCreated", &[("group", "HR".into())]);
    assert!(message.contains(&expected), "{message}");

    Ok(())
}

#[laravel::test]
async fn field_errors_come_back_in_the_language_the_page_is_shown_in(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let manager = member_of(&acme, PermissionName::ManageGroups).await?;
    let required = i18n::translate(
        "dv",
        "validation.required",
        &[("attribute", dhivehi("validation.attributes.name").into())],
    );

    // A form, which gets them back in the session...
    app.post("/groups")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .cookie("language", "dv")
        .header("X-Inertia", "true")
        .json(json!({ "member_ids": [], "sharer_ids": [] }))
        .await
        .assert_invalid_messages(&[("name", required.as_str())]);

    // ...and a request that asks for JSON.
    let answer = app
        .post("/groups")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .cookie("language", "dv")
        .header("Accept", "application/json")
        .json(json!({ "member_ids": [], "sharer_ids": [] }))
        .await;
    answer.assert_status(422);
    let body: serde_json::Value = answer.json();
    assert_eq!(body["errors"]["name"][0], json!(required));
    assert_eq!(body["message"], json!(required));

    // A page in English, or without the cookie, gets English.
    app.post("/groups")
        .header("Host", &acme.domain)
        .acting_as(&manager)
        .cookie("language", "en")
        .header("X-Inertia", "true")
        .json(json!({ "member_ids": [], "sharer_ids": [] }))
        .await
        .assert_invalid_messages(&[("name", "The name field is required.")]);

    Ok(())
}

#[laravel::test]
async fn the_platform_answers_in_english_whatever_the_cookie_says(app: Application) -> laravel::Result<()> {
    app.post("/login")
        .header("Host", PLATFORM)
        .cookie("language", "dv")
        .header("X-Inertia", "true")
        .json(json!({ "email": "nobody@example.com" }))
        .await
        .assert_invalid_messages(&[("password", "The password field is required.")]);

    Ok(())
}

#[laravel::test]
async fn an_organization_on_the_platforms_domain_answers_in_the_chosen_language(
    app: Application,
) -> laravel::Result<()> {
    let mut acme = Tenant::factory().create().await?;
    acme.update().domain(PLATFORM.to_string()).await?;
    let required = i18n::translate(
        "dv",
        "validation.required",
        &[("attribute", dhivehi("validation.attributes.password").into())],
    );

    app.post("/login")
        .header("Host", PLATFORM)
        .cookie("language", "dv")
        .header("X-Inertia", "true")
        .json(json!({ "email": "nobody@example.com" }))
        .await
        .assert_invalid_messages(&[("password", required.as_str())]);

    Ok(())
}

#[laravel::test]
async fn notifications_are_written_in_the_organizations_notification_language(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let manager = member_of(&acme, PermissionName::ManageOrganization).await?;
    let notification = || Notification {
        r#type: NotificationType::SignatureRequested,
        title: app::text!("notifications.wasntUploaded2", filename = "scan.pdf"),
        body: app::text!("notifications.theUploadOfNever", filename = "scan.pdf"),
        path: None,
    };
    let latest_title = async || -> laravel::Result<String> {
        Ok(NotificationDelivery::query()
            .filter(
                NotificationDelivery::user_id.eq(manager.id)
                    & NotificationDelivery::channel.eq(NotificationChannel::InApp),
            )
            .order_by(NotificationDelivery::created_at.desc())
            .first()
            .await?
            .expect("a delivery")
            .title)
    };

    notify(acme.id, &[manager.id], notification()).await?;
    assert_eq!(latest_title().await?, "scan.pdf wasn't uploaded");

    for (key, value) in [
        ("languages.extra", json!(["dv"])),
        ("notifications.language", json!("dv")),
        ("notifications.mode", json!("language")),
    ] {
        app.put(format!("/organization/configs/{key}"))
            .header("Host", &acme.domain)
            .acting_as(&manager)
            .json(json!({ "value": value }))
            .await
            .assert_redirect();
    }

    let mail = mail::fake();
    notify(acme.id, &[manager.id], notification()).await?;
    let title = i18n::translate("dv", "notifications.wasntUploaded2", &[("filename", "scan.pdf".into())]);
    assert_eq!(latest_title().await?, title);

    // Its email too, laid out right to left.
    let body = i18n::translate(
        "dv",
        "notifications.theUploadOfNever",
        &[("filename", "scan.pdf".into())],
    );
    outbox::relay().await?;
    mail.assert_sent_where::<NotificationEmail>(|sent| {
        let html = sent.html().unwrap_or_default();
        sent.subject() == title && html.contains(r#"dir="rtl""#) && html.contains(&body)
    });

    Ok(())
}
