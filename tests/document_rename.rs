// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use std::time::Duration;

use app::models::{Document, Lockable, Tenant, TenantUser, User};
use laravel::testing::prelude::*;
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

async fn reload(document: &Document) -> laravel::Result<Document> {
    Ok(Document::find(document.id).await?.expect("document should exist"))
}

#[laravel::test]
async fn documents_can_be_renamed_at_their_current_version(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    app.patch(format!("/documents/{}", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "original_filename": "contract.pdf", "version": 1 }))
        .await
        .assert_ok()
        .assert_json(json!({ "original_filename": "contract.pdf", "version": 2 }));

    let document = reload(&document).await?;

    assert_eq!(document.original_filename, "contract.pdf");
    assert_eq!(document.version, 2);

    Ok(())
}

#[laravel::test]
async fn stale_versions_are_rejected(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    document.rename("someone-else.pdf".to_string()).await?;

    app.patch(format!("/documents/{}", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "original_filename": "contract.pdf", "version": 1 }))
        .await
        .assert_status(409);

    assert_eq!(reload(&document).await?.original_filename, "someone-else.pdf");

    // The lock middleware runs first, so it must still release after the version check rejects.
    let lock = document.lock(Duration::from_secs(60))?;
    assert!(lock.acquire().await?);
    lock.release().await?;

    Ok(())
}

#[laravel::test]
async fn a_version_is_required(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    app.patch(format!("/documents/{}", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "original_filename": "contract.pdf" }))
        .await
        .assert_status(422)
        .assert_json_path_where("errors.version", |errors: Vec<String>| !errors.is_empty());

    app.patch(format!("/documents/{}", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "original_filename": "contract.pdf", "version": "latest" }))
        .await
        .assert_status(422);

    assert_eq!(reload(&document).await?.version, 1);

    Ok(())
}

#[laravel::test]
async fn documents_of_another_tenant_cannot_be_renamed(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let other_tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory().for_tenant(other_tenant.id).create().await?;

    app.patch(format!("/documents/{}", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "original_filename": "contract.pdf", "version": 1 }))
        .await
        .assert_not_found();

    assert_eq!(reload(&document).await?.version, 1);

    Ok(())
}

#[laravel::test]
async fn locked_documents_cannot_be_renamed(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    let lock = document.lock(Duration::from_secs(60))?;
    assert!(lock.acquire().await?);

    app.patch(format!("/documents/{}", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "original_filename": "contract.pdf", "version": 1 }))
        .await
        .assert_status(409);

    lock.release().await?;

    assert_eq!(reload(&document).await?.version, 1);

    Ok(())
}

#[laravel::test]
async fn names_are_cleaned_when_renamed(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    // A right-to-left override, a path, extra spaces and no extension.
    app.patch(format!("/documents/{}", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "original_filename": "  reports/Q3\u{202E}  final ", "version": 1 }))
        .await
        .assert_ok()
        .assert_json(json!({ "original_filename": "reports-Q3 final.pdf", "version": 2 }));

    assert_eq!(reload(&document).await?.original_filename, "reports-Q3 final.pdf");

    Ok(())
}
