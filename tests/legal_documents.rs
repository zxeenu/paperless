// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::features;
use app::legal::{LegalDocument, LegalDocumentKind, LegalLibrary};
use app::models::{LegalAcceptance, Tenant, User};
use app::testing::member_of;
use laravel::testing::prelude::*;
use laravel::{feature, mail};
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

fn terms(version: &str, text: &str) -> LegalDocument {
    LegalDocument::new(LegalDocumentKind::Terms, version, text, None)
}

fn privacy(version: &str) -> LegalDocument {
    LegalDocument::new(LegalDocumentKind::Privacy, version, "# Privacy", None)
}

fn dpa(version: &str, text: &str) -> LegalDocument {
    LegalDocument::new(LegalDocumentKind::DataProcessing, version, text, None)
}

async fn agreements_of(user: &User) -> laravel::Result<Vec<LegalAcceptance>> {
    LegalAcceptance::query()
        .filter(LegalAcceptance::user_id.eq(user.id))
        .get()
        .await
}

#[laravel::test]
fn the_repositorys_documents_are_named_and_written_as_expected() {
    let library = LegalLibrary::from_files();
    let first = library
        .find(LegalDocumentKind::Terms, "2026-12-23")
        .expect("resources/legal/terms/2026-12-23.en.md");
    assert!(first.body_en.starts_with("# Terms of service"));
    assert_eq!(first.changes_en, None);
    let second = library
        .find(LegalDocumentKind::Terms, "2026-12-24")
        .expect("resources/legal/terms/2026-12-24.en.md");
    assert!(second.body_en.starts_with("# Terms of service"));
    assert!(second.changes_en.is_some());
    let privacy = library
        .find(LegalDocumentKind::Privacy, "2026-12-24")
        .expect("resources/legal/privacy/2026-12-24.en.md");
    assert!(privacy.body_en.starts_with("# Privacy policy"));
}

#[laravel::test]
fn a_file_says_what_changed_in_its_front_matter() {
    let document = terms("2027-01-01", "---\nchanges: Longer retention.\n---\n# Terms\n");

    assert_eq!(document.changes_en.as_deref(), Some("Longer retention."));
    assert_eq!(document.body_en, "# Terms");
    assert_eq!(document.sha256, app::digest::sha256("# Terms"));
    assert_eq!(terms("2027-01-01", "# Terms").changes_en, None);
}

