use app::events::document_uploaded::DocumentUploaded;
use app::events::user_notified::UserNotified;
use app::messages::Message;
use app::models::{Document, Tenant, TenantUser, User};
use laravel::broadcast;
use laravel::testing::prelude::*;

/// Tests discard broadcasts, which refuses every subscription; signing them needs Reverb.
fn app_with_reverb() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "paperless-test"),
            ("REVERB_APP_KEY", "paperless-test-key"),
            ("REVERB_APP_SECRET", "paperless-test-secret"),
        ])
        .create()
}

fn subscribe(channel: String) -> serde_json::Value {
    json!({ "socket_id": "1234.5678", "channel_name": channel })
}

#[laravel::test(app = app_with_reverb)]
async fn users_can_only_listen_to_their_own_notifications(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;

    app.post("/broadcasting/auth")
        .acting_as(&user)
        .json(subscribe(format!("presence-users.{}", user.id)))
        .await
        .assert_ok();

    app.post("/broadcasting/auth")
        .acting_as(&user)
        .json(subscribe(format!("presence-users.{}", other.id)))
        .await
        .assert_forbidden();

    app.post("/broadcasting/auth")
        .json(subscribe(format!("presence-users.{}", user.id)))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn messages_are_sent_to_the_users_channel(_app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let user = User::factory().create().await?;

    Message::warning("Your session ends in five minutes.")
        .title("Heads up")
        .send_to(user.id)
        .await?;
    Message::error("The upload failed.").send_to(user.id).await?;

    let channel = format!("presence-users.{}", user.id);
    broadcasts.assert_broadcasted_where::<UserNotified>(|event| {
        event.channels == [channel.as_str()]
            && event.payload
                == json!({ "type": "warning", "title": "Heads up", "message": "Your session ends in five minutes." })
    });
    broadcasts.assert_broadcasted_where::<UserNotified>(|event| {
        event.payload == json!({ "type": "error", "message": "The upload failed." })
    });

    Ok(())
}

#[laravel::test(app = app_with_reverb)]
async fn only_members_can_listen_for_their_organizations_documents(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(member.id)
        .create()
        .await?;

    let channel = || subscribe(format!("presence-tenants.{}.documents", tenant.id));

    app.post("/broadcasting/auth")
        .acting_as(&member)
        .json(channel())
        .await
        .assert_ok();

    app.post("/broadcasting/auth")
        .acting_as(&outsider)
        .json(channel())
        .await
        .assert_forbidden();

    app.post("/broadcasting/auth").json(channel()).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn finished_uploads_are_announced_to_the_organization(_app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let document = Document::factory().incomplete().create().await?;

    DocumentUploaded {
        document_id: document.id,
        tenant_id: document.tenant_id,
    }
    .dispatch()
    .await?;

    let channel = format!("presence-tenants.{}.documents", document.tenant_id);
    broadcasts.assert_broadcasted_where::<DocumentUploaded>(|event| {
        event.channels == [channel.as_str()] && event.payload == json!({ "document_id": document.id.to_string() })
    });

    Ok(())
}
