use app::models::{PermissionName, Tenant, TenantUser, User};
use app::testing::grant;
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

#[laravel::test]
async fn organization_managers_set_the_timezone(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let manager = member_of(&tenant).await?;
    let member = member_of(&tenant).await?;
    grant(tenant.id, &manager, PermissionName::ManageOrganization).await?;

    let update = |user: &User, timezone: &str| {
        app.put("/organization/timezone")
            .header("Host", &tenant.domain)
            .header("Accept", "application/json")
            .acting_as(user)
            .json(json!({ "timezone": timezone }))
    };

    app.get("/organization")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("organization.timezone", "UTC")
        .satisfies("timezones", |timezones: Vec<String>| {
            timezones.contains(&"Indian/Maldives".to_string())
        });

    update(&member, "Indian/Maldives").await.assert_forbidden();
    update(&manager, "Mars/Olympus_Mons")
        .await
        .assert_status(422)
        .assert_invalid(&["timezone"]);
    update(&manager, "Indian/Maldives").await.assert_redirect();

    assert_eq!(Tenant::find_or_fail(tenant.id).await?.timezone, "Indian/Maldives");

    Ok(())
}

#[laravel::test]
async fn the_console_sets_a_new_organizations_timezone(app: Application) -> laravel::Result<()> {
    app.command("organization:create Acme --slug acme --domain acme.paperless.test --timezone Indian/Maldives")
        .await
        .assert_successful();
    app.command("organization:create Moon --slug moon --domain moon.paperless.test --timezone Moon/Tranquility")
        .await
        .assert_failed();

    let acme = Tenant::query().filter(Tenant::slug.eq("acme")).first_or_fail().await?;
    assert_eq!(acme.timezone, "Indian/Maldives");
    assert!(!Tenant::query().filter(Tenant::slug.eq("moon")).exists().await?);

    Ok(())
}
