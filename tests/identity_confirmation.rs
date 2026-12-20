// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    ConfigKey, Document, DocumentKind, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField,
    DocumentWorkflowLevel, DocumentWorkflowParticipant, DynamicTenantConfig, IdentityConfirmation, ParticipantStatus,
    PlatformConfigRule, RuleSetting, Tenant, TenantUser, User, UserSignatureDocument,
};
use app::testing::two_factor_code;
use laravel::http::StatusCode;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::json;

struct Running {
    tenant: Tenant,
    workflow: DocumentWorkflow,
    owner: User,
    signatory: User,
    participant: DocumentWorkflowParticipant,
}

async fn member_of(tenant: &Tenant, user: User) -> laravel::Result<User> {
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

/// A running workflow with one level and one signatory, who has a saved signature.
async fn running_workflow(signatory: User) -> laravel::Result<Running> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant, User::factory().create().await?).await?;
    let signatory = member_of(&tenant, signatory).await?;

    let document = Document::factory().for_tenant(tenant.id).create().await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &owner)
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .active()
        .create()
        .await?;
    let participant = DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, &signatory)
        .create()
        .await?;
    DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &participant)
        .create()
        .await?;

    let image = Document::factory()
        .for_tenant(tenant.id)
        .state(|document, _| {
            document
                .kind(DocumentKind::Signature)
                .sha256(Some("signature-hash".to_string()))
        })
        .create()
        .await?;
    UserSignatureDocument::factory()
        .for_(UserSignatureDocument::document, &image)
        .for_(UserSignatureDocument::user, &signatory)
        .create()
        .await?;

    Ok(Running {
        tenant,
        workflow,
        owner,
        signatory,
        participant,
    })
}

