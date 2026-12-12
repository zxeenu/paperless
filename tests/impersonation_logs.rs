use app::models::{ImpersonationLog, PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
use laravel::db;
use laravel::db::sqlx::types::uuid;
use laravel::model::create;
use laravel::testing::prelude::*;

const PLATFORM: &str = "platform.paperless.test";

async fn member_of(tenant: &Tenant, name: &'static str) -> laravel::Result<User> {
    let user = User::factory().state(move |user, _| user.name(name)).create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn log(
    tenant_id: Option<uuid::Uuid>,
    impersonator: &User,
    user: &User,
    path: &'static str,
) -> laravel::Result<ImpersonationLog> {
    create!(ImpersonationLog {
        tenant_id: tenant_id,
        impersonator_id: impersonator.id,
        user_id: user.id,
        impersonator_name: impersonator.name.clone(),
        impersonator_email: impersonator.email.clone(),
        user_name: user.name.clone(),
        user_email: user.email.clone(),
        method: "GET",
        path: path,
        status: 200,
        ip_address: Some("127.0.0.1"),
    })
    .await
}

#[laravel::test]
async fn viewers_see_their_organizations_impersonation_logs(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let viewer = member_of(&tenant, "Ada").await?;
    grant(tenant.id, &viewer, PermissionName::ViewImpersonationLogs).await?;
    let support = member_of(&tenant, "Grace").await?;
    let customer = member_of(&tenant, "Linus").await?;
    log(Some(tenant.id), &support, &customer, "/documents").await?;
    let latest = log(Some(tenant.id), &support, &customer, "/workflows").await?;
    log(Some(tenant.id), &viewer, &support, "/signatures").await?;

    // Neither belongs on the list.
    let elsewhere = Tenant::factory().create().await?;
    log(Some(elsewhere.id), &support, &customer, "/elsewhere").await?;
    log(None, &support, &customer, "/platform/users").await?;

    app.get("/organization/impersonation-logs")
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organization/ImpersonationLogs")
        .equals("total", 3_u64)
        .has_count("people", 3)
        .equals("people.0.name", "Ada");

    app.get(format!("/organization/impersonation-logs?person={}", customer.id))
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 2_u64);

    app.get("/organization/impersonation-logs?search=workflows")
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 1_u64)
        .equals("logs.0.id", latest.id.to_string())
        .equals("logs.0.impersonator.name", "Grace")
        .equals("logs.0.user.name", "Linus")
        .equals("logs.0.status", 200);

    // Names are shown as they were when the request was made.
    let linus = latest.user_id;
    db::query!("UPDATE users SET name = 'Linus T.' WHERE id = {linus}")
        .update()
        .await?;
    app.get("/organization/impersonation-logs?search=workflows")
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("logs.0.user.name", "Linus");

    Ok(())
}

#[laravel::test]
async fn organization_logs_need_their_permission(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant, "Ada").await?;
    // Impersonating doesn't let you see the logs.
    grant(tenant.id, &member, PermissionName::ImpersonateUsers).await?;

    app.get("/organization/impersonation-logs")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn platform_admins_see_every_impersonation_log(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    let ada = member_of(&acme, "Ada").await?;
    let grace = member_of(&globex, "Grace").await?;
    let in_acme = log(Some(acme.id), &admin, &ada, "/documents").await?;
    log(Some(globex.id), &admin, &grace, "/documents").await?;
    log(None, &admin, &grace, "/platform/users").await?;

    app.get("/platform/impersonation-logs")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/ImpersonationLogs/Index")
        .equals("total", 3_u64)
        .has_count("tenant_options", 2);

    app.get(format!("/platform/impersonation-logs?tenant_id={}", acme.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 1_u64)
        .equals("logs.0.id", in_acme.id.to_string())
        .equals("logs.0.tenant.name", acme.name.clone())
        .equals("logs.0.user.name", "Ada")
        .has_count("people", 2);

    Ok(())
}

#[laravel::test]
async fn the_platform_logs_are_for_platform_admins_only(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant, "Ada").await?;
    grant(tenant.id, &member, PermissionName::ViewImpersonationLogs).await?;

    app.get("/platform/impersonation-logs")
        .header("Host", PLATFORM)
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}
