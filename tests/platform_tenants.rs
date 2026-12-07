use app::models::{Document, PermissionName, Role, Tenant, TenantPermission, TenantUser, User};
use app::testing::grant;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

#[laravel::test]
async fn platform_admins_create_organizations_ready_to_use(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let post = |body: serde_json::Value| {
        app.post("/platform/tenants")
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(body)
    };

    post(json!({
        "name": "Acme",
        "slug": "Acme",
        "domain": "Acme.Example.com",
        "permissions": ["workflows.start", "users.view"],
    }))
    .await
    .assert_redirect();

    let tenant = Tenant::query()
        .filter(Tenant::slug.eq("acme"))
        .first()
        .await?
        .expect("the organization was created");
    assert_eq!(tenant.domain, "acme.example.com");
    assert_eq!(
        TenantPermission::allowed(tenant.id).await?,
        [PermissionName::StartWorkflows, PermissionName::ViewUsers]
    );
    let admin_role = Role::query()
        .filter(Role::tenant_id.eq(tenant.id) & Role::name.eq(Role::ADMIN))
        .exists()
        .await?;
    assert!(admin_role);

    // Slugs and domains are unique, and domains are bare hosts.
    post(json!({ "name": "Acme 2", "slug": "acme", "domain": "acme2.example.com" }))
        .await
        .assert_unprocessable();
    post(json!({ "name": "Acme 2", "slug": "acme-2", "domain": "acme.example.com" }))
        .await
        .assert_unprocessable();
    post(json!({ "name": "Acme 2", "slug": "acme-2", "domain": "https://acme2.example.com/" }))
        .await
        .assert_unprocessable();
    post(json!({ "name": "Acme 2", "slug": "acme 2", "domain": "acme2.example.com" }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn platform_admins_rename_and_move_organizations(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let other = Tenant::factory().create().await?;
    let patch = |body: serde_json::Value| {
        app.patch(format!("/platform/tenants/{}", tenant.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(body)
    };

    // Its own slug and domain don't count as taken.
    patch(json!({ "name": "Renamed", "slug": tenant.slug, "domain": tenant.domain }))
        .await
        .assert_redirect();
    assert_eq!(Tenant::find_or_fail(tenant.id).await?.name, "Renamed");

    patch(json!({ "name": "Renamed", "slug": tenant.slug, "domain": other.domain }))
        .await
        .assert_unprocessable();

    patch(json!({ "name": "Renamed", "slug": "moved", "domain": "moved.example.com" }))
        .await
        .assert_redirect();
    let moved = Tenant::find_or_fail(tenant.id).await?;
    assert_eq!(
        (moved.slug.as_str(), moved.domain.as_str()),
        ("moved", "moved.example.com")
    );

    Ok(())
}

#[laravel::test]
async fn only_empty_organizations_can_be_deleted(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let delete = |tenant: &Tenant| {
        app.delete(format!("/platform/tenants/{}", tenant.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
    };

    let with_member = Tenant::factory().create().await?;
    let member = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(with_member.id)
        .for_user(member.id)
        .create()
        .await?;
    delete(&with_member).await.assert_status(409);

    let with_documents = Tenant::factory().create().await?;
    Document::factory().for_tenant(with_documents.id).create().await?;
    delete(&with_documents).await.assert_status(409);

    // Roles, grants and allowances go with it.
    let empty = Tenant::factory().create().await?;
    TenantPermission::sync(empty.id, &PermissionName::ALL, None).await?;
    let role = Role::ensure_admin(empty.id).await?;
    let former_member = User::factory().create().await?;
    role.ensure_assigned(former_member.id).await?;
    grant(empty.id, &former_member, PermissionName::ViewUsers).await?;

    delete(&empty).await.assert_redirect();
    assert!(Tenant::find(empty.id).await?.is_none());
    assert!(Tenant::find(with_member.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn organizations_can_be_searched(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory()
        .state(|tenant, _| tenant.name("Acme Corp").slug("acme-corp").domain("acme.test"))
        .create()
        .await?;
    Tenant::factory()
        .state(|tenant, _| tenant.name("Globex").slug("globex").domain("globex.test"))
        .create()
        .await?;

    app.get("/platform/tenants?search=ACME")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("tenants", 1)
        .equals("tenants.0.id", acme.id.to_string())
        .has_count("tenant_options", 2);

    Ok(())
}

#[laravel::test]
async fn organization_pages_are_for_platform_admins_only(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    app.get("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&customer)
        .json(json!({ "name": "Evil", "slug": "evil", "domain": "evil.test" }))
        .await
        .assert_forbidden();
    app.delete(format!("/platform/tenants/{}", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&customer)
        .await
        .assert_forbidden();

    Ok(())
}