fn decide(app: &Application, running: &Running, body: serde_json::Value) -> TestRequest {
    app.post(format!("/workflows/{}/decision", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&running.signatory)
        .json(body)
}

fn review(app: &Application, running: &Running) -> TestRequest {
    app.get(format!("/workflows/{}/review", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.signatory)
}

async fn decided(running: &Running) -> laravel::Result<DocumentWorkflowParticipant> {
    DocumentWorkflowParticipant::find_or_fail(running.participant.id).await
}

/// How the audit entry for the signatory's decision says they confirmed it was them.
async fn audited(running: &Running, action: &str) -> laravel::Result<serde_json::Value> {
    let log = DocumentWorkflowAuditLog::query()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(running.workflow.id)
                & DocumentWorkflowAuditLog::action.eq(action),
        )
        .first()
        .await?
        .expect("the decision is audited");

    Ok(log.metadata.unwrap_or_default()["identity_confirmed_with"].clone())
}

#[laravel::test]
async fn approving_asks_for_a_code_from_the_authenticator_app(app: Application) -> laravel::Result<()> {
    let _disk = laravel::storage::fake("s3").unwrap();
    let running = running_workflow(User::factory().create().await?).await?;

    review(&app, &running)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("participation.must_confirm_identity", true)
        .equals("participation.confirms_identity_with", "two_factor");

    decide(&app, &running, json!({ "decision": "approve" }))
        .await
        .assert_status(StatusCode::PRECONDITION_REQUIRED)
        .assert_json_path(
            "message",
            "Enter the code from your authenticator app to confirm it's you.",
        );
    decide(
        &app,
        &running,
        json!({ "decision": "approve", "confirmation": "000000" }),
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(decided(&running).await?.status, ParticipantStatus::Pending);

    let code = two_factor_code(&running.signatory, 0);
    let approved = decide(&app, &running, json!({ "decision": "approve", "confirmation": code })).await;
    approved.assert_ok().assert_session_present("identity.since");

    let participant = decided(&running).await?;
    assert_eq!(participant.status, ParticipantStatus::Approved);
    assert_eq!(
        participant.identity_confirmed_with,
        Some(IdentityConfirmation::TwoFactor)
    );
    assert_eq!(audited(&running, "participant.approved").await?, json!("two_factor"));

    Ok(())
}

#[laravel::test]
async fn someone_without_two_factor_confirms_with_their_password(app: Application) -> laravel::Result<()> {
    let running = running_workflow(User::factory().without_two_factor().create().await?).await?;

    decide(
        &app,
        &running,
        json!({ "decision": "reject", "reason": "Wrong totals." }),
    )
    .await
    .assert_status(StatusCode::PRECONDITION_REQUIRED)
    .assert_json_path("message", "Enter your password to confirm it's you.");
    decide(
        &app,
        &running,
        json!({ "decision": "reject", "reason": "Wrong totals.", "confirmation": "not-it" }),
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
    .assert_json_path("message", "That password isn't right.");

    decide(
        &app,
        &running,
        json!({ "decision": "reject", "reason": "Wrong totals.", "confirmation": "password" }),
    )
    .await
    .assert_ok();

    let participant = decided(&running).await?;
    assert_eq!(participant.status, ParticipantStatus::Rejected);
    assert_eq!(
        participant.identity_confirmed_with,
        Some(IdentityConfirmation::Password)
    );
    assert_eq!(audited(&running, "participant.rejected").await?, json!("password"));

    Ok(())
}

#[laravel::test]
async fn one_confirmation_covers_decisions_for_five_minutes(app: Application) -> laravel::Result<()> {
    let _disk = laravel::storage::fake("s3").unwrap();
    let running = running_workflow(User::factory().create().await?).await?;
    let confirmed = |seconds_ago: i64| {
        json!({ "identity": {
            "user_id": running.signatory.id,
            "since": laravel::now().timestamp().as_second() - seconds_ago,
            "with": "two_factor",
        } })
    };

    review(&app, &running)
        .with_session(confirmed(60))
        .await
        .assert_ok()
        .assert_inertia()
        .equals("participation.must_confirm_identity", false);

    decide(&app, &running, json!({ "decision": "approve" }))
        .with_session(confirmed(6 * 60))
        .await
        .assert_status(StatusCode::PRECONDITION_REQUIRED);

    decide(&app, &running, json!({ "decision": "approve" }))
        .with_session(confirmed(60))
        .await
        .assert_ok();
    assert_eq!(
        decided(&running).await?.identity_confirmed_with,
        Some(IdentityConfirmation::TwoFactor)
    );

    Ok(())
}

#[laravel::test]
async fn someone_elses_confirmation_in_the_session_doesnt_count(app: Application) -> laravel::Result<()> {
    let running = running_workflow(User::factory().create().await?).await?;

    decide(&app, &running, json!({ "decision": "approve" }))
        .with_session(json!({ "identity": {
            "user_id": running.owner.id,
            "since": laravel::now().timestamp().as_second(),
            "with": "two_factor",
        } }))
        .await
        .assert_status(StatusCode::PRECONDITION_REQUIRED);

    Ok(())
}

#[laravel::test]
async fn wrong_answers_are_rate_limited(app: Application) -> laravel::Result<()> {
    let running = running_workflow(User::factory().without_two_factor().create().await?).await?;
    let attempt = |answer: &str| {
        decide(
            &app,
            &running,
            json!({ "decision": "reject", "reason": "No.", "confirmation": answer }),
        )
    };

    for _ in 0..5 {
        attempt("guess").await.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    }
    attempt("password").await.assert_status(StatusCode::TOO_MANY_REQUESTS);

    // Waiting a minute gives five more, and then the hour's are used up.
    app.travel(61.seconds());
    for _ in 0..5 {
        attempt("guess").await.assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    }
    app.travel(61.seconds());
    attempt("password").await.assert_status(StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(decided(&running).await?.status, ParticipantStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn an_organization_can_turn_it_off_and_decisions_say_so(app: Application) -> laravel::Result<()> {
    let _disk = laravel::storage::fake("s3").unwrap();
    let running = running_workflow(User::factory().create().await?).await?;
    DynamicTenantConfig::set(
        running.tenant.id,
        ConfigKey::ConfirmIdentityWhenSigning,
        json!(false),
        running.owner.id,
    )
    .await?;

    review(&app, &running)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("participation.must_confirm_identity", false);
    decide(&app, &running, json!({ "decision": "approve" }))
        .await
        .assert_ok();

    assert_eq!(decided(&running).await?.identity_confirmed_with, None);
    assert_eq!(audited(&running, "participant.approved").await?, json!(null));

    Ok(())
}

#[laravel::test]
async fn the_platform_can_require_it_whatever_the_organization_chose(app: Application) -> laravel::Result<()> {
    let running = running_workflow(User::factory().create().await?).await?;
    DynamicTenantConfig::set(
        running.tenant.id,
        ConfigKey::ConfirmIdentityWhenSigning,
        json!(false),
        running.owner.id,
    )
    .await?;
    let platform_admin = User::factory().admin().create().await?;
    PlatformConfigRule::set(
        ConfigKey::ConfirmIdentityWhenSigning,
        RuleSetting::locked(json!(true)),
        platform_admin.id,
    )
    .await?;

    decide(&app, &running, json!({ "decision": "approve" }))
        .await
        .assert_status(StatusCode::PRECONDITION_REQUIRED);

    Ok(())
}
