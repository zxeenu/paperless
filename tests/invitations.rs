// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::http::invitations::InvitationEmail;
use app::models::{ConfigKey, DynamicTenantConfig, UserAlias};
use app::models::{CreationRequestStatus, PermissionName, Tenant, TenantUser, User, UserCreationRequest, UserLog};
use app::testing::grant;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

async fn member_of(tenant: &Tenant, user: User) -> laravel::Result<User> {
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn user_manager(tenant: &Tenant) -> laravel::Result<User> {
    let user = member_of(tenant, User::factory().create().await?).await?;
    grant(tenant.id, &user, PermissionName::ViewUsers).await?;
    grant(tenant.id, &user, PermissionName::ManageUsers).await?;

    Ok(user)
}

fn new_account(name: &str) -> serde_json::Value {
    json!({
        "name": name,
        "password": "a-new-password",
        "password_confirmation": "a-new-password",
    })
}

async fn invitation_for(tenant: &Tenant, email: &str, token: &str) -> laravel::Result<UserCreationRequest> {
    UserCreationRequest::factory()
        .for_tenant(tenant.id)
        .with_token(token)
        .state({
            let email = email.to_string();
            move |invitation, _| invitation.email(email.clone())
        })
        .create()
        .await
}

#[laravel::test]
async fn inviting_a_new_email_makes_no_account_until_it_is_accepted(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;

    let invited = app
        .post("/users")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .json(json!({ "email": "Ada@Example.com" }))
        .await;
    invited.assert_redirect();

    assert!(
        User::query()
            .filter(User::email.eq("ada@example.com"))
            .first()
            .await?
            .is_none()
    );
    let users_here = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant.id))
        .count()
        .await?;
    assert_eq!(users_here, 1, "only the manager belongs");

    let sent = mail.queued::<InvitationEmail>();
    assert_eq!(sent.len(), 1);
    let url = sent[0].mailable().url.clone();
    assert!(
        url.starts_with(&format!("http://{}/invitations/", tenant.domain)),
        "{url}"
    );
    assert_eq!(sent[0].mailable().inviter, manager.name);

    // The page that invited them lists the invitation, without its link: whoever opens that makes
    // the account.
    app.get("/users")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .with_cookies_from(&invited)
        .await
        .assert_inertia()
        .missing_flash("invitation_link")
        .has_count("invitations", 1)
        .equals("invitations.0.email", "ada@example.com");

    // Inviting them again while it's open is refused.
    app.post("/users")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .json(json!({ "email": "ada@example.com" }))
        .await
        .assert_invalid(&["email"]);

    let token = url.rsplit('/').next().unwrap().to_string();
    app.get(format!("/invitations/{token}"))
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .component("AcceptInvitation")
        .equals("invitation.email", "ada@example.com")
        .equals("invitation.organization", tenant.name.as_str())
        .equals("invitation.has_account", false);

    app.post(format!("/invitations/{token}"))
        .header("Host", &tenant.domain)
        .json(new_account("  Ada Lovelace "))
        .await
        .assert_redirect_to("/login");

    let user = User::query()
        .filter(User::email.eq("ada@example.com"))
        .first()
        .await?
        .expect("the account was made on acceptance");
    assert_eq!(user.name, "Ada Lovelace");
    assert!(user.email_verified_at.is_some());
    assert!(!user.is_platform_admin());
    assert!(TenantUser::is_member(tenant.id, user.id).await?);

    let invitation = UserCreationRequest::query().first().await?.unwrap();
    assert_eq!(invitation.status, CreationRequestStatus::Accepted);
    assert_eq!(invitation.accepted_user_id, Some(user.id));

    let log = UserLog::query()
        .filter(UserLog::user_id.eq(user.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(log.action, "membership.added");
    assert_eq!(log.actor_id, Some(manager.id));

    // They sign in with the password they chose.
    app.post("/login")
        .header("Host", &tenant.domain)
        .json(json!({ "email": "ada@example.com", "password": "a-new-password" }))
        .await
        .assert_redirect()
        .assert_authenticated_as(&user);

    // The link works once.
    app.post(format!("/invitations/{token}"))
        .header("Host", &tenant.domain)
        .json(new_account("Someone else"))
        .await
        .assert_invalid(&["invitation"]);

    Ok(())
}

#[laravel::test]
async fn accepting_needs_a_name_and_a_password(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    invitation_for(&tenant, "ada@example.com", "the-token").await?;

    app.post("/invitations/the-token")
        .header("Host", &tenant.domain)
        .json(json!({}))
        .await
        .assert_invalid(&["name", "password"]);
    app.post("/invitations/the-token")
        .header("Host", &tenant.domain)
        .json(new_account("   "))
        .await
        .assert_invalid(&["name"]);
    app.post("/invitations/the-token")
        .header("Host", &tenant.domain)
        .json(json!({ "name": "Ada", "password": "a-new-password", "password_confirmation": "different" }))
        .await
        .assert_invalid(&["password"]);

    assert!(
        User::query()
            .filter(User::email.eq("ada@example.com"))
            .first()
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn expired_revoked_and_unknown_links_say_the_same_thing(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    UserCreationRequest::factory()
        .for_tenant(tenant.id)
        .with_token("expired")
        .expired()
        .create()
        .await?;
    let revoked = invitation_for(&tenant, "revoked@example.com", "revoked").await?;
    UserCreationRequest::query()
        .filter(UserCreationRequest::id.eq(revoked.id))
        .update()
        .status(CreationRequestStatus::Revoked)
        .await?;
    invitation_for(&elsewhere, "other@example.com", "another-organization").await?;

    for token in ["expired", "revoked", "unknown", "another-organization"] {
        app.get(format!("/invitations/{token}"))
            .header("Host", &tenant.domain)
            .await
            .assert_ok()
            .assert_inertia()
            .component("AcceptInvitation")
            .equals("invitation", serde_json::Value::Null);
        app.post(format!("/invitations/{token}"))
            .header("Host", &tenant.domain)
            .json(new_account("Ada"))
            .await
            .assert_invalid(&["invitation"]);
    }

    assert_eq!(User::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_email_that_got_an_account_meanwhile_just_joins(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let invitation = invitation_for(&tenant, "ada@example.com", "the-token").await?;
    let existing = User::factory()
        .state(|user, _| user.email("ada@example.com").name("Ada Byron"))
        .create()
        .await?;

    app.get("/invitations/the-token")
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .equals("invitation.has_account", true);

    // Whatever else is sent, the account keeps its name and password.
    let mut accepting = new_account("Someone else");
    accepting["current_password"] = json!("password");
    app.post("/invitations/the-token")
        .header("Host", &tenant.domain)
        .json(accepting)
        .await
        .assert_redirect_to("/login");

    let user = User::find_or_fail(existing.id).await?;
    assert_eq!(user.name, "Ada Byron");
    assert!(laravel::hash::check("password", &user.password).await);
    assert!(TenantUser::is_member(tenant.id, existing.id).await?);
    let invitation = UserCreationRequest::find_or_fail(invitation.id).await?;
    assert_eq!(invitation.status, CreationRequestStatus::Accepted);
    assert_eq!(invitation.accepted_user_id, Some(existing.id));

    Ok(())
}

#[laravel::test]
async fn managers_resend_and_revoke_invitations(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    let invitation = invitation_for(&tenant, "ada@example.com", "first-token").await?;

    let resent = app
        .post(format!("/user-creation-requests/{}/email", invitation.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await;
    resent.assert_redirect();

    let sent = mail.queued::<InvitationEmail>();
    assert_eq!(sent.len(), 1);
    let new_token = sent[0].mailable().url.rsplit('/').next().unwrap().to_string();
    assert_ne!(new_token, "first-token");

    // The old link stops working; the new one does.
    app.get("/invitations/first-token")
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .equals("invitation", serde_json::Value::Null);
    app.get(format!("/invitations/{new_token}"))
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .equals("invitation.email", "ada@example.com");

    app.delete(format!("/user-creation-requests/{}", invitation.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_redirect();
    let revoked = UserCreationRequest::find_or_fail(invitation.id).await?;
    assert_eq!(revoked.status, CreationRequestStatus::Revoked);
    assert_eq!(revoked.revoked_by_user_id, Some(manager.id));

    app.post(format!("/invitations/{new_token}"))
        .header("Host", &tenant.domain)
        .json(new_account("Ada"))
        .await
        .assert_invalid(&["invitation"]);

    // A revoked invitation can't be revoked or resent, and drops off the list.
    app.delete(format!("/user-creation-requests/{}", invitation.id))
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_status(409);
    app.get("/users")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .await
        .assert_inertia()
        .has_count("invitations", 0);

    // Once it's revoked, they can be invited again.
    app.post("/users")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .json(json!({ "email": "ada@example.com" }))
        .await
        .assert_redirect();
    assert_eq!(mail.queued::<InvitationEmail>().len(), 2);

    Ok(())
}

#[laravel::test]
async fn an_expired_invitation_can_be_sent_again_as_a_new_one(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let tenant = Tenant::factory().create().await?;
    let manager = user_manager(&tenant).await?;
    UserCreationRequest::factory()
        .for_tenant(tenant.id)
        .expired()
        .state(|invitation, _| invitation.email("ada@example.com"))
        .create()
        .await?;

    app.post("/users")
        .header("Host", &tenant.domain)
        .acting_as(&manager)
        .json(json!({ "email": "ada@example.com" }))
        .await
        .assert_redirect();

    assert_eq!(mail.queued::<InvitationEmail>().len(), 1);
    assert_eq!(UserCreationRequest::open_in(tenant.id).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn managing_invitations_needs_the_permission_and_the_organization(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let elsewhere = Tenant::factory().create().await?;
    let member = member_of(&tenant, User::factory().create().await?).await?;
    grant(tenant.id, &member, PermissionName::ViewUsers).await?;
    let manager_elsewhere = user_manager(&elsewhere).await?;
    let invitation = invitation_for(&tenant, "ada@example.com", "the-token").await?;

    app.post("/users")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .json(json!({ "email": "someone@example.com" }))
        .await
        .assert_forbidden();
    app.post(format!("/user-creation-requests/{}/email", invitation.id))
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.delete(format!("/user-creation-requests/{}", invitation.id))
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    // Members without the permission don't see who's invited.
    app.get("/users")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("invitations", 0);

    app.delete(format!("/user-creation-requests/{}", invitation.id))
        .header("Host", &elsewhere.domain)
        .acting_as(&manager_elsewhere)
        .await
        .assert_not_found();

    assert!(UserCreationRequest::find_or_fail(invitation.id).await?.is_open());

    Ok(())
}

/// An organization that uses Dhivehi besides English.
async fn using_dhivehi() -> laravel::Result<Tenant> {
    let tenant = Tenant::factory().create().await?;
    let admin = User::factory().create().await?;
    DynamicTenantConfig::set(tenant.id, ConfigKey::ExtraLanguages, json!(["dv"]), admin.id).await?;
    Ok(tenant)
}

#[laravel::test]
async fn a_new_account_needs_a_name_in_each_of_the_organizations_languages(app: Application) -> laravel::Result<()> {
    let tenant = using_dhivehi().await?;
    invitation_for(&tenant, "ada@example.com", "the-token").await?;
    let accept = |body: serde_json::Value| {
        app.post("/invitations/the-token")
            .header("Host", &tenant.domain)
            .json(body)
    };

    app.get("/invitations/the-token")
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .has_count("invitation.aliases", 1)
        .equals("invitation.aliases.0.code", "dv")
        .equals("invitation.aliases.0.direction", "rtl");

    accept(new_account("Ada")).await.assert_invalid(&["aliases.dv"]);
    let mut blank = new_account("Ada");
    blank["aliases"] = json!([{ "code": "dv", "name": "   " }]);
    accept(blank).await.assert_invalid(&["aliases.dv"]);
    assert!(!User::query().filter(User::email.eq("ada@example.com")).exists().await?);

    let mut named = new_account("Ada");
    named["aliases"] = json!([{ "code": "dv", "name": " އޭޑާ " }]);
    accept(named).await.assert_redirect();
    let ada = User::query()
        .filter(User::email.eq("ada@example.com"))
        .first()
        .await?
        .expect("the account was made");
    assert_eq!(UserAlias::of(ada.id).await?.get("dv").map(String::as_str), Some("އޭޑާ"));

    Ok(())
}

#[laravel::test]
async fn an_existing_account_joins_without_names_and_cant_change_them(app: Application) -> laravel::Result<()> {
    let tenant = using_dhivehi().await?;
    let ada = User::factory()
        .state(|user, _| user.email("ada@example.com".to_string()))
        .create()
        .await?;
    invitation_for(&tenant, "ada@example.com", "the-token").await?;

    app.get("/invitations/the-token")
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .has_count("invitation.aliases", 0);
    // The link alone doesn't prove it's them, so it sets nothing on their account.
    app.post("/invitations/the-token")
        .header("Host", &tenant.domain)
        .json(json!({ "aliases": [{ "code": "dv", "name": "Mallory" }], "current_password": "password" }))
        .await
        .assert_invalid(&["aliases.dv"]);
    app.post("/invitations/the-token")
        .header("Host", &tenant.domain)
        .json(json!({ "current_password": "password" }))
        .await
        .assert_redirect();
    assert!(UserAlias::of(ada.id).await?.is_empty());

    Ok(())
}
