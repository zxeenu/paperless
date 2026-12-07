use app::events::user_notified::UserNotified;
use app::messages::Message;
use app::models::{Document, User};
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
        .json(subscribe(format!("private-users.{}", user.id)))
        .await
        .assert_ok();

    app.post("/broadcasting/auth")
        .acting_as(&user)
        .json(subscribe(format!("private-users.{}", other.id)))
        .await
        .assert_forbidden();

    app.post("/broadcasting/auth")
        .json(subscribe(format!("private-users.{}", user.id)))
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

    let channel = format!("private-users.{}", user.id);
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
async fn only_the_uploader_can_listen_for_an_upload_finishing(app: Application) -> laravel::Result<()> {
    let uploader = User::factory().create().await?;
    let colleague = User::factory().create().await?;
    let uploading = Document::factory()
        .uploaded_by(uploader.id)
        .incomplete()
        .create()
        .await?;
    let uploaded = Document::factory().uploaded_by(uploader.id).create().await?;

    let channel = |document: &Document| subscribe(format!("private-documents.{}", document.id));

    app.post("/broadcasting/auth")
        .acting_as(&uploader)
        .json(channel(&uploading))
        .await
        .assert_ok();

    app.post("/broadcasting/auth")
        .acting_as(&colleague)
        .json(channel(&uploading))
        .await
        .assert_forbidden();

    app.post("/broadcasting/auth")
        .json(channel(&uploading))
        .await
        .assert_forbidden();

    app.post("/broadcasting/auth")
        .acting_as(&uploader)
        .json(channel(&uploaded))
        .await
        .assert_forbidden();

    Ok(())
}
