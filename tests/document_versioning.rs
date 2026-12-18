// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{Document, DocumentWorkflow, Tenant};
use laravel::testing::prelude::*;

#[laravel::test]
async fn documents_start_at_version_one(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    assert_eq!(document.version, 1);

    Ok(())
}

#[laravel::test]
async fn document_updates_increment_the_version(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    let updated = document.rename("renamed.pdf".to_string()).await?;

    assert!(updated);

    let reloaded = Document::query()
        .filter(Document::id.eq(document.id))
        .first()
        .await?
        .expect("Document should exist");

    assert_eq!(reloaded.original_filename, "renamed.pdf");
    assert_eq!(reloaded.version, 2);

    Ok(())
}

#[laravel::test]
async fn stale_document_updates_are_rejected(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    // First update succeeds.
    assert!(document.rename("first-update.pdf".to_string()).await?);

    // Second update uses the now-stale version.
    assert!(!document.rename("stale-update.pdf".to_string()).await?);

    let reloaded = Document::query()
        .filter(Document::id.eq(document.id))
        .first()
        .await?
        .expect("Document should exist");

    assert_eq!(reloaded.original_filename, "first-update.pdf");
    assert_eq!(reloaded.version, 2);

    Ok(())
}

#[laravel::test]
async fn concurrent_versioned_updates_from_the_same_version_have_one_winner(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    // Two requests that both loaded the document at version 1.
    let first = Document::find(document.id).await?.expect("Document should exist");
    let second = Document::find(document.id).await?.expect("Document should exist");

    let (first_changed, second_changed) = tokio::join!(
        first.versioned_update().original_filename("first.pdf"),
        second.versioned_update().original_filename("second.pdf"),
    );

    assert_eq!(first_changed? + second_changed?, 1);

    let reloaded = Document::find(document.id).await?.expect("Document should exist");

    assert_eq!(reloaded.version, 2);
    assert!(["first.pdf", "second.pdf"].contains(&reloaded.original_filename.as_str()));

    Ok(())
}

#[laravel::test]
async fn versioned_updates_refresh_updated_at(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    let stale: laravel::time::Timestamp = (laravel::now() - laravel::time::ToSpan::days(1)).into();
    assert_eq!(document.versioned_update().updated_at(stale).await?, 1);

    let document = Document::find(document.id).await?.expect("Document should exist");
    assert_eq!(document.versioned_update().original_filename("renamed.pdf").await?, 1);

    let reloaded = Document::find(document.id).await?.expect("Document should exist");

    assert!(reloaded.updated_at > stale);

    Ok(())
}

#[laravel::test]
async fn versioned_models_cannot_be_written_with_update(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let mut document = Document::factory().for_tenant(tenant.id).create().await?;

    let result = laravel::model::update!(document {
        original_filename: "renamed.pdf"
    })
    .await;

    assert!(result.is_err());

    let reloaded = Document::find(document.id).await?.expect("Document should exist");
    assert_ne!(reloaded.original_filename, "renamed.pdf");
    assert_eq!(reloaded.version, 1);

    Ok(())
}

#[laravel::test]
async fn bulk_updates_must_increment_the_version(_app: Application) -> laravel::Result<()> {
    let workflow = DocumentWorkflow::factory().create().await?;

    let unversioned = DocumentWorkflow::query()
        .filter(DocumentWorkflow::id.eq(workflow.id))
        .update()
        .name("Renamed")
        .await;

    assert!(unversioned.is_err());

    let skipped_ahead = DocumentWorkflow::query()
        .filter(DocumentWorkflow::id.eq(workflow.id))
        .update()
        .name("Renamed")
        .version(5)
        .await;

    assert!(skipped_ahead.is_err());

    let reloaded = DocumentWorkflow::find_or_fail(workflow.id).await?;
    assert_eq!(reloaded.name, workflow.name);
    assert_eq!(reloaded.version, 1);

    Ok(())
}
