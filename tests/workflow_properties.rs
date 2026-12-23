use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowComment, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, Tenant, User, WorkflowLevelStatus,
};
use laravel::testing::prelude::*;

#[laravel::test]
async fn properties_show_a_workflows_levels_signatories_and_counts(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let creator = User::factory().named("Ada").member_of(tenant.id).create().await?;
    let grace = User::factory().named("Grace").member_of(tenant.id).create().await?;
    let bystander = User::factory().named("Linus").member_of(tenant.id).create().await?;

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
        .approved()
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
