use app::models::{Tenant, TenantUser, User};
use laravel::http::{Method, StatusCode};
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
async fn people_change_their_name_but_not_their_email(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let ada = member_of(&tenant).await?;

    app.get("/settings")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .await
        .assert_inertia()
        .equals("profile.name", ada.name.as_str())
        .equals("profile.email", ada.email.as_str());

    app.patch("/settings/profile")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .json(json!({ "name": "  Ada Lovelace ", "email": "someone-else@example.com" }))
        .await
        .assert_redirect();

    let saved = User::find_or_fail(ada.id).await?;
    assert_eq!(saved.name, "Ada Lovelace");
    assert_eq!(saved.email, ada.email);

    app.patch("/settings/profile")
        .header("Host", &tenant.domain)
        .acting_as(&ada)
        .json(json!({ "name": "" }))
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn people_change_their_password_with_their_current_one(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let mut ada = member_of(&tenant).await?;
    // Signing in below is about the password alone.
    app::two_factor::turn_off(&mut ada).await?;
    let change = |body: serde_json::Value| {
        app.put("/settings/password")
            .header("Host", &tenant.domain)
            .acting_as(&ada)
            .json(body)
    };

    change(json!({
        "current_password": "not-it",
        "password": "a-much-better-passphrase",
        "password_confirmation": "a-much-better-passphrase",
    }))
    .await
    .assert_invalid(&["current_password"]);
    change(json!({
        "current_password": "password",
        "password": "a-much-better-passphrase",
        "password_confirmation": "something else",
    }))
    .await
    .assert_invalid(&["password"]);

    change(json!({
        "current_password": "password",
        "password": "a-much-better-passphrase",
        "password_confirmation": "a-much-better-passphrase",
    }))
    .await
    .assert_redirect();

    let sign_in = |password: &str| {
        app.post("/login")
            .header("Host", &tenant.domain)
            .json(json!({ "email": ada.email, "password": password, "remember": false }))
    };
    sign_in("password").await.assert_invalid(&["email"]);
    sign_in("a-much-better-passphrase")
        .await
        .assert_redirect()
        .assert_authenticated_as(&ada);

    Ok(())
}

#[laravel::test]
async fn guessing_the_current_password_is_limited_everywhere_at_once(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let ada = member_of(&tenant).await?;
    let pages = [
        (Method::PUT, "/settings/password"),
        (Method::POST, "/settings/two-factor"),
        (Method::DELETE, "/settings/two-factor"),
        (Method::POST, "/settings/two-factor/recovery-codes"),
    ];
    let attempt = |(method, path): (Method, &str), password: &str| {
        app.request(method, path)
            .header("Host", &tenant.domain)
            .header("Accept", "application/json")
            .acting_as(&ada)
            .json(json!({
                "current_password": password,
                "password": "a-much-better-passphrase",
                "password_confirmation": "a-much-better-passphrase",
            }))
    };

    for number in 0..20 {
        attempt(pages[number % pages.len()].clone(), "guess")
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    }
    for page in pages {
        attempt(page, "password")
            .await
            .assert_status(StatusCode::TOO_MANY_REQUESTS);
    }

    Ok(())
}

#[laravel::test]
async fn people_read_times_in_their_own_timezone_or_their_organizations(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let mut organization = tenant.clone();
    organization.update().timezone("Indian/Maldives").await?;
    let ada = member_of(&tenant).await?;
    // Signed in as they're saved now, as a real session would load them.
    let settings = |user: &User| app.get("/settings").header("Host", &tenant.domain).acting_as(user);
    let save = |timezone: serde_json::Value| {
        app.patch("/settings/profile")
            .header("Host", &tenant.domain)
            .acting_as(&ada)
            .json(json!({ "name": "Ada", "timezone": timezone }))
    };

    // Unset: the organization's.
    settings(&User::find_or_fail(ada.id).await?)
        .await
        .assert_inertia()
        .equals("timezone", "Indian/Maldives")
        .equals("organization_timezone", "Indian/Maldives")
        .equals("profile.organization_timezone", "Indian/Maldives");

    save(json!("Mars/Olympus_Mons")).await.assert_invalid(&["timezone"]);
    save(json!("Europe/London")).await.assert_redirect();
    assert_eq!(
        User::find_or_fail(ada.id).await?.timezone.as_deref(),
        Some("Europe/London")
    );
    settings(&User::find_or_fail(ada.id).await?)
        .await
        .assert_inertia()
        .equals("timezone", "Europe/London")
        .equals("profile.timezone", "Europe/London");

    // Back to following the organization.
    save(json!(null)).await.assert_redirect();
    assert_eq!(User::find_or_fail(ada.id).await?.timezone, None);
    settings(&User::find_or_fail(ada.id).await?)
        .await
        .assert_inertia()
        .equals("timezone", "Indian/Maldives");

    Ok(())
}
