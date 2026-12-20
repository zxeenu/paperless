use std::time::Duration;

use app::models::{
    DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowLevel, DocumentWorkflowParticipant, Lockable, User,
    WorkflowStatus, document::Document, tenant::Tenant, tenant_user::TenantUser,
};
use laravel::{storage, str, testing::prelude::*};

#[laravel::test]
async fn guests_cannot_download_documents(app: Application) {
    let document_id = str::uuid();

    app.get(format!("/documents/{document_id}/file"))
        .await
        .assert_redirect();
}

#[laravel::test]
async fn authenticated_users_without_tenant_context_cannot_download_documents(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let document_id = str::uuid();

    app.get(format!("/documents/{document_id}/file"))
        .header("Host", "unknown-tenant.test")
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn authenticated_non_members_cannot_access_a_tenant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn tenant_members_cannot_download_nonexistent_documents(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let document_id = str::uuid();

    app.get(format!("/documents/{document_id}/file"))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn invalid_document_ids_return_not_found(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    app.get("/documents/not-a-uuid/file")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn tenant_members_cannot_download_documents_owned_by_another_tenant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let tenant_a = Tenant::factory().create().await?;
    let tenant_b = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant_b.id)
        .for_user(user.id)
        .create()
        .await?;

    let document = Document::factory().for_tenant(tenant_a.id).create().await?;

    app.get(format!("/documents/{}/file", document.id))
        .header("Host", &tenant_b.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn incomplete_documents_cannot_be_downloaded(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .incomplete()
        .create()
        .await?;

    app.get(format!("/documents/{}/file", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_status(409);

    // The middleware should release the lock even when the handler rejects the request.
    let lock = document.lock(Duration::from_secs(60))?;

    assert!(lock.acquire().await?);
    lock.release().await?;

    Ok(())
}

#[laravel::test]
async fn documents_page_only_displays_documents_owned_by_current_tenant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let tenant_a = Tenant::factory().create().await?;
    let tenant_b = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant_b.id)
        .for_user(user.id)
        .create()
        .await?;

    let document_a = Document::factory().for_tenant(tenant_a.id).create().await?;

    let document_b = Document::factory()
        .for_tenant(tenant_b.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    assert_ne!(document_a.id, document_b.id);

    app.get("/documents")
        .header("Host", &tenant_b.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Documents/Index")
        .equals("documents.0.id", document_b.id.to_string())
        .equals("total", 1_u64);

    Ok(())
}

#[laravel::test]
async fn documents_page_exposes_each_documents_current_version(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    document.rename("renamed.pdf".to_string()).await?;

    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Documents/Index")
        .equals("documents.0.id", document.id.to_string())
        .equals("documents.0.version", document.version + 1);

    Ok(())
}

#[laravel::test]
async fn documents_page_counts_workflows_by_status(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    for status in [
        WorkflowStatus::Rejected,
        WorkflowStatus::Rejected,
        WorkflowStatus::Pending,
    ] {
        DocumentWorkflow::factory()
            .for_(DocumentWorkflow::original_document, &document)
            .state(move |workflow, _| workflow.status(status))
            .create()
            .await?;
    }

    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("documents.0.workflow_counts.rejected", 2_u64)
        .equals("documents.0.workflow_counts.pending", 1_u64)
        .equals("documents.0.workflow_counts.draft", 0_u64);

    Ok(())
}

#[laravel::test]
async fn documents_page_links_to_the_workflow_draft(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let draft = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &document)
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &draft)
        .create()
        .await?;
    let placed = DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .create()
        .await?;
    DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &placed)
        .create()
        .await?;
    let waiting = User::factory().create().await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, &waiting)
        .create()
        .await?;

    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("documents.0.draft_workflow_id", draft.id.to_string())
        // Someone else created the draft, so the uploader can't discard it.
        .equals("documents.0.can_discard_draft", false)
        .equals(
            "documents.0.draft_signatories_without_boxes",
            vec![waiting.name.clone()],
        );

    Ok(())
}

#[laravel::test]
async fn documents_page_links_to_the_running_or_approved_workflows_approvals(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let mut current = Vec::new();
    for status in [WorkflowStatus::Pending, WorkflowStatus::Approved, WorkflowStatus::Draft] {
        let document = Document::factory()
            .for_tenant(tenant.id)
            .uploaded_by(user.id)
            .create()
            .await?;
        let workflow = DocumentWorkflow::factory()
            .for_(DocumentWorkflow::original_document, &document)
            .for_(DocumentWorkflow::created_by_user, &user)
            .state(move |workflow, _| workflow.status(status))
            .create()
            .await?;
        let expected = (status != WorkflowStatus::Draft).then(|| workflow.id.to_string());
        current.push((document.id.to_string(), expected));
    }

    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("documents", move |documents: serde_json::Value| {
            current.iter().all(|(document_id, expected)| {
                documents
                    .as_array()
                    .and_then(|documents| documents.iter().find(|document| document["id"] == *document_id))
                    .is_some_and(|document| document["current_workflow_id"].as_str() == expected.as_deref())
            })
        });

    Ok(())
}

#[laravel::test]
async fn tenant_members_can_download_completed_documents(app: Application) -> laravel::Result<()> {
    let _fake_disk = storage::fake("s3").unwrap();

    let user = User::factory().create().await?;
    let tenant = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    storage::put(&document.storage_key, app::testing::pdf()).await?;

    app.get(format!("/documents/{}/file", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header_contains("content-disposition", "inline")
        .assert_header_contains("content-disposition", &document.original_filename);

    Ok(())
}

#[laravel::test]
async fn users_cannot_access_documents_owned_by_another_active_tenant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let tenant_a = Tenant::factory().create().await?;
    let tenant_b = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant_a.id)
        .for_user(user.id)
        .create()
        .await?;

    TenantUser::factory()
        .for_tenant(tenant_b.id)
        .for_user(user.id)
        .create()
        .await?;

    let document = Document::factory().for_tenant(tenant_a.id).create().await?;

    // The user belongs to both tenants, but is currently accessing tenant B.
    app.get(format!("/documents/{}/file", document.id))
        .header("Host", &tenant_b.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn tenant_ownership_rejection_releases_the_document_lock(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let tenant_a = Tenant::factory().create().await?;
    let tenant_b = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant_b.id)
        .for_user(user.id)
        .create()
        .await?;

    let document = Document::factory().for_tenant(tenant_a.id).create().await?;

    app.get(format!("/documents/{}/file", document.id))
        .header("Host", &tenant_b.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    // The lock middleware must release the lock after the ownership middleware rejects.
    let lock = document.lock(Duration::from_secs(60))?;

    assert!(lock.acquire().await?);
    lock.release().await?;

    Ok(())
}

#[laravel::test]
async fn ownership_is_checked_before_document_completion(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let tenant_a = Tenant::factory().create().await?;
    let tenant_b = Tenant::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant_b.id)
        .for_user(user.id)
        .create()
        .await?;

    let document = Document::factory()
        .for_tenant(tenant_a.id)
        .incomplete()
        .create()
        .await?;

    app.get(format!("/documents/{}/file", document.id))
        .header("Host", &tenant_b.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn documents_page_only_lists_the_users_own_uploads(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = User::factory().create().await?;
    let colleague = User::factory().create().await?;

    for member in [&user, &colleague] {
        TenantUser::factory()
            .for_tenant(tenant.id)
            .for_user(member.id)
            .create()
            .await?;
    }

    let mine = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(colleague.id)
        .create()
        .await?;

    app.get("/documents")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("total", 1_u64)
        .equals("documents.0.id", mine.id.to_string());

    Ok(())
}

#[laravel::test]
async fn a_link_can_open_the_documents_page_with_the_upload_drawer(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    for (path, opens) in [("/documents", false), ("/documents?upload=true", true)] {
        app.get(path)
            .header("Host", &tenant.domain)
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_inertia()
            .equals("opens_upload", opens);
    }

    Ok(())
}
