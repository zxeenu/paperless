// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::events::notifications::InboxNotificationArrived;
use app::models::{
    DeliveryStatus, NotificationChannel, NotificationDelivery, NotificationType, PermissionName,
    PlatformNotificationSetting, Rule, SettingLevel, SkipReason, Tenant, TenantUser, User, UserRole,
};
use app::notifications::{Notification, NotificationEmail, notify, outbox};
use app::testing::grant;
use laravel::testing::prelude::*;
use laravel::{broadcast, mail};
use serde_json::json;

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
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

async fn delivery(user: &User, channel: NotificationChannel) -> laravel::Result<NotificationDelivery> {
    Ok(NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(user.id) & NotificationDelivery::channel.eq(channel))
        .order_by(NotificationDelivery::created_at.desc())
        .first()
        .await?
        .expect("a delivery was recorded"))
}

#[laravel::test]
async fn notifications_go_to_the_inbox_and_by_email(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let signer = member_of(&tenant).await?;

    notify(tenant.id, &[signer.id, signer.id], signature_requested()).await?;

    let in_app = delivery(&signer, NotificationChannel::InApp).await?;
    assert_eq!(in_app.status, DeliveryStatus::Sent);
    assert!(in_app.read_at.is_none());
    // Email waits in the outbox until the relay finds it.
    assert_eq!(
        delivery(&signer, NotificationChannel::Email).await?.status,
        DeliveryStatus::Pending
    );
    mail.assert_nothing_sent();
    outbox::relay().await?;
    let email = delivery(&signer, NotificationChannel::Email).await?;
    assert_eq!(email.status, DeliveryStatus::Sent);
    assert_eq!(email.attempts, 1);
    assert!(email.sent_at.is_some() && email.claim_id.is_none());

    let channel = format!("presence-users.{}", signer.id);
    broadcasts.assert_broadcasted_where::<InboxNotificationArrived>(|event| {
        event.channels == [channel.as_str()]
            && event.payload["notification"]["id"] == in_app.id.to_string()
            && event.payload["notification"]["tenant_id"] == tenant.id.to_string()
    });
    broadcasts.assert_broadcasted_times::<InboxNotificationArrived>(1);

    // On the organization's domain, with the scheme and port of `APP_URL`.
    mail.assert_sent_where::<NotificationEmail>(|sent| {
        let url = sent.mailable().url.clone().unwrap_or_default();
        sent.has_to(signer.email.as_str())
            && sent.subject() == "Your signature is needed"
            && url.contains(&format!("://{}", tenant.domain))
            && url.ends_with("/workflows/1/review")
    });
    // Sent once, however often the relay runs.
    outbox::relay().await?;
    mail.assert_sent_times::<NotificationEmail>(1);

    Ok(())
}

#[laravel::test]
async fn each_level_decides_unless_the_one_above_allows_no_changes(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let _broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ManageNotifications).await?;
    let member = member_of(&tenant).await?;
    let email = "/organization/notification-settings/signature_requested/email";
    let my_email = "/settings/notifications/signature_requested/email";
    let put = |user: &User, path: &str, body: serde_json::Value| {
        app.put(path).header("Host", &tenant.domain).acting_as(user).json(body)
    };

    // A member turns email off for themselves.
    put(&member, my_email, json!({ "enabled": false }))
        .await
        .assert_redirect();
    notify(tenant.id, &[member.id], signature_requested()).await?;
    let skipped = delivery(&member, NotificationChannel::Email).await?;
    assert_eq!(skipped.status, DeliveryStatus::Skipped);
    assert_eq!(skipped.skipped_by, Some(SettingLevel::User));
    assert_eq!(skipped.skip_reason, Some(SkipReason::Setting));
    assert_eq!(
        delivery(&member, NotificationChannel::InApp).await?.status,
        DeliveryStatus::Sent
    );

    // The organization makes it mandatory: the member's choice no longer counts, and can't change.
    put(&admin, email, json!({ "enabled": true, "overridable": false }))
        .await
        .assert_redirect();
    notify(tenant.id, &[member.id], signature_requested()).await?;
    assert_eq!(
        delivery(&member, NotificationChannel::Email).await?.status,
        DeliveryStatus::Pending
    );
    put(&member, my_email, json!({ "enabled": false }))
        .await
        .assert_status(409);

    app.get("/settings")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("notifications.1.type", "signature_requested")
        .equals("notifications.1.channel", "email")
        .equals("notifications.1.enabled", true)
        .equals("notifications.1.can_change", false)
        .equals("notifications.1.decided_by", "organization");

    // The platform turns it off everywhere: the organization can't change it either.
    PlatformNotificationSetting::set(
        NotificationType::SignatureRequested,
        NotificationChannel::Email,
        Rule {
            enabled: false,
            overridable: false,
        },
        admin.id,
    )
    .await?;
    notify(tenant.id, &[member.id], signature_requested()).await?;
    let skipped = delivery(&member, NotificationChannel::Email).await?;
    assert_eq!(skipped.status, DeliveryStatus::Skipped);
    assert_eq!(skipped.skipped_by, Some(SettingLevel::Platform));
    put(&admin, email, json!({ "enabled": true, "overridable": true }))
        .await
        .assert_status(409);

    // Unknown notifications and channels aren't there.
    put(
        &member,
        "/settings/notifications/signature_requested/carrier_pigeon",
        json!({ "enabled": true }),
    )
    .await
    .assert_client_error();

    Ok(())
}

