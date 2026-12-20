// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::config::{domains::Domains, rustfs::RustFs};
use app::events::logos::LogoProcessed;
use app::events::user_notified::UserNotified;
use app::models::{Document, DocumentKind, PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::db::sqlx::types::uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::{broadcast, storage};
use serde_json::{Value, json};

const PLATFORM: &str = "platform.paperless.test";

fn png_bytes() -> Vec<u8> {
    app::testing::png(2, 1)
}

fn png() -> Value {
    json!({ "content_type": "image/png", "size_bytes": 1024 })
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

async fn logo_manager(tenant: &Tenant) -> laravel::Result<User> {
    let user = member_of(tenant).await?;
    grant(tenant.id, &user, PermissionName::ManageOrganization).await?;

    Ok(user)
}

async fn start(app: &Application, tenant: &Tenant, user: &User, body: Value) -> TestResponse {
    app.post("/organization/logo")
        .header("Host", &tenant.domain)
        .header("Accept", "application/json")
        .acting_as(user)
        .json(body)
        .await
}

/// The pending logo document an upload start created.
async fn pending_logo(response: &TestResponse) -> laravel::Result<Document> {
    let key = response.json()["key"].as_str().expect("a storage key").to_string();

    Ok(Document::query()
        .filter(Document::storage_key.eq(&key))
        .first()
        .await?
        .expect("the upload should create a pending logo"))
}

/// Puts `bytes` where the logo was to be uploaded, and tells the app as storage would. Real
/// storage keeps only the size the upload was signed for, so that's made `bytes`'s size first.
async fn arrive(app: &Application, logo: &Document, bytes: impl Into<Vec<u8>>) -> laravel::Result<()> {
    let bytes = bytes.into();
    Document::find_or_fail(logo.id)
        .await?
        .versioned_update()
        .size_bytes(Some(bytes.len() as i64))
        .await?;
    storage::put(&logo.storage_key, bytes).await?;

    let config = laravel::config();
    let domains = config.section::<Domains>();
    let rustfs = config.section::<RustFs>();

    app.post("/api/webhooks/rustfs")
        .header("Host", &domains.platform)
        .header("Authorization", format!("Bearer {}", rustfs.webhook_token))
        .json(json!({
            "Records": [{
                "eventName": "s3:ObjectCreated:Put",
                "s3": {
                    "bucket": { "name": rustfs.bucket },
                    "object": { "key": urlencoding::encode(&logo.storage_key).into_owned() },
                },
            }],
        }))
        .await
        .assert_accepted();

    Ok(())
}

/// Uploads a PNG logo the whole way, as a manager would.
async fn upload_logo(app: &Application, tenant: &Tenant, manager: &User) -> laravel::Result<uuid::Uuid> {
    let response = start(app, tenant, manager, png()).await;
    response.assert_created();
    let logo = pending_logo(&response).await?;
    arrive(app, &logo, png_bytes()).await?;

    Ok(logo.id)
}

#[laravel::test]
async fn starting_an_upload_creates_a_pending_logo(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    let response = start(&app, &tenant, &manager, png()).await;
    response.assert_created();
    assert_eq!(response.json()["headers"]["content-type"], "image/png");

    let logo = pending_logo(&response).await?;
    assert_eq!(logo.kind, DocumentKind::Logo);
    assert_eq!(logo.tenant_id, tenant.id);
    assert_eq!(logo.created_by_user_id, Some(manager.id));
    assert_eq!(logo.content_type, "image/png");
    assert!(
        logo.storage_key
            .starts_with(&format!("tenants/{}/documents/logos/", tenant.id))
    );
    assert!(logo.upload_ended.is_none());

    // Not the organization's logo until the file has arrived and been checked.
    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);

    Ok(())
}

#[laravel::test]
async fn managers_upload_a_logo_that_anyone_can_load(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    let logo_id = upload_logo(&app, &tenant, &manager).await?;

    let tenant = Tenant::find_or_fail(tenant.id).await?;
    assert_eq!(tenant.logo_document_id, Some(logo_id));
    let logo = Document::find_or_fail(logo_id).await?;
    assert!(logo.upload_ended.is_some());
    assert!(logo.sha256.is_some());
    disk.assert_exists(&logo.storage_key).await;

    broadcasts
        .assert_broadcasted_where::<LogoProcessed>(|event| event.payload == json!({ "saved": true, "reason": null }));
    broadcasts.assert_broadcasted_where::<UserNotified>(|event| event.payload["type"] == "info");

    // The login page shows it before anyone signs in.
    app.get("/organization/logo")
        .header("Host", &tenant.domain)
        .await
        .assert_ok();

    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Login")
        .equals("organization_name", tenant.name.clone())
        .equals("logo_url", format!("/organization/logo?v={}", logo.id));

    Ok(())
}

#[laravel::test]
async fn a_domain_without_an_organization_has_no_logo(app: Application) -> laravel::Result<()> {
    app.get("/organization/logo")
        .header("Host", PLATFORM)
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn a_new_logo_retires_the_old_one(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    let first = upload_logo(&app, &tenant, &manager).await?;
    let second = upload_logo(&app, &tenant, &manager).await?;

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, Some(second));

    let first = Document::find_or_fail(first).await?;
    assert!(first.deleted_at.is_some());
    assert_eq!(first.deleted_by_user_id, Some(manager.id));

    Ok(())
}

#[laravel::test]
async fn removing_the_logo_retires_it(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    let logo = upload_logo(&app, &tenant, &manager).await?;

    app.delete("/organization/logo")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_redirect();

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);
    assert!(Document::find_or_fail(logo).await?.deleted_at.is_some());

    app.get("/organization/logo")
        .header("Host", &tenant.domain)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_managers_change_the_logo(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;

    start(&app, &tenant, &member, png()).await.assert_forbidden();

    app.delete("/organization/logo")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    assert!(
        Document::query()
            .filter(Document::kind.eq(DocumentKind::Logo))
            .first()
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn only_images_of_a_megabyte_or_less_are_started(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    start(
        &app,
        &tenant,
        &manager,
        json!({ "content_type": "image/svg+xml", "size_bytes": 1024 }),
    )
    .await
    .assert_status(422)
    .assert_invalid(&["content_type"]);
    start(
        &app,
        &tenant,
        &manager,
        json!({ "content_type": "image/png", "size_bytes": 0 }),
    )
    .await
    .assert_status(422)
    .assert_invalid(&["size_bytes"]);
    start(
        &app,
        &tenant,
        &manager,
        json!({ "content_type": "image/png", "size_bytes": 1024 * 1024 + 1 }),
    )
    .await
    .assert_status(422)
    .assert_invalid(&["size_bytes"]);

    assert!(
        Document::query()
            .filter(Document::kind.eq(DocumentKind::Logo))
            .first()
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn an_uploaded_file_that_isnt_the_declared_image_is_thrown_away(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    // Declared a PNG, but an SVG arrives.
    let response = start(&app, &tenant, &manager, png()).await;
    let logo = pending_logo(&response).await?;
    arrive(&app, &logo, r#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#).await?;

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);
    assert!(Document::find_or_fail(logo.id).await?.deleted_at.is_some());
    disk.assert_missing(&logo.storage_key).await;

    broadcasts.assert_broadcasted_where::<LogoProcessed>(|event| {
        event.payload["saved"] == false
            && event.payload["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("1 MB"))
    });
    broadcasts.assert_broadcasted_where::<UserNotified>(|event| event.payload["type"] == "error");

    Ok(())
}

#[laravel::test]
async fn starting_logo_uploads_is_throttled(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    for _ in 0..5 {
        start(&app, &tenant, &manager, png()).await.assert_created();
    }
    start(&app, &tenant, &manager, png()).await.assert_status(429);

    Ok(())
}

#[laravel::test]
async fn the_login_page_names_the_organization_without_a_logo(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Login")
        .equals("organization_name", tenant.name.clone())
        .equals("logo_url", Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_organization_page_is_for_managers(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;
    let member = member_of(&tenant).await?;
    Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(member.id)
        .create()
        .await?;

    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organization/Show")
        .equals("organization.name", tenant.name.clone())
        .equals("organization.domain", tenant.domain.clone())
        .equals("stats.members", 2_u64)
        .equals("stats.documents", 1_u64);

    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn platform_admins_change_any_organizations_logo(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let path = format!("/platform/tenants/{}/logo", tenant.id);

    let response = app
        .post(&path)
        .header("Host", PLATFORM)
        .header("Accept", "application/json")
        .acting_as(&admin)
        .json(png())
        .await;
    response.assert_created();

    let pending = pending_logo(&response).await?;
    assert_eq!(pending.tenant_id, tenant.id);
    assert_eq!(pending.created_by_user_id, Some(admin.id));
    arrive(&app, &pending, png_bytes()).await?;

    let logo = Tenant::find_or_fail(tenant.id).await?.logo_document_id.expect("a logo");
    assert_eq!(logo, pending.id);
    // The admin hears back, though they aren't in the organization.
    broadcasts
        .assert_broadcasted_where::<LogoProcessed>(|event| event.payload == json!({ "saved": true, "reason": null }));

    app.get(&path)
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok();

    app.get("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("tenants.0.logo_url", format!("{path}?v={logo}"));

    app.delete(&path)
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);
    assert!(Document::find_or_fail(logo).await?.deleted_at.is_some());

    Ok(())
}

#[laravel::test]
async fn only_platform_admins_use_the_platform_logo_routes(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    // Even holding the permission in the organization doesn't open the platform's routes.
    let manager = logo_manager(&tenant).await?;
    let path = format!("/platform/tenants/{}/logo", tenant.id);

    app.post(&path)
        .header("Host", PLATFORM)
        .header("Accept", "application/json")
        .acting_as(&manager)
        .json(png())
        .await
        .assert_forbidden();

    app.delete(&path)
        .header("Host", PLATFORM)
        .acting_as(&manager)
        .await
        .assert_forbidden();

    app.get(&path)
        .header("Host", PLATFORM)
        .acting_as(&manager)
        .await
        .assert_forbidden();

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);

    Ok(())
}

#[laravel::test]
async fn a_logo_larger_than_the_resolution_limit_is_thrown_away(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = logo_manager(&tenant).await?;

    // Within 4000 on each side, but 9 megapixels.
    let response = start(&app, &tenant, &manager, png()).await;
    let logo = pending_logo(&response).await?;
    arrive(&app, &logo, app::testing::png(3000, 3000)).await?;

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.logo_document_id, None);
    disk.assert_missing(&logo.storage_key).await;
    broadcasts.assert_broadcasted_where::<LogoProcessed>(|event| {
        event.payload["saved"] == false
            && event.payload["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("3000 × 3000 pixels") && reason.contains("4 megapixels"))
    });

    Ok(())
}
