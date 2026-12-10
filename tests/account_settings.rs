use app::models::{Tenant, TenantUser, User};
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