#[laravel::test]
async fn only_permitted_members_manage_the_organizations_notifications(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;
    let admin = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ManageNotifications).await?;

    app.get("/organization/notifications")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.put("/organization/notification-settings/workflow_approved/in_app")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .json(json!({ "enabled": false, "overridable": true }))
        .await
        .assert_forbidden();

    let _broadcasts = broadcast::fake();
    let _mail = mail::fake();
    notify(tenant.id, &[member.id], signature_requested()).await?;
    let elsewhere = Tenant::factory().create().await?;
    let outsider = member_of(&elsewhere).await?;
    notify(elsewhere.id, &[outsider.id], signature_requested()).await?;

    app.get("/organization/notifications")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_manage_notifications", true)
        .equals("settings.0.can_change", true)
        // In the app, by email, and Telegram skipped.
        .equals("total", 3)
        .equals("deliveries.0.user.id", member.id.to_string());

    Ok(())
}

#[laravel::test]
async fn platform_admins_set_notifications_for_every_organization(app: Application) -> laravel::Result<()> {
    let admin = User::factory()
        .state(|user, _| user.role(UserRole::PlatformAdmin))
        .create()
        .await?;
    let platform = laravel::config()
        .section::<app::config::domains::Domains>()
        .platform
        .clone();

    app.put("/platform/notification-settings/workflow_rejected/email")
        .header("Host", &platform)
        .acting_as(&admin)
        .json(json!({ "enabled": false, "overridable": false }))
        .await
        .assert_redirect();

    app.get("/platform/notifications")
        .header("Host", &platform)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("settings.5.type", "workflow_rejected")
        .equals("settings.5.channel", "email")
        .equals("settings.5.enabled", false)
        .equals("settings.5.overridable", false)
        .equals("settings.5.is_set", true);

    app.delete("/platform/notification-settings/workflow_rejected/email")
        .header("Host", &platform)
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(!PlatformNotificationSetting::query().exists().await?);

    Ok(())
}

