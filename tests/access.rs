// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant, PermissionName, Tenant, TenantUser,
    User,
};
use app::testing::grant;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

struct Setup {
    tenant: Tenant,
    document: Document,
    workflow: DocumentWorkflow,
    uploader: User,
    signatory: User,
    bystander: User,
}

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

/// A draft the uploader made on their document, with one signatory.
async fn setup() -> laravel::Result<Setup> {
    let tenant = Tenant::factory().create().await?;
    let uploader = member_of(&tenant).await?;
    let signatory = member_of(&tenant).await?;
    let bystander = member_of(&tenant).await?;

    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(uploader.id)
        .create()
        .await?;
    let workflow = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &uploader)
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, &signatory)
        .create()
        .await?;

    Ok(Setup {
        tenant,
        document,
        workflow,
        uploader,
        signatory,
        bystander,
    })
}

#[laravel::test]
async fn approvals_are_for_the_workflows_creator_and_signatories(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let approvals = |user: &User| {
        app.get(format!("/workflows/{}/approvals", setup.workflow.id))
            .header("Host", &setup.tenant.domain)
            .acting_as(user)
    };

    approvals(&setup.uploader).await.assert_ok();
    approvals(&setup.signatory).await.assert_ok();
    approvals(&setup.bystander).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn downloads_are_for_people_involved_with_the_document(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3").unwrap();
    let setup = setup().await?;
    storage::put(&setup.document.storage_key, app::testing::pdf()).await?;
    let download = |user: &User| {
        app.get(format!("/documents/{}/file", setup.document.id))
            .header("Host", &setup.tenant.domain)
            .acting_as(user)
    };

    download(&setup.uploader).await.assert_ok();
    download(&setup.signatory).await.assert_ok();
    download(&setup.bystander).await.assert_forbidden();

    grant(setup.tenant.id, &setup.bystander, PermissionName::DownloadAnyDocument).await?;

    download(&setup.bystander).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn only_the_uploader_renames_or_starts_a_workflow_on_a_document_by_default(
    app: Application,
) -> laravel::Result<()> {
    let setup = setup().await?;

    for user in [&setup.signatory, &setup.bystander] {
        app.patch(format!("/documents/{}", setup.document.id))
            .header("Host", &setup.tenant.domain)
            .acting_as(user)
            .json(json!({ "original_filename": "renamed.pdf", "version": setup.document.version }))
            .await
            .assert_forbidden();

        app.post(format!("/documents/{}/workflows", setup.document.id))
            .header("Host", &setup.tenant.domain)
            .acting_as(user)
            .json(json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [user.id] }] }))
            .await
            .assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn the_start_workflows_permission_allows_a_workflow_on_documents_they_can_see(
    app: Application,
) -> laravel::Result<()> {
    let setup = setup().await?;
    let document = Document::factory()
        .for_tenant(setup.tenant.id)
        .uploaded_by(setup.uploader.id)
        .create()
        .await?;
    grant(setup.tenant.id, &setup.bystander, PermissionName::StartWorkflows).await?;
    let start = || {
        app.post(format!("/documents/{}/workflows", document.id))
            .header("Host", &setup.tenant.domain)
            .acting_as(&setup.bystander)
            .json(json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [setup.signatory.id] }] }))
    };

    // A draft would make them involved, and so able to download a document they couldn't see.
    start().await.assert_forbidden();
    assert!(
        !DocumentWorkflow::query()
            .filter(DocumentWorkflow::original_document_id.eq(document.id))
            .exists()
            .await?
    );

    grant(setup.tenant.id, &setup.bystander, PermissionName::DownloadAnyDocument).await?;
    start().await.assert_ok();

    let workflow = DocumentWorkflow::query()
        .filter(DocumentWorkflow::original_document_id.eq(document.id))
        .first()
        .await?
        .expect("the workflow was created");
    assert_eq!(workflow.created_by_user_id, setup.bystander.id);

    Ok(())
}

#[laravel::test]
async fn only_the_creator_edits_or_starts_a_draft(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;
    let id = setup.workflow.id;

    for user in [&setup.signatory, &setup.bystander] {
        let request = |method: &str, path: String| {
            let request = match method {
                "get" => app.get(path),
                "put" => app.put(path),
                _ => app.post(path),
            };
            request.header("Host", &setup.tenant.domain).acting_as(user)
        };

        request("get", format!("/workflows/{id}")).await.assert_forbidden();
        request("get", format!("/workflows/{id}/signature-placement"))
            .await
            .assert_forbidden();
        request("put", format!("/workflows/{id}"))
            .json(json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [user.id] }] }))
            .await
            .assert_forbidden();
        request("put", format!("/workflows/{id}/fields"))
            .json(json!({ "fields": [] }))
            .await
            .assert_forbidden();
        request("post", format!("/workflows/{id}/start"))
            .await
            .assert_forbidden();
    }

    Ok(())
}

#[laravel::test]
async fn logging_out_ends_the_session(app: Application) -> laravel::Result<()> {
    let setup = setup().await?;

    app.post("/logout")
        .header("Host", &setup.tenant.domain)
        .acting_as(&setup.uploader)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}
