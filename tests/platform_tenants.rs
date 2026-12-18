// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{Document, PermissionName, Role, RoleAssignment, Tenant, TenantPermission, TenantUser, User};
use app::testing::grant;
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

#[laravel::test]
async fn platform_admins_create_organizations_ready_to_use(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let post = |mut body: serde_json::Value| {
        body["admin_name"] = json!("Ada Lovelace");
        body["admin_email"] = json!("Ada@Acme.Example.com");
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
        .first()
        .await?
        .expect("the Admin role was created");
    assert!(admin_role.protected);

    // Its first admin has a new account, belongs to it, holds the Admin role, and is emailed a
    // link to choose a password on the organization's domain.
    let first_admin = User::query()
        .filter(User::email.eq("ada@acme.example.com"))
        .first()
        .await?
        .expect("the first admin's account was created");
    assert!(!first_admin.is_platform_admin());
    assert!(TenantUser::is_member(tenant.id, first_admin.id).await?);
    assert!(
        RoleAssignment::query()
            .filter(RoleAssignment::role_id.eq(admin_role.id) & RoleAssignment::user_id.eq(first_admin.id))
            .exists()
            .await?
    );
    let sent = mail.queued::<ResetPasswordEmail>();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].mailable().url.contains("acme.example.com"));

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
async fn the_first_admin_is_optional_and_may_already_have_an_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let existing = User::factory().create().await?;

    app.post("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({
            "name": "Globex",
            "slug": "globex",
            "domain": "globex.example.com",
            "admin_name": "Someone else",
            "admin_email": existing.email.to_uppercase(),
        }))
        .await
        .assert_redirect();

    let tenant = Tenant::query()
        .filter(Tenant::slug.eq("globex"))
        .first()
        .await?
        .expect("the organization was created");
    assert!(TenantUser::is_member(tenant.id, existing.id).await?);
    assert_eq!(User::find_or_fail(existing.id).await?.name, existing.name);
    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    // A new account needs a name.
    app.post("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({
            "name": "Initech",
            "slug": "initech",
            "domain": "initech.example.com",
            "admin_email": "nobody@initech.example.com",
        }))
        .await
        .assert_unprocessable();
    assert!(
        Tenant::query()
            .filter(Tenant::slug.eq("initech"))
            .first()
            .await?
            .is_none()
    );

    // The first admin is optional: without one, the organization has only its Admin role.
    app.post("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "name": "Initech", "slug": "initech", "domain": "initech.example.com" }))
        .await
        .assert_redirect();
    let initech = Tenant::query()
        .filter(Tenant::slug.eq("initech"))
        .first()
        .await?
        .expect("the organization was created");
    assert!(
        !TenantUser::query()
            .filter(TenantUser::tenant_id.eq(initech.id))
            .exists()
            .await?
    );
    assert!(
        Role::query()
            .filter(Role::tenant_id.eq(initech.id) & Role::protected.eq(true))
            .exists()
            .await?
    );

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

#[laravel::test]
async fn the_admin_role_follows_the_organizations_permissions(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    app::testing::allow(tenant.id, &PermissionName::ALL).await?;
    let admin_role = Role::ensure_admin(tenant.id).await?;
    let other_role = Role::factory().for_tenant(tenant.id).create().await?;
    other_role
        .sync_permissions(&[PermissionName::StartWorkflows, PermissionName::ViewUsers], admin.id)
        .await?;

    assert_eq!(admin_role.granted_permissions().await?, PermissionName::ALL.to_vec());

    app.patch(format!("/platform/tenants/{}/permissions", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "permissions": ["workflows.start"] }))
        .await
        .assert_redirect();

    assert_eq!(
        admin_role.granted_permissions().await?,
        vec![PermissionName::StartWorkflows]
    );
    // Other roles keep their grants for when the permissions are allowed again.
    assert_eq!(
        other_role.granted_permissions().await?,
        vec![PermissionName::StartWorkflows, PermissionName::ViewUsers]
    );

    // Allowing more grants them to the Admin role, and so does copying.
    let source = Tenant::factory().create().await?;
    app::testing::allow(source.id, &[PermissionName::StartWorkflows, PermissionName::ViewUsers]).await?;

    app.post(format!("/platform/tenants/{}/permission-copies", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "from_tenant_id": source.id }))
        .await
        .assert_redirect();

    assert_eq!(
        admin_role.granted_permissions().await?,
        vec![PermissionName::StartWorkflows, PermissionName::ViewUsers]
    );

    Ok(())
}
