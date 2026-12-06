use app::models::{Document, Tenant};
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

    let updated = Document::rename(document.id, document.version, "renamed.pdf".to_string()).await?;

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
    assert!(Document::rename(document.id, document.version, "first-update.pdf".to_string()).await?);

    // Second update uses the now-stale version.
    assert!(!Document::rename(document.id, document.version, "stale-update.pdf".to_string()).await?);

    let reloaded = Document::query()
        .filter(Document::id.eq(document.id))
        .first()
        .await?
        .expect("Document should exist");

    assert_eq!(reloaded.original_filename, "first-update.pdf");
    assert_eq!(reloaded.version, 2);

    Ok(())
}
