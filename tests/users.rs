use app::models::{ImpersonationLog, PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::testing::prelude::*;
use serde_json::json;

async fn member_of(tenant: &Tenant, name: &str) -> laravel::Result<User> {
    let name = name.to_string();
    let user = User::factory()
        .state(move |user, _| user.name(name.clone()))
        .create()
        .await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

#[laravel::test]
async fn the_organizations_members_are_listed(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let viewer = member_of(&tenant, "Ada").await?;
    grant(tenant.id, &viewer, PermissionName::ViewUsers).await?;
    member_of(&tenant, "Grace").await?;
    let elsewhere = Tenant::factory().create().await?;
    member_of(&elsewhere, "Linus").await?;

    app.get("/users")
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Users/Index")
        .equals("can_impersonate", false)
        .equals("total", 2)
        .equals("users.0.name", "Ada")
        .equals("users.0.is_you", true)
        .equals("users.1.name", "Grace")
        .equals("users.1.is_you", false);

    app.get("/users?search=gra")
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("total", 1)
        .equals("users.0.name", "Grace");

    Ok(())
}

#[laravel::test]
async fn users_and_impersonation_need_their_permissions(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant, "Ada").await?;
    let colleague = member_of(&tenant, "Grace").await?;

    app.get("/users")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post(format!("/users/{}/impersonation", colleague.id))
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("can_view_users", false);

    grant(tenant.id, &member, PermissionName::ViewUsers).await?;
    grant(tenant.id, &member, PermissionName::ImpersonateUsers).await?;

    app.get("/users")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("can_view_users", true)
        .equals("can_impersonate", true);

    // Permissions belong to one organization.
    let elsewhere = Tenant::factory().create().await?;
    TenantUser::factory()
        .for_tenant(elsewhere.id)
        .for_user(member.id)
        .create()
        .await?;
    app.get("/users")
        .header("Host", &elsewhere.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_member_can_impersonate_and_switch_back(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let actor = member_of(&tenant, "Ada").await?;
    grant(tenant.id, &actor, PermissionName::ImpersonateUsers).await?;
    let target = member_of(&tenant, "Grace").await?;

    let started = app
        .post(format!("/users/{}/impersonation", target.id))
        .header("Host", &tenant.domain)
        .acting_as(&actor)
        .await;

    started
        .assert_redirect_to("/")
        .assert_authenticated_as(&target)
        .assert_session_has("impersonator_id", actor.id.to_string());

    // Later pages are the impersonated user's, and say who is really behind them.
    let page = app
        .get("/documents")
        .header("Host", &tenant.domain)
        .with_cookies_from(&started)
        .await;

    page.assert_ok()
        .assert_inertia()
        .equals("user_id", target.id.to_string())
        .equals("user_name", "Grace")
        .equals("impersonator_name", "Ada");

    app.delete("/impersonation")
        .header("Host", &tenant.domain)
        .with_cookies_from(&page)
        .await
        .assert_redirect_to("/users")
        .assert_authenticated_as(&actor)
        .assert_session_missing("impersonator_id");

    Ok(())
}

#[laravel::test]
async fn impersonating_never_gains_permissions(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let actor = member_of(&tenant, "Ada").await?;
    grant(tenant.id, &actor, PermissionName::ImpersonateUsers).await?;
    grant(tenant.id, &actor, PermissionName::ViewUsers).await?;
    // Holds nothing Ada doesn't.
    let peer = member_of(&tenant, "Grace").await?;
    grant(tenant.id, &peer, PermissionName::ViewUsers).await?;
    // Holds a permission Ada lacks.
    let manager = member_of(&tenant, "Linus").await?;
    grant(tenant.id, &manager, PermissionName::ManageRoles).await?;
    let platform_admin = User::factory()
        .admin()
        .state(|user, _| user.name("Margaret"))
        .create()
        .await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(platform_admin.id)
        .create()
        .await?;
    let impersonate = |target: &User| {
        app.post(format!("/users/{}/impersonation", target.id))
            .header("Host", &tenant.domain)
            .acting_as(&actor)
    };

    impersonate(&manager).await.assert_forbidden();
    impersonate(&platform_admin).await.assert_forbidden();

    // The Users page says why, row by row: Ada, Grace, Linus, Margaret.
    app.get("/users")
        .header("Host", &tenant.domain)
        .acting_as(&actor)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("users.0.impersonation_refusal", "This is you")
        .equals("users.1.impersonation_refusal", serde_json::Value::Null)
        .equals(
            "users.2.impersonation_refusal",
            "They hold permissions you don't, so you can't impersonate them.",
        )
        .equals(
            "users.3.impersonation_refusal",
            "Platform admins can't be impersonated.",
        );

    impersonate(&peer)
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&peer);

    Ok(())
}

#[laravel::test]
async fn platform_admins_impersonate_anyone_in_the_organization(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let platform_admin = User::factory().admin().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(platform_admin.id)
        .create()
        .await?;
    let manager = member_of(&tenant, "Linus").await?;
    grant(tenant.id, &manager, PermissionName::ManageRoles).await?;

    app.post(format!("/users/{}/impersonation", manager.id))
        .header("Host", &tenant.domain)
        .acting_as(&platform_admin)
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&manager);

    Ok(())
}

#[laravel::test]
async fn only_other_members_of_the_organization_can_be_impersonated(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let actor = member_of(&tenant, "Ada").await?;
    grant(tenant.id, &actor, PermissionName::ImpersonateUsers).await?;
    let elsewhere = Tenant::factory().create().await?;
    let outsider = member_of(&elsewhere, "Linus").await?;

    app.post(format!("/users/{}/impersonation", outsider.id))
        .header("Host", &tenant.domain)
        .acting_as(&actor)
        .await
        .assert_not_found();

    app.post(format!("/users/{}/impersonation", actor.id))
        .header("Host", &tenant.domain)
        .acting_as(&actor)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn impersonation_does_not_nest(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let actor = member_of(&tenant, "Ada").await?;
    let target = member_of(&tenant, "Grace").await?;
    let third = member_of(&tenant, "Linus").await?;

    app.post(format!("/users/{}/impersonation", third.id))
        .header("Host", &tenant.domain)
        .acting_as(&target)
        .with_session(json!({ "impersonator_id": actor.id, "impersonated_tenant_id": tenant.id }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn stopping_without_impersonating_is_refused(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant, "Ada").await?;

    app.delete("/impersonation")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_status(409);

    Ok(())
}

async fn impersonation_logs() -> laravel::Result<Vec<ImpersonationLog>> {
    ImpersonationLog::query()
        .order_by(ImpersonationLog::created_at.asc())
        .order_by(ImpersonationLog::id.asc())
        .get()
        .await
}

#[laravel::test]
async fn every_request_made_while_impersonating_is_recorded(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let actor = member_of(&tenant, "Ada").await?;
    grant(tenant.id, &actor, PermissionName::ImpersonateUsers).await?;
    let target = member_of(&tenant, "Grace").await?;

    // Ordinary requests, and starting to impersonate, are the real user acting as themselves.
    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&actor)
        .await
        .assert_ok();
    let started = app
        .post(format!("/users/{}/impersonation", target.id))
        .header("Host", &tenant.domain)
        .acting_as(&actor)
        .await;
    assert!(impersonation_logs().await?.is_empty());

    let browsed = app
        .get("/documents?search=gra")
        .header("Host", &tenant.domain)
        .with_cookies_from(&started)
        .await;
    browsed.assert_ok();

    // Refused requests are recorded too.
    let refused = app
        .post(format!("/users/{}/impersonation", actor.id))
        .header("Host", &tenant.domain)
        .with_cookies_from(&browsed)
        .await;
    refused.assert_forbidden();

    app.delete("/impersonation")
        .header("Host", &tenant.domain)
        .with_cookies_from(&refused)
        .await
        .assert_redirect_to("/users");

    let logs = impersonation_logs().await?;
    let requests: Vec<(&str, &str, i32)> = logs
        .iter()
        .map(|log| (log.method.as_str(), log.path.as_str(), log.status))
        .collect();

    assert_eq!(
        requests,
        [
            ("GET", "/documents", 200),
            ("POST", format!("/users/{}/impersonation", actor.id).as_str(), 403),
            ("DELETE", "/impersonation", 302),
        ]
    );

    for log in &logs {
        assert_eq!(log.impersonator_id, actor.id);
        assert_eq!(log.user_id, target.id);
        assert_eq!(log.tenant_id, Some(tenant.id));
        assert_eq!(
            (log.impersonator_name.as_str(), log.user_name.as_str()),
            ("Ada", "Grace")
        );
        assert_eq!(log.user_email, target.email);
    }
    assert_eq!(logs[0].query_string.as_deref(), Some("search=gra"));
    assert_eq!(logs[1].route.as_deref(), Some("/users/{user}/impersonation"));

    // Back as themselves, nothing more is recorded.
    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&actor)
        .await
        .assert_ok();
    assert_eq!(impersonation_logs().await?.len(), 3);

    Ok(())
}

#[laravel::test]
async fn an_impersonated_session_works_only_in_the_organization_it_started_in(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let actor = member_of(&tenant, "Ada").await?;
    grant(tenant.id, &actor, PermissionName::ImpersonateUsers).await?;
    let target = member_of(&tenant, "Grace").await?;
    let elsewhere = Tenant::factory().create().await?;
    TenantUser::factory()
        .for_tenant(elsewhere.id)
        .for_user(target.id)
        .create()
        .await?;

    // The cookie copied to another organization they belong to, or to the platform.
    for host in [elsewhere.domain.as_str(), "platform.paperless.test"] {
        let started = app
            .post(format!("/users/{}/impersonation", target.id))
            .header("Host", &tenant.domain)
            .acting_as(&actor)
            .await;
        app.get("/documents")
            .header("Host", host)
            .with_cookies_from(&started)
            .await
            .assert_forbidden()
            .assert_guest()
            .assert_session_missing("impersonator_id");
    }

    Ok(())
}