#[laravel::test]
async fn people_read_their_own_inbox(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let _mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let reader = member_of(&tenant).await?;
    let other = member_of(&tenant).await?;
    notify(tenant.id, &[reader.id, other.id], signature_requested()).await?;
    notify(tenant.id, &[reader.id], signature_requested()).await?;
    let first = NotificationDelivery::inbox(tenant.id, reader.id)
        .order_by(NotificationDelivery::created_at.asc())
        .first()
        .await?
        .expect("an inbox notification");

    app.get("/notifications/recent")
        .header("Host", &tenant.domain)
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_json_path_where("unread_count", |count: u64| count == 2)
        .assert_json_path_where("notifications", |items: Vec<serde_json::Value>| items.len() == 2);

    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("unread_notifications", 2);

    app.post("/notification-reads")
        .header("Host", &tenant.domain)
        .acting_as(&reader)
        .json(json!({ "id": first.id }))
        .await
        .assert_ok()
        .assert_json_path_where("unread_count", |count: u64| count == 1);

    // Someone else's notification stays unread.
    let theirs = NotificationDelivery::inbox(tenant.id, other.id)
        .first()
        .await?
        .expect("their notification");
    app.post("/notification-reads")
        .header("Host", &tenant.domain)
        .acting_as(&reader)
        .json(json!({ "id": theirs.id }))
        .await
        .assert_ok();
    assert!(NotificationDelivery::find_or_fail(theirs.id).await?.read_at.is_none());

    app.post("/notification-reads")
        .header("Host", &tenant.domain)
        .acting_as(&reader)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path_where("unread_count", |count: u64| count == 0);

    app.get("/notifications")
        .header("Host", &tenant.domain)
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 2)
        .equals("unread_count", 0);

    Ok(())
}

#[laravel::test]
async fn admins_see_one_persons_notifications_on_each_channel(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let _mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant).await?;
    let signer = member_of(&tenant).await?;
    let other = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ManageNotifications).await?;
    notify(tenant.id, &[signer.id, other.id], signature_requested()).await?;

    let list = |query: String| {
        app.get(format!("/organization/notifications{query}"))
            .header("Host", &tenant.domain)
            .acting_as(&admin)
    };

    list(String::new())
        .await
        .assert_inertia()
        .has_count("deliveries", 6)
        .has_count("members", 3);
    list(format!("?user_id={}", signer.id))
        .await
        .assert_inertia()
        .has_count("deliveries", 3)
        .equals("deliveries.0.user.id", signer.id.to_string());
    list(format!("?user_id={}&channel=email", signer.id))
        .await
        .assert_inertia()
        .has_count("deliveries", 1)
        .equals("deliveries.0.channel", "email");
    list("?type=workflow_recalled".to_string())
        .await
        .assert_inertia()
        .has_count("deliveries", 0);

    // The platform finds the same person across organizations.
    let platform_admin = User::factory()
        .state(|user, _| user.role(UserRole::PlatformAdmin))
        .create()
        .await?;
    let platform = laravel::config()
        .section::<app::config::domains::Domains>()
        .platform
        .clone();
    app.get(format!("/platform/notifications?user_id={}&channel=in_app", signer.id))
        .header("Host", &platform)
        .acting_as(&platform_admin)
        .await
        .assert_inertia()
        .has_count("deliveries", 1)
        .equals("filtered_user.id", signer.id.to_string());

    Ok(())
}

#[laravel::test]
async fn people_see_what_was_emailed_to_them(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let _mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let reader = member_of(&tenant).await?;
    let other = member_of(&tenant).await?;
    notify(tenant.id, &[reader.id, other.id], signature_requested()).await?;
    outbox::relay().await?;

    let inbox = |query: &str| {
        app.get(format!("/notifications{query}"))
            .header("Host", &tenant.domain)
            .acting_as(&reader)
    };

    inbox("")
        .await
        .assert_inertia()
        .has_count("notifications", 1)
        .equals("notifications.0.channel", "in_app");
    inbox("?channel=email")
        .await
        .assert_inertia()
        .has_count("notifications", 1)
        .equals("notifications.0.channel", "email")
        .equals("notifications.0.title", "Your signature is needed");
    inbox("?channel=all")
        .await
        .assert_inertia()
        .has_count("notifications", 2);

    // Email never counts as unread.
    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&reader)
        .await
        .assert_inertia()
        .equals("unread_notifications", 1);

    Ok(())
}

