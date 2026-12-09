use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowComment, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, ParticipantStatus, Tenant, TenantUser, User, WorkflowLevelStatus,
};
use laravel::testing::prelude::*;

async fn member_of(tenant: &Tenant, name: &str) -> laravel::Result<User> {
    let name = name.to_string();
    let user = User::factory()
        .state(move |user, _| user.name(name.clone()))
        .create()
        .await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

#[laravel::test]
async fn properties_show_a_workflows_levels_signatories_and_counts(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let creator = member_of(&tenant, "Ada").await?;
    let grace = member_of(&tenant, "Grace").await?;
    let bystander = member_of(&tenant, "Linus").await?;

    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(creator.id)
        .create()
        .await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &creator)
        .state(|workflow, _| workflow.name("Q3 contract"))
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .state(|level, _| {
            level
                .status(WorkflowLevelStatus::Active)
                .name(Some("Legal review".to_string()))
        })
        .create()
        .await?;
    let signatory = DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, &grace)
        .state(|participant, _| {
            participant
                .status(ParticipantStatus::Approved)
                .decision_at(Some(laravel::now()))
        })
        .create()
        .await?;
    DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &signatory)
        .count(2)
        .create()
        .await?;
    DocumentWorkflowComment::factory()
        .for_(DocumentWorkflowComment::document_workflow, &workflow)
        .for_(DocumentWorkflowComment::user, &grace)
        .create()
        .await?;

    let path = format!("/workflows/{}/properties", workflow.id);
    let response = app
        .get(&path)
        .header("Host", &tenant.domain)
        .acting_as(&creator)
        .await
        .assert_ok()
        .json();

    assert_eq!(response["name"], "Q3 contract");
    assert_eq!(response["status"], "pending");
    assert_eq!(response["created_by_name"], "Ada");
    assert_eq!(response["document"]["original_filename"], document.original_filename);
    assert_eq!(response["document"]["can_download"], true);
    assert_eq!(response["levels"][0]["name"], "Legal review");
    assert_eq!(response["levels"][0]["approvers"][0]["name"], "Grace");
    assert_eq!(response["levels"][0]["approvers"][0]["status"], "approved");
    assert_eq!(response["levels"][0]["approvers"][0]["box_count"], 2);
    assert_eq!(response["box_count"], 2);
    assert_eq!(response["comment_count"], 1);
    assert_eq!(response["recall_count"], 0);

    app.get(&path)
        .header("Host", &tenant.domain)
        .acting_as(&bystander)
        .await
        .assert_forbidden();

    Ok(())
}
