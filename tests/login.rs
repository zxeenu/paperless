use app::models::{Tenant, TenantUser, User};
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().without_two_factor().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

fn credentials(user: &User) -> serde_json::Value {
    json!({ "email": user.email, "password": "password" })
}

#[laravel::test]
async fn members_sign_in_only_at_their_own_organizations_domain(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    let user = member_of(&acme).await?;

    app.post("/login")
        .header("Host", &acme.domain)
        .json(credentials(&user))
        .await
        .assert_redirect()
        .assert_authenticated_as(&user);

    // Elsewhere the right password gets the same answer as a wrong one.
    for host in [globex.domain.as_str(), PLATFORM, "unknown.paperless.test"] {
        app.post("/login")
            .header("Host", host)
            .json(credentials(&user))
            .await
            .assert_invalid_messages(&[("email", "These credentials do not match our records.")])
            .assert_guest();
    }

    Ok(())
}

#[laravel::test]
async fn platform_admins_sign_in_at_the_platform_domain_and_where_they_are_members(
    app: Application,
) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    let admin = User::factory().admin().without_two_factor().create().await?;
    TenantUser::factory()
        .for_tenant(acme.id)
        .for_user(admin.id)
        .create()
        .await?;

    for host in [PLATFORM, acme.domain.as_str()] {
        app.post("/login")
            .header("Host", host)
            .json(credentials(&admin))
            .await
            .assert_redirect()
            .assert_authenticated_as(&admin);
    }

    // Other organizations are reached by impersonating from the platform instead.
    app.post("/login")
        .header("Host", &globex.domain)
        .json(credentials(&admin))
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

fn guess(app: &Application, tenant: &Tenant, email: &str, ip: [u8; 4]) -> laravel::testing::TestRequest {
    app.post("/login")
        .header("Host", &tenant.domain)
        .with_ip(ip)
        .json(json!({ "email": email, "password": "wrong" }))
}

#[laravel::test]
async fn guessing_one_accounts_password_from_many_addresses_is_throttled(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let user = member_of(&acme).await?;

    for i in 0..20 {
        guess(&app, &acme, &user.email, [203, 0, 113, i])
            .await
            .assert_invalid(&["email"]);
    }
    guess(&app, &acme, &user.email, [203, 0, 113, 200])
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS);

    // Someone else is unaffected.
    guess(&app, &acme, "someone@example.com", [203, 0, 113, 200])
        .await
        .assert_invalid(&["email"]);

    Ok(())
}

#[laravel::test]
async fn trying_many_accounts_from_one_address_is_throttled(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;
    let user = member_of(&acme).await?;

    for i in 0..30 {
        guess(&app, &acme, &format!("person{i}@example.com"), [203, 0, 113, 1])
            .await
            .assert_invalid(&["email"]);
    }
    guess(&app, &acme, &user.email, [203, 0, 113, 1])
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS);
    guess(&app, &acme, &user.email, [203, 0, 113, 2])
        .await
        .assert_invalid(&["email"]);

    Ok(())
}
