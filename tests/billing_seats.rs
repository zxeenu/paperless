#![allow(clippy::disallowed_methods)]

use app::billing;
use app::features;
use app::models::{OrderStatus, PermissionName, Plan, Tenant, User};
use app::testing::{accept_last_invitation, member_of, member_with};
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn invite(app: &Application, tenant: &Tenant, admin: &User, email: &str) -> laravel::testing::TestResponse {
    app.post("/users")
        .header("Host", &tenant.domain)
        .acting_as(admin)
        .json(json!({ "email": email }))
        .await
}

#[laravel::test]
async fn invitations_stop_when_members_and_open_invitations_fill_the_seats(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(&tenant, &[PermissionName::ManageUsers]).await?;
    member_of(&tenant).await?;

    // Billing off: nothing is limited.
    invite(&app, &tenant, &admin, "one@example.test")
        .await
        .assert_redirect();
    invite(&app, &tenant, &admin, "two@example.test")
        .await
        .assert_redirect();

    // The free plan's 3 seats: two members and the first open invitation already fill them.
    laravel::feature::activate(features::billing).await?;
    invite(&app, &tenant, &admin, "three@example.test")
        .await
        .assert_invalid(&["email"]);

    let platform_admin = User::factory().admin().create().await?;
    app.post(format!("/platform/tenants/{}/invitations", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "email": "three@example.test", "as_admin": false }))
        .await
        .assert_invalid(&["email"]);

    // A bigger plan makes room at once.
    let starter = Plan::query().filter(Plan::name.eq("Starter")).first_or_fail().await?;
    billing::give_plan(
        tenant.id,
        &starter,
        billing::GivenFrom::Now,
        OrderStatus::Waived,
        &platform_admin,
        None,
        None,
    )
    .await?;
    invite(&app, &tenant, &admin, "three@example.test")
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn nobody_joins_once_members_fill_the_seats(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(&tenant, &[PermissionName::ManageUsers]).await?;
    member_of(&tenant).await?;
    let guest = User::factory().create().await?;

    // Sent with billing off, then the organization fills its free seats.
    invite(&app, &tenant, &admin, &guest.email).await.assert_redirect();
    member_of(&tenant).await?;
    laravel::feature::activate(features::billing).await?;

    accept_last_invitation(&app, &mail, &tenant.domain)
        .await
        .assert_invalid(&["invitation"]);
    assert!(!app::models::TenantUser::is_member(tenant.id, guest.id).await?);

    Ok(())
}
