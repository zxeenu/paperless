use app::models::{
    AuditActorType, Document, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, ParticipantStatus, Tenant, TenantUser, User, WorkflowLevelStatus, WorkflowStatus,
};
use laravel::db;
use laravel::db::sqlx::types::uuid;
use laravel::model::create;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use laravel::time::ZonedDateTime;

async fn member_named(tenant: &Tenant, name: &'static str) -> laravel::Result<User> {
    let user = User::factory().state(move |user, _| user.name(name)).create().await?;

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

/// A running workflow started by `creator`, with `signer` waiting in its active level.
async fn running_workflow(
    tenant: &Tenant,
    creator: &User,
    signer: &User,
    name: &'static str,
) -> laravel::Result<DocumentWorkflow> {
    let document = document_of(tenant, creator, "contract.pdf").await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, creator)
        .state(move |workflow, _| workflow.name(name))
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .state(|level, _| {
            level
                .status(WorkflowLevelStatus::Active)
                .activated_at(Some(laravel::now()))
        })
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

async fn workflow_in(
    tenant: &Tenant,
    creator: &User,
    status: WorkflowStatus,
    completed_at: Option<ZonedDateTime>,
) -> laravel::Result<DocumentWorkflow> {
    let document = document_of(tenant, creator, "document.pdf").await?;

    DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, creator)
        .state(move |workflow, _| workflow.status(status).completed_at(completed_at.clone()))
        .create()
        .await
}

fn dashboard(app: &Application, tenant: &Tenant, user: &User) -> TestRequest {
    app.get("/dashboard").header("Host", &tenant.domain).acting_as(user)
}

#[laravel::test]
async fn the_dashboard_counts_what_needs_the_users_attention(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let me = member_named(&tenant, "Ada").await?;
    let colleague = member_named(&tenant, "Grace").await?;

    // Waiting for my signature, started by a colleague.
    running_workflow(&tenant, &colleague, &me, "Lease approval").await?;
    // Mine, waiting on the colleague.
    running_workflow(&tenant, &me, &colleague, "Purchase order").await?;

    workflow_in(&tenant, &me, WorkflowStatus::Draft, None).await?;
    workflow_in(&tenant, &me, WorkflowStatus::Approved, Some(laravel::now())).await?;
    let last_month = laravel::now().first_of_month()?.start_of_day()?.yesterday()?;
    workflow_in(&tenant, &me, WorkflowStatus::Approved, Some(last_month)).await?;

    // The colleague's own draft and in-flight work don't count for me.
    workflow_in(&tenant, &colleague, WorkflowStatus::Draft, None).await?;

    document_of(&tenant, &colleague, "not-mine.pdf").await?;

    dashboard(&app, &tenant, &me)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Overview")
        .equals("stats.waiting_for_you", 1_u64)
        .equals("stats.in_progress", 1_u64)
        .equals("stats.drafts", 1_u64)
        .equals("stats.approved_this_month", 1_u64)
        .has_count("waiting", 1)
        .equals("waiting.0.workflow.name", "Lease approval")
        .equals("waiting.0.requested_by.name", "Grace")
        .has_count("in_progress", 1)
        .equals("in_progress.0.name", "Purchase order")
        .equals("in_progress.0.signatory_count", 1_u64)
        .equals("in_progress.0.approved_count", 0_u64)
        .has_count("recent_documents", 4)
        .equals("saved_signature", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_dashboard_shows_activity_on_the_users_workflows(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let me = member_named(&tenant, "Ada").await?;
    let colleague = member_named(&tenant, "Grace").await?;
    let outsider = member_named(&tenant, "Linus").await?;

    let signing = running_workflow(&tenant, &colleague, &me, "Lease approval").await?;
    let unrelated = running_workflow(&tenant, &colleague, &outsider, "Payroll").await?;

    let log = |workflow: &DocumentWorkflow, action: &'static str, user: &User, impersonator: Option<uuid::Uuid>| {
        create!(DocumentWorkflowAuditLog {
            document_workflow_id: workflow.id,
            tenant_id: workflow.tenant_id,
            actor_type: AuditActorType::User,
            user_id: Some(user.id),
            impersonator_id: impersonator,
            action: action,
            subject_type: None::<String>,
            subject_id: None::<uuid::Uuid>,
            metadata: None::<serde_json::Value>,
        })
    };

    log(&signing, "workflow.started", &colleague, Some(outsider.id)).await?;
    log(&unrelated, "workflow.started", &colleague, None).await?;

    dashboard(&app, &tenant, &me)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("activity", 1)
        .equals("activity.0.action", "workflow.started")
        .equals("activity.0.actor_name", "Grace")
        .equals("activity.0.impersonator_name", "Linus")
        .equals("activity.0.workflow_name", "Lease approval");

    // Renaming someone doesn't rewrite what they did.
    let grace = colleague.id;
    db::query!("UPDATE users SET name = 'Grace Hopper' WHERE id = {grace}")
        .update()
        .await?;
    dashboard(&app, &tenant, &me)
        .await
        .assert_inertia()
        .equals("activity.0.actor_name", "Grace");

    Ok(())
}