#[laravel::test]
async fn by_default_only_what_needs_people_is_emailed(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let _broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let starter = member_of(&tenant).await?;

    notify(
        tenant.id,
        &[starter.id],
        Notification {
            r#type: NotificationType::WorkflowApproved,
            title: app::text!("notifications.workflowApproved2"),
            body: app::text!("notifications.everyoneApproved2", workflow = "contract.pdf"),
            path: None,
        },
    )
    .await?;

    assert_eq!(
        delivery(&starter, NotificationChannel::InApp).await?.status,
        DeliveryStatus::Sent
    );
    let email = delivery(&starter, NotificationChannel::Email).await?;
    assert_eq!(email.status, DeliveryStatus::Skipped);
    assert_eq!(email.skipped_by, Some(SettingLevel::Default));
    outbox::relay().await?;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn nothing_reaches_someone_outside_the_organization(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    let outsider = member_of(&elsewhere).await?;

    notify(tenant.id, &[outsider.id], signature_requested()).await?;

    for channel in [NotificationChannel::InApp, NotificationChannel::Email] {
        let delivery = delivery(&outsider, channel).await?;
        assert_eq!(delivery.status, DeliveryStatus::Skipped);
        assert_eq!(delivery.skip_reason, Some(SkipReason::NotMember));
    }
    outbox::relay().await?;
    assert!(mail.queued::<NotificationEmail>().is_empty());
    assert!(mail.sent::<NotificationEmail>().is_empty());

    Ok(())
}

#[laravel::test]
async fn platform_admins_send_themselves_a_test_in_every_language(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let admin = User::factory()
        .state(|user, _| user.role(UserRole::PlatformAdmin))
        .create()
        .await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(admin.id)
        .create()
        .await?;
    let elsewhere = Tenant::factory().create().await?;
    let platform = laravel::config()
        .section::<app::config::domains::Domains>()
        .platform
        .clone();
    let send = |tenant_id: String| {
        app.post("/platform/notification-tests")
            .header("Host", &platform)
            .acting_as(&admin)
            .json(json!({ "tenant_id": tenant_id }))
    };

    // Only in an organization they belong to, where the deliveries can reach them.
    send(elsewhere.id.to_string()).await.assert_invalid(&["tenant_id"]);
    send(tenant.id.to_string()).await.assert_redirect();

    let sent = NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(admin.id))
        .get()
        .await?;
    assert_eq!(sent.len(), 6, "one per language on each channel");
    for (language, title) in [("en", "Test notification"), ("dv", "ޓެސްޓް ނޮޓިފިކޭޝަން")] {
        let of = |channel| {
            sent.iter()
                .find(|delivery| delivery.language == language && delivery.channel == channel)
                .expect("a delivery in each language on each channel")
        };
        assert!(sent.iter().all(|delivery| delivery.r#type == NotificationType::Test));
        assert_eq!(of(NotificationChannel::InApp).status, DeliveryStatus::Sent);
        assert_eq!(of(NotificationChannel::InApp).title, title);
        // Email isn't on for this type by default; a test goes whatever the settings say.
        assert_eq!(of(NotificationChannel::Email).status, DeliveryStatus::Pending);
        assert_eq!(
            of(NotificationChannel::Telegram).skip_reason,
            Some(SkipReason::TelegramOff)
        );
    }

    // Through the outbox, each email in its own language.
    outbox::relay().await?;
    for (language, subject) in [("en", "Test notification"), ("dv", "ޓެސްޓް ނޮޓިފިކޭޝަން")] {
        mail.assert_sent_where::<NotificationEmail>(|email| {
            email.has_to(admin.email.as_str()) && email.mailable().language == language && email.subject() == subject
        });
    }

    // Never from someone who isn't a platform admin.
    let member = member_of(&tenant).await?;
    app.post("/platform/notification-tests")
        .header("Host", &platform)
        .acting_as(&member)
        .json(json!({ "tenant_id": tenant.id }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn platform_admins_test_one_type_in_the_languages_and_channels_they_choose(
    app: Application,
) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = User::factory()
        .state(|user, _| user.role(UserRole::PlatformAdmin))
        .create()
        .await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(admin.id)
        .create()
        .await?;
    let platform = laravel::config()
        .section::<app::config::domains::Domains>()
        .platform
        .clone();
    let send = |body: serde_json::Value| {
        app.post("/platform/notification-tests")
            .header("Host", &platform)
            .acting_as(&admin)
            .json(body)
    };

    send(json!({ "tenant_id": tenant.id, "type": "workflow_rejected", "languages": ["xx"], "channels": [] }))
        .await
        .assert_invalid(&["languages", "channels"]);
    send(json!({ "tenant_id": tenant.id, "type": "workflow_rejected", "languages": ["dv"], "channels": ["email"] }))
        .await
        .assert_redirect();

    let sent = NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(admin.id))
        .get()
        .await?;
    assert_eq!(sent.len(), 1, "only the language and channel chosen");
    assert_eq!(sent[0].r#type, NotificationType::WorkflowRejected);
    assert_eq!(sent[0].channel, NotificationChannel::Email);
    assert_eq!(sent[0].language, "dv");
    assert_eq!(sent[0].status, DeliveryStatus::Pending, "whatever the settings say");
    // In the type's own words, with made-up values.
    assert_eq!(
        sent[0].body,
        app::text!(
            "notifications.rejected2",
            actor = admin.name,
            workflow = "Sample workflow",
            reason = "This is a test."
        )
        .in_language("dv")
    );

    Ok(())
}

#[laravel::test]
async fn notifications_are_previewed_on_every_channel_in_every_language(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;
    let admin = member_of(&tenant).await?;
    grant(tenant.id, &admin, PermissionName::ManageNotifications).await?;

    app.get("/organization/notification-previews/workflow_rejected")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    let response = app
        .get("/organization/notification-previews/workflow_rejected")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await;
    response.assert_ok();
    let previews = response.json();
    assert_eq!(previews["language"], "en");
    let english = &previews["previews"][0];
    assert_eq!(english["language"], "en");
    assert_eq!(english["title"], "Workflow rejected");
    assert_eq!(english["email_subject"], "Workflow rejected");
    // The email as the mailer renders it, linking to the organization's own domain.
    let html = english["email_html"].as_str().unwrap_or_default();
    assert!(html.contains("Sample workflow") && html.contains(&tenant.domain));
    assert!(
        english["email_text"]
            .as_str()
            .unwrap_or_default()
            .contains("Sample workflow")
    );
    // From the organization, by the person looking.
    let telegram = english["telegram"].as_str().unwrap_or_default();
    assert!(telegram.starts_with(&format!("<b>{}</b>", tenant.name)) && telegram.contains(&admin.name));
    assert_eq!(previews["previews"][1]["language"], "dv");
    assert_eq!(previews["previews"][1]["rtl"], true);
    assert_eq!(
        previews["previews"][1]["title"],
        app::text!("notifications.workflowRejected2").in_language("dv")
    );
    // Only the channels the organization has: Telegram isn't switched on for it.
    assert_eq!(previews["channels"], json!(["in_app", "email"]));

    // Only the languages it may turn on.
    let mut dhivehi = app::models::Language::query()
        .filter(app::models::Language::code.eq("dv"))
        .first()
        .await?
        .expect("Dhivehi is seeded");
    laravel::model::update!(dhivehi { enabled: false }).await?;
    let previews = app
        .get("/organization/notification-previews/workflow_rejected")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .json();
    assert_eq!(previews["previews"].as_array().map(Vec::len), Some(1));
    assert_eq!(previews["previews"][0]["language"], "en");

    // The platform sees the same, from a made-up organization; no tenant is needed.
    let platform_admin = User::factory()
        .state(|user, _| user.role(UserRole::PlatformAdmin))
        .create()
        .await?;
    let platform = laravel::config()
        .section::<app::config::domains::Domains>()
        .platform
        .clone();
    let response = app
        .get("/platform/notification-previews/test")
        .header("Host", &platform)
        .acting_as(&platform_admin)
        .await;
    response.assert_ok();
    let previews = response.json();
    assert_eq!(previews["previews"][0]["title"], "Test notification");
    // The platform sees every language and channel, whatever's turned on.
    assert_eq!(previews["previews"].as_array().map(Vec::len), Some(2));
    assert_eq!(previews["channels"], json!(["in_app", "email", "telegram"]));
    assert!(
        previews["previews"][0]["telegram"]
            .as_str()
            .unwrap_or_default()
            .starts_with("<b>Sample organization</b>")
    );
    app.get("/platform/notification-previews/test")
        .header("Host", &platform)
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}
