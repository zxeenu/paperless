use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant, Folder, FolderDocument,
    ParticipantStatus, Tenant, TenantUser, User, WorkflowLevelStatus,
};
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn member(tenant: &Tenant, name: &'static str, email: &'static str) -> laravel::Result<User> {
    let user = User::factory()
        .state(move |user, _| user.name(name).email(email))
        .create()
        .await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

async fn document_of(tenant: &Tenant, uploader: &User, filename: &'static str) -> laravel::Result<Document> {
    Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(uploader.id)
        .state(move |document, _| document.original_filename(filename))
        .create()
        .await
}

/// A running workflow on `document`, started by `creator`, with `signer` waiting in it.
async fn workflow_on(
    document: &Document,
    creator: &User,
    signer: &User,
    name: &'static str,
) -> laravel::Result<DocumentWorkflow> {
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, document)
        .for_(DocumentWorkflow::created_by_user, creator)
        .state(move |workflow, _| workflow.name(name))
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .state(|level, _| level.status(WorkflowLevelStatus::Active))
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, signer)
        .state(|participant, _| participant.status(ParticipantStatus::Pending))
        .create()
        .await?;

    Ok(workflow)
}

async fn folder_holding(document: &Document, owner: &User, name: &'static str) -> laravel::Result<Folder> {
    let folder = Folder::factory()
        .for_tenant(document.tenant_id)
        .owned_by(owner.id)
        .state(move |folder, _| folder.name(name))
        .create()
        .await?;
    create!(FolderDocument {
        tenant_id: folder.tenant_id,
        folder_id: folder.id,
        document_id: document.id,
        added_by_user_id: Some(owner.id),
    })
    .await?;

    Ok(folder)
}

fn search(app: &Application, tenant: &Tenant, user: &User, q: &str) -> TestRequest {
    app.get(format!("/search?q={}", urlencoding::encode(q)))
        .header("Host", &tenant.domain)
        .header("Accept", "application/json")
        .acting_as(user)
}

/// Each result as `kind title: relation(detail), …`, in order.
async fn found(request: TestRequest) -> Vec<String> {
    let response = request.await;
    response.assert_ok();
    let body: Value = response.json();

    body["results"]
        .as_array()
        .expect("results")
        .iter()
        .map(|result| {
            let matches: Vec<String> = result["matches"]
                .as_array()
                .expect("matches")
                .iter()
                .map(|found| match found["detail"].as_str() {
                    Some(detail) => format!("{}({detail})", found["relation"].as_str().unwrap()),
                    None => found["relation"].as_str().unwrap().to_string(),
                })
                .collect();
            format!(
                "{} {}: {}",
                result["kind"].as_str().unwrap(),
                result["title"].as_str().unwrap(),
                matches.join(", ")
            )
        })
        .collect()
}

#[laravel::test]
async fn a_name_finds_documents_with_their_workflows_and_folders_once_each(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member(&tenant, "Ahmed Ali", "ahmed@acme.test").await?;
    let jane = member(&tenant, "Jane Hassan", "jane@acme.test").await?;
    let contract = document_of(&tenant, &owner, "Lease contract.pdf").await?;
    workflow_on(&contract, &owner, &jane, "Contract sign-off").await?;
    folder_holding(&contract, &owner, "Contracts").await?;

    assert_eq!(
        found(search(&app, &tenant, &owner, "contract")).await,
        [
            "document Lease contract.pdf: name",
            "workflow Contract sign-off: document(Lease contract.pdf), name",
            "folder Contracts: folder(Lease contract.pdf), name",
        ]
    );

    // IDs find the thing itself.
    assert_eq!(
        found(search(&app, &tenant, &owner, &contract.id.to_string())).await[0],
        "document Lease contract.pdf: id"
    );

    Ok(())
}

#[laravel::test]
async fn a_name_is_found_by_its_words_in_any_order(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member(&tenant, "Ahmed Ali", "ahmed@acme.test").await?;
    let jane = member(&tenant, "Jane Hassan", "jane@acme.test").await?;
    let pack = document_of(&tenant, &owner, "Optical Fibers Study Pack.pdf").await?;
    workflow_on(&pack, &owner, &jane, "Study pack approval").await?;
    folder_holding(&pack, &owner, "Optical study files").await?;
    document_of(&tenant, &owner, "Optical bench notes.pdf").await?;

    assert_eq!(
        found(search(&app, &tenant, &owner, "  study   OPTICAL ")).await,
        [
            "document Optical Fibers Study Pack.pdf: name",
            "workflow Study pack approval: document(Optical Fibers Study Pack.pdf)",
            "folder Optical study files: folder(Optical Fibers Study Pack.pdf), name",
        ]
    );
    // Every word must appear: "bench" rules out the study pack, and nothing holds "optical lease".
    assert_eq!(
        found(search(&app, &tenant, &owner, "bench optical")).await,
        ["document Optical bench notes.pdf: name"]
    );
    assert!(found(search(&app, &tenant, &owner, "optical lease")).await.is_empty());

    Ok(())
}

#[laravel::test]
async fn an_email_finds_what_that_person_signs_started_uploaded_and_owns(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member(&tenant, "Ahmed Ali", "ahmed@acme.test").await?;
    let jane = member(&tenant, "Jane Hassan", "jane@acme.test").await?;
    let contract = document_of(&tenant, &owner, "Lease.pdf").await?;
    let workflow = workflow_on(&contract, &owner, &jane, "Lease sign-off").await?;

    assert_eq!(
        found(search(&app, &tenant, &owner, "jane@")).await,
        ["workflow Lease sign-off: signatory(Jane Hassan)"]
    );
    assert_eq!(
        found(search(&app, &tenant, &owner, "ahmed@acme")).await,
        [
            "document Lease.pdf: uploaded_by(Ahmed Ali)",
            "workflow Lease sign-off: started_by(Ahmed Ali)",
        ]
    );
    assert_eq!(
        found(search(&app, &tenant, &jane, &workflow.id.to_string())).await,
        ["workflow Lease sign-off: id"]
    );

    Ok(())
}

#[laravel::test]
async fn search_finds_only_what_the_user_may_open_in_their_organization(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member(&tenant, "Ahmed Ali", "ahmed@acme.test").await?;
    let jane = member(&tenant, "Jane Hassan", "jane@acme.test").await?;
    let outsider = member(&tenant, "Sara Musa", "sara@acme.test").await?;
    let contract = document_of(&tenant, &owner, "Payroll.pdf").await?;
    workflow_on(&contract, &owner, &jane, "Payroll sign-off").await?;
    folder_holding(&contract, &owner, "Payroll").await?;

    // Not involved, and the folder is the owner's own.
    assert!(found(search(&app, &tenant, &outsider, "payroll")).await.is_empty());
    assert!(found(search(&app, &tenant, &outsider, "jane@")).await.is_empty());

    // Another organization's member with the same email finds nothing here.
    let other = Tenant::factory().create().await?;
    let stranger = member(&other, "Other", "other@else.test").await?;
    document_of(&other, &stranger, "Payroll.pdf").await?;
    assert_eq!(found(search(&app, &tenant, &owner, "payroll")).await.len(), 3);
    assert!(found(search(&app, &tenant, &owner, "other@else")).await.is_empty());

    // Too short to search.
    assert!(found(search(&app, &tenant, &owner, "p")).await.is_empty());

    Ok(())
}
