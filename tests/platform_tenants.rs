// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::http::invitations::InvitationEmail;
use app::models::{
    Document, PermissionName, Role, RoleAssignment, Tenant, TenantPermission, TenantUser, User, UserCreationRequest,
};
use app::testing::accept_last_invitation;
use app::testing::grant;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

/// Who holds the organization's Admin role.
async fn admins(tenant: &Tenant) -> laravel::Result<Vec<laravel::db::sqlx::types::uuid::Uuid>> {
    let role = Role::admin(tenant.id).await?.expect("its Admin role");
    RoleAssignment::query()
        .filter(RoleAssignment::role_id.eq(role.id) & RoleAssignment::deactivated_at.is_null())
        .pluck(RoleAssignment::user_id)
        .await
}

#[laravel::test]
async fn platform_admins_create_organizations_ready_to_use(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let post = |mut body: serde_json::Value| {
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

    // Its first admin is invited, and has an account, membership and the Admin role only once they
    // accept.
    let sent = mail.queued::<InvitationEmail>();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].has_to("ada@acme.example.com"));
    let url = &sent[0].mailable().url;
    assert!(url.contains("acme.example.com"));
    assert_eq!(User::query().count().await?, 1, "only the platform admin");

    app.post(format!("/invitations/{}", url.rsplit('/').next().unwrap()))
        .header("Host", &tenant.domain)
        .json(json!({
            "name": "Ada Lovelace",
            "password": "a-new-password",
            "password_confirmation": "a-new-password",
        }))
        .await
        .assert_redirect_to("/login");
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
            "admin_email": existing.email.to_uppercase(),
        }))
        .await
        .assert_redirect();

    let tenant = Tenant::query()
        .filter(Tenant::slug.eq("globex"))
        .first()
        .await?
        .expect("the organization was created");
    assert!(!TenantUser::is_member(tenant.id, existing.id).await?);
    accept_last_invitation(&app, &mail, &tenant.domain)
        .await
        .assert_redirect_to("/login");
    assert!(TenantUser::is_member(tenant.id, existing.id).await?);
    assert_eq!(admins(&tenant).await?, [existing.id]);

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

#[laravel::test]
async fn platform_admins_resend_and_revoke_any_organizations_invitations(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let invite = |email: &str| {
        app.post(format!("/platform/tenants/{}/invitations", tenant.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({ "email": email, "as_admin": true }))
    };
    invite("wrong@example.com").await.assert_redirect();
    let invitation = UserCreationRequest::open_in(tenant.id).await?.remove(0);

    app.get("/platform/tenants")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("tenants.0.invitations.0.email", "wrong@example.com")
        .equals("tenants.0.invitations.0.access", "admin");

    app.post(format!("/platform/invitations/{}/email", invitation.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(mail.queued::<InvitationEmail>().len(), 2);

    for status in [302, 409] {
        app.delete(format!("/platform/invitations/{}", invitation.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .await
            .assert_status(status);
    }
    assert!(UserCreationRequest::open_in(tenant.id).await?.is_empty());

    // A former admin invited as one gets the role back, though it was switched off.
    let former = User::factory().create().await?;
    let role = Role::ensure_admin(tenant.id).await?;
    role.ensure_assigned(former.id).await?;
    RoleAssignment::query()
        .filter(RoleAssignment::user_id.eq(former.id))
        .update()
        .deactivated_at(Some(laravel::now().timestamp()))
        .await?;
    invite(&former.email).await.assert_redirect();
    accept_last_invitation(&app, &mail, &tenant.domain)
        .await
        .assert_redirect_to("/login");
    assert_eq!(admins(&tenant).await?, [former.id]);

    Ok(())
}
