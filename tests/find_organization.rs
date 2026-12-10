use app::http::handlers::sign_in_links::SignInPagesEmail;
use app::models::{ConfigKey, DynamicTenantConfig, Tenant, TenantUser, User};
use laravel::mail;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";
const SAME_ANSWER: &str = "If that email belongs to an account, a list of where to sign in is on its way.";

async fn member_of(tenants: &[&Tenant], user: &User) -> laravel::Result<()> {
    for tenant in tenants {
        TenantUser::factory()
            .for_tenant(tenant.id)
            .for_user(user.id)
            .create()
            .await?;
    }

    Ok(())
}

async fn ask(app: &Application, email: &str) -> TestResponse {
    app.post("/find-organization")
        .header("Host", PLATFORM)
        .json(json!({ "email": email }))
        .await
}

#[laravel::test]
async fn one_email_lists_every_organizations_sign_in_page(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    member_of(&[&acme, &globex], &user).await?;

    ask(&app, &user.email.to_uppercase())
        .await
        .assert_redirect_to("/find-organization")
        .assert_session_has("status", SAME_ANSWER);

    mail.assert_queued_times::<SignInPagesEmail>(1);
    mail.assert_queued_where::<SignInPagesEmail>(|queued| {
        let mut names: Vec<_> = [&acme, &globex].iter().map(|tenant| tenant.name.clone()).collect();
        names.sort();

        queued.has_to(&user.email)
            && queued
                .mailable()
                .pages
                .iter()
                .map(|page| page.name.clone())
                .collect::<Vec<_>>()
                == names
            && [&acme, &globex].iter().all(|tenant| {
                queued
                    .mailable()
                    .pages
                    .iter()
                    .any(|page| page.url.ends_with(&format!("{}/login", tenant.domain)))
            })
    });

    Ok(())
}

#[laravel::test]
async fn organizations_can_leave_themselves_out(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let open = Tenant::factory().create().await?;
    let hidden = Tenant::factory().create().await?;
    let only_hidden = User::factory().create().await?;
    member_of(&[&open, &hidden], &user).await?;
    member_of(&[&hidden], &only_hidden).await?;
    DynamicTenantConfig::set(hidden.id, ConfigKey::HideFromSignInEmails, json!(true), user.id).await?;

    ask(&app, &user.email).await.assert_redirect();
    mail.assert_queued_where::<SignInPagesEmail>(|queued| {
        queued.mailable().pages.len() == 1 && queued.mailable().pages[0].name == open.name
    });

    // With nothing left to list, nothing is sent, and the answer is the same.
    ask(&app, &only_hidden.email)
        .await
        .assert_session_has("status", SAME_ANSWER);
    mail.assert_queued_times::<SignInPagesEmail>(1);

    Ok(())
}

#[laravel::test]
async fn unknown_and_disabled_addresses_get_the_same_answer_and_no_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let disabled = User::factory().disabled().create().await?;
    member_of(&[&tenant], &disabled).await?;

    ask(&app, "nobody@example.com")
        .await
        .assert_redirect_to("/find-organization")
        .assert_session_has("status", SAME_ANSWER);
    ask(&app, &disabled.email)
        .await
        .assert_redirect_to("/find-organization")
        .assert_session_has("status", SAME_ANSWER);

    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_address_gets_at_most_one_email_a_minute(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;
    member_of(&[&tenant], &user).await?;

    ask(&app, &user.email).await.assert_session_has("status", SAME_ANSWER);
    ask(&app, &user.email).await.assert_session_has("status", SAME_ANSWER);
    mail.assert_queued_times::<SignInPagesEmail>(1);

    app.travel(61.seconds());
    ask(&app, &user.email).await.assert_redirect();
    mail.assert_queued_times::<SignInPagesEmail>(2);

    Ok(())
}

#[laravel::test]
async fn asking_is_rate_limited_per_ip(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();

    for number in 0..5 {
        ask(&app, &format!("someone{number}@example.com"))
            .await
            .assert_redirect();
    }
    ask(&app, "someone5@example.com").await.assert_status(429);

    Ok(())
}

#[laravel::test]
async fn an_organizations_own_domain_sends_people_to_its_sign_in_page(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let user = User::factory().create().await?;
    member_of(&[&tenant], &user).await?;

    app.get("/find-organization")
        .header("Host", &tenant.domain)
        .await
        .assert_redirect_to("/login");
    app.post("/find-organization")
        .header("Host", &tenant.domain)
        .json(json!({ "email": user.email }))
        .await
        .assert_redirect_to("/login");
    mail.assert_nothing_sent();

    app.get("/find-organization")
        .header("Host", PLATFORM)
        .await
        .assert_ok()
        .assert_inertia()
        .component("FindOrganization");

    Ok(())
}

#[laravel::test]
async fn the_platforms_sign_in_page_offers_it(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    app.get("/login")
        .header("Host", PLATFORM)
        .await
        .assert_inertia()
        .equals("find_organization", true);

    // An organization's own page is where they'd be sent anyway.
    app.get("/login")
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .equals("find_organization", false);

    Ok(())
}