#[laravel::test]
async fn nobody_is_asked_before_anything_is_in_force(app: Application) -> laravel::Result<()> {
    app.swap(LegalLibrary::new(vec![terms("2999-01-01", "# Later")]));
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;

    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_ok();
    app.get("/legal/terms")
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Legal/Show")
        .equals("document", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn members_agree_to_new_terms_before_going_on(app: Application) -> laravel::Result<()> {
    let first = terms("2026-01-01", "# Terms");
    let privacy_policy = privacy("2026-01-01");
    // The data-processing agreement is the organization's, not asked of members who never agreed to one.
    let mut all = vec![first.clone(), privacy_policy.clone(), dpa("2026-01-01", "# DPA")];
    app.swap(LegalLibrary::new(all.clone()));
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;

    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_redirect_to("/legal/acceptance");
    app.get("/navigation")
        .header("Host", &tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&member)
        .await
        .assert_forbidden();

    app.get("/legal/acceptance")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Legal/Accept")
        .has_count("documents", 2)
        .equals("documents.0.kind", "terms")
        .equals("documents.0.href", "/legal/terms")
        .equals("documents.1.kind", "privacy");

    // Only what they were shown: a version that took effect while they read is asked for again.
    app.post("/legal/acceptances")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .json(json!({ "documents": [first.sha256] }))
        .await
        .assert_invalid(&["documents"]);
    assert!(agreements_of(&member).await?.is_empty());

    app.post("/legal/acceptances")
        .header("Host", &tenant.domain)
        .header("User-Agent", "Firefox")
        .acting_as(&member)
        .json(json!({ "documents": [first.sha256, privacy_policy.sha256] }))
        .await
        .assert_redirect_to("/dashboard");

    let agreed = agreements_of(&member).await?;
    assert_eq!(agreed.len(), 2);
    assert!(agreed.iter().all(|agreement| agreement.tenant_id == Some(tenant.id)
        && agreement.version == "2026-01-01"
        && agreement.user_email == member.email
        && agreement.user_name == member.name
        && agreement.user_agent.as_deref() == Some("Firefox")
        && agreement.ip_address.is_some()));
    assert!(agreed.iter().any(|agreement| agreement.sha256 == first.sha256));

    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_ok();
    app.get("/legal/acceptance")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_redirect_to("/dashboard");

    // A new file asks again, with what changed.
    let second = terms("2026-06-01", "---\nchanges: What changed.\n---\n# Terms, again");
    all.push(second.clone());
    app.swap(LegalLibrary::new(all.clone()));
    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_redirect_to("/legal/acceptance");
    app.get("/legal/acceptance")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("documents", 1)
        .equals("documents.0.version", "2026-06-01")
        .equals("documents.0.changes", "What changed.");
    app.post("/legal/acceptances")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .json(json!({ "documents": [second.sha256] }))
        .await
        .assert_redirect_to("/dashboard");
    assert_eq!(agreements_of(&member).await?.len(), 3);

    // So does editing a version in force: what they agreed to isn't what it says any more.
    all.pop();
    all.push(terms("2026-06-01", "# Terms, edited"));
    app.swap(LegalLibrary::new(all));
    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_redirect_to("/legal/acceptance");

    Ok(())
}

#[laravel::test]
async fn people_asked_to_agree_can_still_sign_out(app: Application) -> laravel::Result<()> {
    app.swap(LegalLibrary::new(vec![terms("2026-01-01", "# Terms")]));
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;

    app.post("/logout")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_redirect()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn an_impersonated_session_is_not_asked_and_cannot_agree(app: Application) -> laravel::Result<()> {
    let document = terms("2026-01-01", "# Terms");
    app.swap(LegalLibrary::new(vec![document.clone()]));
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;
    let impersonator = User::factory().admin().create().await?;
    let impersonating = json!({ "impersonator_id": impersonator.id, "impersonated_tenant_id": tenant.id });

    app.get("/dashboard")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .with_session(impersonating.clone())
        .await
        .assert_ok();
    app.post("/legal/acceptances")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .with_session(impersonating)
        .json(json!({ "documents": [document.sha256] }))
        .await
        .assert_forbidden();
    assert!(agreements_of(&member).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn anyone_reads_the_version_in_force_in_their_language(app: Application) -> laravel::Result<()> {
    app.swap(LegalLibrary::new(vec![
        terms("2026-01-01", "# Terms v1"),
        LegalDocument::new(LegalDocumentKind::Terms, "2026-06-01", "# Terms v2", Some("# ޝަރުތުތައް")),
        terms("2999-01-01", "# Not yet"),
    ]));
    let tenant = Tenant::factory().create().await?;

    app.get("/legal/terms")
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .equals("document.version", "2026-06-01")
        .equals("document.body", "# Terms v2")
        .equals("document.translated", false);
    app.get("/legal/terms")
        .header("Host", &tenant.domain)
        .cookie("language", "dv")
        .await
        .assert_inertia()
        .equals("document.body", "# ޝަރުތުތައް")
        .equals("document.translated", true);
    app.get("/legal/cookies")
        .header("Host", &tenant.domain)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_registering_admin_agrees_for_themselves_and_the_organization(app: Application) -> laravel::Result<()> {
    let mut documents = vec![
        terms("2026-01-01", "# Terms"),
        privacy("2026-01-01"),
        dpa("2026-01-01", "# DPA"),
    ];
    let library = app.swap(LegalLibrary::new(documents.clone()));
    feature::fake(features::registration, true);
    let mail = mail::fake();

    let started = app
        .post("/register")
        .header("Host", PLATFORM)
        .json(json!({
            "name": "Ada Lovelace",
            "email": "ada@northwind.example.com",
            "password": "correct-horse-battery",
            "password_confirmation": "correct-horse-battery",
        }))
        .await;
    let code = mail.queued::<app::registration::RegistrationCodeEmail>()[0]
        .mailable()
        .code
        .clone();
    let verified = app
        .post("/register/verification")
        .header("Host", PLATFORM)
        .with_cookies_from(&started)
        .json(json!({ "code": code }))
        .await;

    app.get("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&verified)
        .await
        .assert_inertia()
        .has_count("registering.agreements", 3)
        .equals("registering.agreements.2.kind", "data_processing");

    app.post("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&verified)
        .json(json!({ "name": "Northwind Traders" }))
        .await
        .assert_invalid(&["accept_legal"]);
    app.assert_database_missing("users", json!({ "email": "ada@northwind.example.com" }))
        .await;

    app.post("/register/organization")
        .header("Host", PLATFORM)
        .with_cookies_from(&verified)
        .json(json!({ "name": "Northwind Traders", "accept_legal": true }))
        .await
        .assert_redirect();

    let user = User::query()
        .filter(User::email.eq("ada@northwind.example.com"))
        .first()
        .await?
        .expect("the account was created");
    let tenant = Tenant::query()
        .filter(Tenant::name.eq("Northwind Traders"))
        .first()
        .await?
        .expect("the organization was created");
    let agreed = agreements_of(&user).await?;
    assert_eq!(agreed.len(), 3);
    assert!(agreed.iter().all(|agreement| agreement.tenant_id == Some(tenant.id)));
    assert!(library.awaiting(&user).await?.is_empty());

    // Having agreed to one, they're asked to agree to the next.
    documents.push(dpa("2026-06-01", "# DPA, again"));
    assert_eq!(LegalLibrary::new(documents).awaiting(&user).await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn joining_by_invitation_agrees_to_the_terms_and_privacy_policy(app: Application) -> laravel::Result<()> {
    let library = app.swap(LegalLibrary::new(vec![
        terms("2026-01-01", "# Terms"),
        privacy("2026-01-01"),
        dpa("2026-01-01", "# DPA"),
    ]));
    let tenant = Tenant::factory().create().await?;
    app::models::UserCreationRequest::factory()
        .for_tenant(tenant.id)
        .with_token("the-token")
        .state(|invitation, _| invitation.email("grace@example.com"))
        .create()
        .await?;

    app.get("/invitations/the-token")
        .header("Host", &tenant.domain)
        .await
        .assert_inertia()
        .has_count("invitation.agreements", 2);

    let account = json!({
        "name": "Grace Hopper",
        "password": "a-new-password",
        "password_confirmation": "a-new-password",
    });
    app.post("/invitations/the-token")
        .header("Host", &tenant.domain)
        .json(account.clone())
        .await
        .assert_invalid(&["accept_legal"]);
    app.assert_database_missing("users", json!({ "email": "grace@example.com" }))
        .await;

    let mut agreeing = account;
    agreeing["accept_legal"] = json!(true);
    app.post("/invitations/the-token")
        .header("Host", &tenant.domain)
        .json(agreeing)
        .await
        .assert_redirect_to("/login");

    let user = User::query()
        .filter(User::email.eq("grace@example.com"))
        .first()
        .await?
        .expect("the account was created");
    assert_eq!(agreements_of(&user).await?.len(), 2);
    assert!(library.awaiting(&user).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn platform_admins_see_every_version_and_who_agreed(app: Application) -> laravel::Result<()> {
    let first = terms("2026-01-01", "# Terms");
    app.swap(LegalLibrary::new(vec![
        first.clone(),
        terms("2999-01-01", "---\nchanges: Later.\n---\n# Terms v2"),
    ]));
    let admin = User::factory().admin().create().await?;
    let tenant = Tenant::factory().create().await?;
    let member = member_of(&tenant).await?;

    app.post("/legal/acceptances")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .json(json!({ "documents": [first.sha256] }))
        .await
        .assert_redirect_to("/dashboard");

    app.get("/platform/legal")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Legal/Index")
        .has_count("documents", 2)
        .equals("documents.0.version", "2999-01-01")
        .equals("documents.0.upcoming", true)
        .equals("documents.1.in_force", true)
        .equals("documents.1.acceptances", 1)
        .equals("documents.1.href", "/platform/legal/terms/2026-01-01");

    app.get("/platform/legal/terms/2026-01-01")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Legal/Show")
        .equals("document.file", "resources/legal/terms/2026-01-01.en.md")
        .has_count("acceptances", 1)
        .equals("acceptances.0.email", member.email.as_str())
        .equals("acceptances.0.tenant.id", tenant.id.to_string());
    app.get("/platform/legal/terms/2025-01-01")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_not_found();

    for path in ["/platform/legal", "/platform/legal/terms/2026-01-01"] {
        app.get(path)
            .header("Host", PLATFORM)
            .acting_as(&member)
            .await
            .assert_forbidden();
    }

    Ok(())
}
