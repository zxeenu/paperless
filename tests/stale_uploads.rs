use app::events::document_uploaded::{DocumentRefused, DocumentUploaded};
use app::jobs::{CheckStaleUploads, MAX_UPLOAD_CHECKS};
use app::models::{Document, NotificationChannel, NotificationDelivery, NotificationType, Tenant, TenantUser, User};
use app::testing::pdf;
use laravel::testing::prelude::*;
use laravel::{broadcast, storage};

async fn pending_upload() -> laravel::Result<(User, Document)> {
    let tenant = Tenant::factory().create().await?;
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .incomplete()
        .create()
        .await?;

    Ok((user, document))
}

#[laravel::test]
async fn recent_uploads_are_left_alone(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let (_, document) = pending_upload().await?;

    app.travel(4.minutes());
    app.job(CheckStaleUploads).await.assert_succeeded();

    let document = Document::find_or_fail(document.id).await?;
    assert_eq!(document.upload_check_attempts, 0);
    assert!(document.deleted_at.is_none());

    Ok(())
}

#[laravel::test]
async fn a_stalled_upload_whose_file_arrived_is_completed(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let (_, document) = pending_upload().await?;
    storage::put(&document.storage_key, pdf()).await?;

    app.travel(6.minutes());
    app.job(CheckStaleUploads).await.assert_succeeded();

    let document = Document::find_or_fail(document.id).await?;
    assert!(document.upload_ended.is_some());
    assert!(document.sha256.is_some());
    broadcasts.assert_broadcasted::<DocumentUploaded>();

    Ok(())
}

#[laravel::test]
async fn a_stalled_upload_that_isnt_a_pdf_is_refused(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let (_, document) = pending_upload().await?;
    storage::put(&document.storage_key, b"not a pdf".to_vec()).await?;

    app.travel(6.minutes());
    app.job(CheckStaleUploads).await.assert_succeeded();

    assert!(Document::find_or_fail(document.id).await?.deleted_at.is_some());
    assert!(!storage::exists(&document.storage_key).await?);

    Ok(())
}

#[laravel::test]
async fn a_missing_file_is_looked_for_a_few_times_then_given_up_on(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let (user, document) = pending_upload().await?;

    for attempt in 1..MAX_UPLOAD_CHECKS {
        app.travel(5.minutes());
        app.job(CheckStaleUploads).await.assert_succeeded();

        let pending = Document::find_or_fail(document.id).await?;
        assert_eq!(pending.upload_check_attempts, attempt);
        assert!(pending.deleted_at.is_none());
    }

    app.travel(5.minutes());
    app.job(CheckStaleUploads).await.assert_succeeded();

    assert!(Document::find_or_fail(document.id).await?.deleted_at.is_some());
    broadcasts.assert_broadcasted::<DocumentRefused>();

    let notification = NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(user.id) & NotificationDelivery::r#type.eq(NotificationType::UploadFailed),
        )
        .first()
        .await?
        .expect("the uploader is told");
    assert!(notification.body.contains(&document.original_filename));

    // Given up on, it isn't looked at again.
    app.travel(5.minutes());
    app.job(CheckStaleUploads).await.assert_succeeded();
    assert_eq!(
        NotificationDelivery::query()
            .filter(NotificationDelivery::user_id.eq(user.id))
            .count()
            .await?,
        notification_channels()
    );

    Ok(())
}

/// One delivery per channel for a single notification.
/// One delivery per channel: in the app and by email. Telegram isn't one for someone who never
/// connected it.
fn notification_channels() -> u64 {
    NotificationType::UploadFailed
        .channels()
        .iter()
        .filter(|channel| **channel != NotificationChannel::Telegram)
        .count() as u64
}
