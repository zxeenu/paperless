use app::live_updates;
use app::models::{Tenant, TenantUser, User};
use laravel::http::client;
use laravel::testing::prelude::*;

const PLATFORM: &str = "platform.paperless.test";

/// Signing subscriptions and closing connections both need Reverb.
fn app_with_reverb() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "paperless-test"),
            ("REVERB_APP_KEY", "paperless-test-key"),
            ("REVERB_APP_SECRET", "paperless-test-secret"),
            ("REVERB_HOST", "reverb.test"),
            ("REVERB_PORT", "8080"),
            ("REVERB_SCHEME", "http"),
        ])
        .create()
}

fn subscribe(channel: String) -> serde_json::Value {
    json!({ "socket_id": "1234.5678", "channel_name": channel })
}

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

/// Whether a request asked Reverb to close `user`'s connections, signed with the app's key.
fn closes_connections_of(request: &client::Request, user: &User) -> bool {
    let url = request.url();
    url.starts_with(&format!(
        "http://reverb.test:8080/apps/paperless-test/users/{}/terminate_connections?",
        live_updates::member_id(user.id)
    )) && url.contains("auth_key=paperless-test-key")
        && url.contains("auth_signature=")
}

#[laravel::test(app = app_with_reverb)]
async fn subscribers_are_known_to_reverb_by_an_id_nobody_can_trace(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;

    let response = app
        .post("/broadcasting/auth")
        .acting_as(&member)
        .json(subscribe(format!("presence-tenants.{}.workflows", tenant.id)))
        .await;
    response.assert_ok();

    let channel_data: serde_json::Value =
        serde_json::from_str(response.json()["channel_data"].as_str().expect("channel data"))?;
    let member_id = channel_data["user_id"].as_str().expect("a member id").to_string();
    assert_eq!(member_id, live_updates::member_id(member.id));
    assert!(!member_id.contains(&member.id.to_string()));
    assert_eq!(channel_data["user_info"], json!({}));

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn a_disabled_account_cant_listen(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let mut member = member_of(&tenant).await?;
    member.update().disabled_at(Some(laravel::now().timestamp())).await?;
    let member = User::find_or_fail(member.id).await?;

    for channel in [
        format!("presence-users.{}", member.id),
        format!("presence-tenants.{}.documents", tenant.id),
        format!("presence-tenants.{}.workflows", tenant.id),
    ] {
        app.post("/broadcasting/auth")
            .acting_as(&member)
            .json(subscribe(channel))
            .await
            .assert_forbidden();
    }

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn removing_a_member_closes_their_connections(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant).await?;
    let member = member_of(&tenant).await?;

    TenantUser::remove(tenant.id, member.id, admin.id).await?;

    http.assert_sent_count(1);
    http.assert_sent(|request| request.method() == "POST" && closes_connections_of(request, &member));

    // Reconnecting, they can no longer join the organization's channels.
    app.post("/broadcasting/auth")
        .acting_as(&member)
        .json(subscribe(format!("presence-tenants.{}.documents", tenant.id)))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn disabling_an_account_closes_its_connections(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let admin = User::factory().admin().create().await?;
    let user = User::factory().create().await?;
    let save = |disabled: bool| {
        app.patch(format!("/platform/users/{}", user.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({ "name": user.name, "email": user.email, "platform_admin": false, "disabled": disabled }))
    };

    save(false).await.assert_redirect();
    http.assert_nothing_sent();

    save(true).await.assert_redirect();
    http.assert_sent_count(1);
    http.assert_sent(|request| closes_connections_of(request, &user));

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn an_unreachable_reverb_doesnt_stop_a_removal(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("reverb.test*", client::response().status(503));
    let tenant = Tenant::factory().create().await?;
    let admin = member_of(&tenant).await?;
    let member = member_of(&tenant).await?;

    TenantUser::remove(tenant.id, member.id, admin.id).await?;

    assert!(!TenantUser::is_member(tenant.id, member.id).await?);

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn impersonating_hears_only_the_organization_it_started_in(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    let impersonator = member_of(&tenant).await?;
    let member = member_of(&tenant).await?;
    TenantUser::factory()
        .for_tenant(elsewhere.id)
        .for_user(member.id)
        .create()
        .await?;
    let listen = |channel: String| {
        app.post("/broadcasting/auth")
            .acting_as(&member)
            .with_session(json!({ "impersonator_id": impersonator.id, "impersonated_tenant_id": tenant.id }))
            .json(subscribe(channel))
    };

    listen(format!("presence-tenants.{}.documents", tenant.id))
        .await
        .assert_ok();
    listen(format!("presence-tenants.{}.documents", elsewhere.id))
        .await
        .assert_forbidden();
    // Their own channel carries messages from every organization they're in.
    listen(format!("presence-users.{}", member.id)).await.assert_forbidden();

    Ok(())
}
