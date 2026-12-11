use app::events::workflows::WorkflowChanged;
use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant, ParticipantStatus, Tenant,
    TenantUser, User,
};
use laravel::broadcast;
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

async fn workflow_named(
    tenant: &Tenant,
    creator: &User,
    name: &'static str,
    filename: &'static str,
) -> laravel::Result<DocumentWorkflow> {
    let document = Document::factory()
        .for_tenant(tenant.id)
        .state(move |document, _| document.original_filename(filename))
        .create()
        .await?;

    DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, creator)
        .state(move |workflow, _| workflow.name(name))
        .create()
        .await
}

#[laravel::test]
async fn the_list_shows_the_organizations_workflows_with_their_progress(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(
            DocumentWorkflow::original_document,
            &Document::factory().for_tenant(tenant.id).create().await?,
        )
        .for_(DocumentWorkflow::created_by_user, &user)
        .state(|workflow, _| workflow.name("Lease approval").max_level(2i16))
        .create()
        .await?;

    let first = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .state(|level, _| level.name(Some("Legal review".to_string())))
        .create()
        .await?;
    DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .level(2)
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &first)
        .state(|participant, _| participant.status(ParticipantStatus::Approved))
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &first)
        .create()
        .await?;

    // Another organization's workflow stays out of the list.
    DocumentWorkflow::factory().create().await?;

    app.get("/workflows")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Workflows/Index")
        .has_count("workflows", 1)
        .equals("workflows.0.name", "Lease approval")
        .equals("workflows.0.type", "electronic_signature")
        .equals("workflows.0.status", "pending")
        .equals("workflows.0.current_level", 1)
        .equals("workflows.0.current_level_name", "Legal review")
        .equals("workflows.0.level_count", 2_u64)
        .equals("workflows.0.signatory_count", 2_u64)
        .equals("workflows.0.approved_count", 1_u64)
        .equals("status_counts.pending", 1_u64)
        .equals("total", 1_u64);

    Ok(())
}

#[laravel::test]
async fn the_list_can_be_filtered_by_status_and_searched(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    workflow_named(&tenant, &user, "Purchase approval", "purchase.pdf").await?;
    workflow_named(&tenant, &user, "Onboarding", "lease-renewal.pdf").await?;
    let started = DocumentWorkflow::factory()
        .started()
        .for_(
            DocumentWorkflow::original_document,
            &Document::factory().for_tenant(tenant.id).create().await?,
        )
        .for_(DocumentWorkflow::created_by_user, &user)
        .create()
        .await?;

    let list = |query: &'static str| {
        app.get(format!("/workflows{query}"))
            .header("Host", &tenant.domain)
            .acting_as(&user)
    };

    list("?status=pending")
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("workflows", 1)
        .equals("workflows.0.id", started.id.to_string())
        .equals("status_counts.draft", 2_u64)
        .equals("status_counts.pending", 1_u64);

    list("?search=purchase")
        .await
        .assert_inertia()
        .has_count("workflows", 1)
        .equals("workflows.0.name", "Purchase approval");

    list("?search=lease")
        .await
        .assert_inertia()
        .has_count("workflows", 1)
        .equals("workflows.0.document.original_filename", "lease-renewal.pdf");

    // A pasted workflow or document ID finds that workflow.
    for id in [started.id, started.original_document_id] {
        app.get(format!("/workflows?search={id}"))
            .header("Host", &tenant.domain)
            .acting_as(&user)
            .await
            .assert_inertia()
            .has_count("workflows", 1)
            .equals("workflows.0.id", started.id.to_string());
    }

    // An unknown status is ignored rather than rejected.
    list("?status=bogus").await.assert_inertia().has_count("workflows", 3);

    Ok(())
}

#[laravel::test]
async fn the_list_shows_only_workflows_the_user_started_or_takes_part_in(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;

    workflow_named(&tenant, &user, "Mine", "mine.pdf").await?;
    workflow_named(&tenant, &colleague, "Not mine", "theirs.pdf").await?;

    // The user signs in a later level of a colleague's workflow.
    let signing = workflow_named(&tenant, &colleague, "Signing", "signing.pdf").await?;
    DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &signing)
        .create()
        .await?;
    let later = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &signing)
        .level(2)
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &later)
        .for_(DocumentWorkflowParticipant::user, &user)
        .create()
        .await?;

    app.get("/workflows")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("workflows", 2)
        .equals("total", 2_u64)
        .equals("status_counts.draft", 2_u64);

    app.get("/workflows?search=theirs")
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("workflows", 0);

    Ok(())
}

#[laravel::test]
async fn a_row_refreshes_on_its_own_and_changes_are_announced(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let workflow = workflow_named(&tenant, &user, "Lease approval", "lease.pdf").await?;

    let row = |by: &User| {
        app.get(format!("/workflows/{}/list-item", workflow.id))
            .header("Host", &tenant.domain)
            .header("Accept", "application/json")
            .acting_as(by)
    };
    row(&user)
        .await
        .assert_ok()
        .assert_json_path_where("name", |name: String| name == "Lease approval")
        .assert_json_path_where("can", |can: serde_json::Value| can["update"] == true);
    row(&colleague).await.assert_forbidden();

    app.delete(format!("/workflows/{}", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_redirect();

    broadcasts.assert_broadcasted_where::<WorkflowChanged>(|event| {
        event.channels == [format!("presence-tenants.{}.workflows", tenant.id)]
            && event.payload["workflow_id"] == workflow.id.to_string()
            && event.payload.get("tenant_id").is_none()
    });
    row(&user).await.assert_not_found();

    Ok(())
}
