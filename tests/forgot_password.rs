use app::models::{Tenant, TenantUser, User, UserCreationRequest};
use laravel::auth::ResetPasswordEmail;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

async fn member_of(tenant: &Tenant, user: User) -> laravel::Result<User> {
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

fn new_password(token: &str, email: &str) -> serde_json::Value {
    json!({
        "token": token,
        "email": email,
        "password": "a-new-password",
        "password_confirmation": "a-new-password",
    })
}

#[laravel::test]
async fn members_get_a_reset_link_to_their_own_organizations_domain(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let acme = Tenant::factory().create().await?;
    let member = member_of(&acme, User::factory().create().await?).await?;

    app.get("/forgot-password")
        .header("Host", &acme.domain)
        .await
        .assert_inertia()
        .component("ForgotPassword")
        .equals("organization_name", acme.name.as_str());

    app.post("/forgot-password")
        .header("Host", &acme.domain)
        .json(json!({ "email": member.email.to_uppercase() }))
        .await
        .assert_redirect_to("/forgot-password");

    let sent = mail.queued::<ResetPasswordEmail>();
    assert_eq!(sent.len(), 1);
    let email = sent[0].mailable();
    assert!(
        email
            .url
            .starts_with(&format!("http://{}/reset-password/", acme.domain)),
        "a link on the organization's domain: {}",
        email.url
    );

    app.post("/reset-password")
        .header("Host", &acme.domain)
        .json(new_password(&email.token, &member.email))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn nobody_gets_a_link_for_a_domain_they_dont_sign_in_at(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    let outsider = member_of(&globex, User::factory().create().await?).await?;
    let disabled = member_of(&acme, User::factory().disabled().create().await?).await?;

    for email in [outsider.email.as_str(), disabled.email.as_str(), "nobody@example.com"] {
        app.post("/forgot-password")
            .header("Host", &acme.domain)
            .json(json!({ "email": email }))
            .await
            .assert_redirect_to("/forgot-password");
    }

    // Only platform admins reset at the platform domain.
    app.post("/forgot-password")
        .header("Host", PLATFORM)
        .json(json!({ "email": outsider.email }))
        .await
        .assert_redirect_to("/forgot-password");

    assert!(mail.queued::<ResetPasswordEmail>().is_empty());

    Ok(())
}

#[laravel::test]
async fn platform_admins_reset_at_the_platform_domain(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = User::factory().admin().create().await?;

    app.post("/forgot-password")
        .header("Host", PLATFORM)
        .json(json!({ "email": admin.email }))
        .await
        .assert_redirect_to("/forgot-password");

    let sent = mail.queued::<ResetPasswordEmail>();
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0]
            .mailable()
            .url
            .starts_with(&format!("http://{PLATFORM}/reset-password/"))
    );

    Ok(())
}

#[laravel::test]
async fn reset_links_work_only_where_their_account_signs_in(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let acme = Tenant::factory().create().await?;
    let globex = Tenant::factory().create().await?;
    let member = member_of(&acme, User::factory().create().await?).await?;

    app.post("/forgot-password")
        .header("Host", &acme.domain)
        .json(json!({ "email": member.email }))
        .await
        .assert_redirect();
    let token = mail.queued::<ResetPasswordEmail>()[0].mailable().token.clone();

    app.post("/reset-password")
        .header("Host", &globex.domain)
        .json(new_password(&token, &member.email))
        .await
        .assert_invalid(&["email"]);

    // Turned away elsewhere, the link still works where it was sent.
    app.post("/reset-password")
        .header("Host", &acme.domain)
        .json(new_password(&token, &member.email))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn asking_for_links_is_rate_limited(app: Application) -> laravel::Result<()> {
    let acme = Tenant::factory().create().await?;

    for _ in 0..5 {
        app.post("/forgot-password")
            .header("Host", &acme.domain)
            .json(json!({ "email": "nobody@example.com" }))
            .await
            .assert_redirect();
    }

    app.post("/forgot-password")
        .header("Host", &acme.domain)
        .json(json!({ "email": "nobody@example.com" }))
        .await
        .assert_status(429);

    Ok(())
}

#[laravel::test]
async fn someone_invited_resets_their_password_where_theyre_invited(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let acme = Tenant::factory().create().await?;
    let invited = User::factory().create().await?;
    UserCreationRequest::factory()
        .for_tenant(acme.id)
        .state({
            let email = invited.email.clone();
            move |invitation, _| invitation.email(email.clone())
        })
        .create()
        .await?;

    // Accepting needs their password, and they may belong nowhere else.
    app.post("/forgot-password")
        .header("Host", &acme.domain)
        .json(json!({ "email": invited.email }))
        .await
        .assert_redirect_to("/forgot-password");
    let sent = mail.queued::<ResetPasswordEmail>();
    assert_eq!(sent.len(), 1);
    app.post("/reset-password")
        .header("Host", &acme.domain)
        .json(new_password(&sent[0].mailable().token, &invited.email))
        .await
        .assert_redirect_to("/login");
    assert!(!TenantUser::is_member(acme.id, invited.id).await?);

    Ok(())
}
