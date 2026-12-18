// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    Document, DocumentDownload, DocumentKind, DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, ParticipantStatus, Tenant, TenantUser, User, UserSignatureDocument,
    WorkflowLevelStatus,
};
use laravel::model::update;
use laravel::storage;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

/// A running two-level workflow; `first` signs in level 1, which is active, and `second` in level 2.
async fn running_workflow(
    tenant: &Tenant,
    name: &'static str,
    first: &User,
    second: &User,
) -> laravel::Result<(DocumentWorkflowParticipant, DocumentWorkflowParticipant)> {
    let document = Document::factory().for_tenant(tenant.id).create().await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .state(move |workflow, _| workflow.name(name).max_level(2i16))
        .create()
        .await?;

    let active = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .state(|level, _| {
            level
                .status(WorkflowLevelStatus::Active)
                .activated_at(Some(laravel::now()))
                .name(Some("Legal review".to_string()))
        })
        .create()
        .await?;
    let later = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .level(2)
        .create()
        .await?;

    let first = DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &active)
        .for_(DocumentWorkflowParticipant::user, first)
        .create()
        .await?;
    let second = DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &later)
        .for_(DocumentWorkflowParticipant::user, second)
        .create()
        .await?;

    Ok((first, second))
}

fn signatures(app: &Application, tenant: &Tenant, user: &User, query: &str) -> TestRequest {
    app.get(format!("/signatures{query}"))
        .header("Host", &tenant.domain)
        .acting_as(user)
}

#[laravel::test]
async fn requests_waiting_for_the_user_are_listed_with_their_boxes(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let me = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let (mine, _) = running_workflow(&tenant, "Lease approval", &me, &colleague).await?;

    for page in [3, 1, 3] {
        DocumentWorkflowField::factory()
            .for_(DocumentWorkflowField::document_workflow_participant, &mine)
            .on_page(page)
            .create()
            .await?;
    }

    signatures(&app, &tenant, &me, "")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Signatures/Index")
        .equals("tab", "waiting")
        .has_count("requests", 1)
        .equals("requests.0.workflow.name", "Lease approval")
        .equals("requests.0.workflow.type", "electronic_signature")
        .equals("requests.0.level_name", "Legal review")
        .equals("requests.0.box_count", 3_u64)
        .equals("requests.0.pages", vec![1, 3])
        .equals("counts.waiting", 1_u64)
        .equals("counts.upcoming", 0_u64)
        .equals("saved_signature", serde_json::Value::Null);

    // The colleague's level hasn't started, so it's upcoming for them, not waiting.
    signatures(&app, &tenant, &colleague, "")
        .await
        .assert_inertia()
        .has_count("requests", 0)
        .equals("counts.upcoming", 1_u64);

    signatures(&app, &tenant, &colleague, "?tab=upcoming")
        .await
        .assert_inertia()
        .has_count("requests", 1)
        .equals("requests.0.level", 2);

    Ok(())
}

#[laravel::test]
async fn decisions_move_to_completed(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let me = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let (mine, _) = running_workflow(&tenant, "Lease approval", &me, &colleague).await?;

    DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::id.eq(mine.id))
        .update()
        .status(ParticipantStatus::Approved)
        .decision_at(Some(laravel::now()))
        .await?;

    signatures(&app, &tenant, &me, "?tab=completed")
        .await
        .assert_inertia()
        .equals("tab", "completed")
        .has_count("requests", 1)
        .equals("requests.0.status", "approved")
        .equals("counts.waiting", 0_u64)
        .equals("counts.completed", 1_u64);

    Ok(())
}

#[laravel::test]
async fn drafts_and_other_organizations_are_left_out(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let me = member_of(&tenant).await?;

    // A draft hasn't asked anyone to sign yet.
    let level = DocumentWorkflowLevel::factory()
        .for_(
            DocumentWorkflowLevel::document_workflow,
            &DocumentWorkflow::factory()
                .for_(
                    DocumentWorkflow::original_document,
                    &Document::factory().for_tenant(tenant.id).create().await?,
                )
                .create()
                .await?,
        )
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, &me)
        .create()
        .await?;

    // Neither does another organization's workflow, even when the same person signs in it.
    let elsewhere = Tenant::factory().create().await?;
    TenantUser::factory()
        .for_tenant(elsewhere.id)
        .for_user(me.id)
        .create()
        .await?;
    let stranger = member_of(&elsewhere).await?;
    running_workflow(&elsewhere, "Elsewhere", &me, &stranger).await?;

    signatures(&app, &tenant, &me, "")
        .await
        .assert_inertia()
        .has_count("requests", 0)
        .equals("counts.waiting", 0_u64)
        .equals("counts.upcoming", 0_u64)
        .equals("counts.completed", 0_u64);

    Ok(())
}

/// `user`'s saved signature in `tenant`, with its PNG in storage.
async fn saved_signature(tenant: &Tenant, user: &User) -> laravel::Result<UserSignatureDocument> {
    let image = Document::factory()
        .for_tenant(tenant.id)
        .state(|document, _| document.kind(DocumentKind::Signature).content_type("image/png"))
        .create()
        .await?;
    storage::put(&image.storage_key, app::testing::png(200, 80)).await?;

    UserSignatureDocument::factory()
        .for_(UserSignatureDocument::document, &image)
        .for_(UserSignatureDocument::user, user)
        .create()
        .await
}

#[laravel::test]
async fn a_saved_signature_is_served_by_the_app_to_its_owner_only(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let signature = saved_signature(&tenant, &owner).await?;
    let url = format!("/signatures/{}/image", signature.id);

    // The page links to the app, not to storage.
    signatures(&app, &tenant, &owner, "")
        .await
        .assert_inertia()
        .equals("saved_signature.url", url.as_str());

    app.get(&url)
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_header("content-type", "image/png")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("cache-control", "private, no-store");

    // Each load is in the download log, against the signature's own image.
    let logged = DocumentDownload::query().get().await?;
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].document_id, signature.document_id);
    assert_eq!(logged[0].original_document_id, signature.document_id);
    assert_eq!(logged[0].user_id, Some(owner.id));
    assert_eq!(logged[0].action, "opened");

    app.get(&url)
        .header("Host", &tenant.domain)
        .acting_as(&colleague)
        .await
        .assert_status(403);

    // Another organization's member gets nothing, not even a refusal.
    let elsewhere = Tenant::factory().create().await?;
    let outsider = member_of(&elsewhere).await?;
    app.get(&url)
        .header("Host", &elsewhere.domain)
        .acting_as(&outsider)
        .await
        .assert_status(404);

    // A replaced signature is gone, even for its owner.
    let mut signature = signature;
    update!(signature {
        deleted_at: Some(laravel::now().timestamp())
    })
    .await?;
    app.get(&url)
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .await
        .assert_status(404);

    // Refusals aren't logged as loads.
    assert_eq!(DocumentDownload::query().count().await?, 1);

    Ok(())
}
