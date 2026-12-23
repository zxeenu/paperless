use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel, DocumentWorkflowParticipant, Tenant,
    User, WorkflowStatus,
};
use laravel::testing::prelude::*;

#[laravel::test]
async fn approvals_show_each_level_and_what_its_approvers_decided(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let viewer = User::factory().named("Ada").member_of(tenant.id).create().await?;
    let grace = User::factory().named("Grace").member_of(tenant.id).create().await?;
    let linus = User::factory().named("Linus").member_of(tenant.id).create().await?;
    let ken = User::factory().named("Ken").member_of(tenant.id).create().await?;

    let document = Document::factory().for_tenant(tenant.id).create().await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &viewer)
        .state(|workflow, _| workflow.name("Q3 contract").max_level(2i16))
        .create()
        .await?;

    let first = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .active()
        .state(|level, _| level.name(Some("Legal review".to_string())))
        .create()
        .await?;
    let second = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .level(2)
        .create()
        .await?;

    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &first)
        .for_(DocumentWorkflowParticipant::user, &grace)
        .approved()
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &first)
        .for_(DocumentWorkflowParticipant::user, &linus)
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &second)
        .for_(DocumentWorkflowParticipant::user, &ken)
        .create()
        .await?;

    DocumentWorkflowAuditLog::factory()
        .for_(DocumentWorkflowAuditLog::document_workflow, &workflow)
        .for_(DocumentWorkflowAuditLog::user, &viewer)
        .state(move |log, _| log.action("workflow.started").impersonator_id(Some(grace.id)))
        .create()
        .await?;

    app.get(format!("/workflows/{}/approvals", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Workflows/Approvals")
        .equals("workflow.name", "Q3 contract")
        .equals("workflow.status", "pending")
        .equals("levels.0.name", "Legal review")
        .equals("levels.0.status", "active")
        .equals("levels.0.approvers.0.name", "Grace")
        .equals("levels.0.approvers.0.status", "approved")
        .equals("levels.0.approvers.1.name", "Linus")
        .equals("levels.0.approvers.1.status", "pending")
        .equals("levels.1.name", "Level 2")
        .equals("levels.1.status", "pending")
        .equals("levels.1.approvers.0.name", "Ken")
        .equals("history.0.action", "workflow.started")
        .equals("history.0.actor_name", "Ada")
        .equals("history.0.title", "Ada started the workflow")
        .equals("history.0.impersonator_name", "Grace");

    // In Dhivehi, as the signed copy's audit trail words it, with the name kept in its own direction.
    app.get(format!("/workflows/{}/approvals", workflow.id))
        .header("Host", &tenant.domain)
        .header("Cookie", "language=dv")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("history.0.title", "\u{2068}Ada\u{2069} ވޯކްފްލޯ ފެށި");

    Ok(())
}

#[laravel::test]
async fn approvals_show_the_audit_trail_languages_the_workflow_was_saved_with(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let viewer = User::factory().named("Ada").member_of(tenant.id).create().await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(viewer.id)
        .create()
        .await?;
    let workflow = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &viewer)
        .state(|workflow, _| {
            workflow.audit_trail_languages(laravel::db::Json(vec!["en".to_string(), "dv".to_string()]))
        })
        .create()
        .await?;

    app.get(format!("/workflows/{}/approvals", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("workflow.audit_trail_languages.0.code", "en")
        .equals("workflow.audit_trail_languages.0.name", "English")
        .equals("workflow.audit_trail_languages.1.code", "dv")
        .equals("workflow.audit_trail_languages.1.name", "Dhivehi")
        .equals("workflow.audit_trail_languages.1.native_name", "ދިވެހި");

    Ok(())
}

#[laravel::test]
async fn another_organizations_approvals_are_not_found(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let viewer = User::factory().named("Ada").member_of(tenant.id).create().await?;

    let elsewhere = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(elsewhere.id).create().await?;
    let workflow = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &document)
        .create()
        .await?;

    app.get(format!("/workflows/{}/approvals", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&viewer)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn retrying_the_signed_copy_waits_a_minute_after_approval(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = User::factory().named("Ada").member_of(tenant.id).create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;
    let workflow = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &owner)
        .state(|workflow, _| {
            workflow
                .status(WorkflowStatus::Approved)
                .started_at(Some(laravel::now().minus(5.minutes())))
                .completed_at(Some(laravel::now().minus(20.seconds())))
        })
        .create()
        .await?;

    let retry_in = || async {
        app.get(format!("/workflows/{}/approvals", workflow.id))
            .header("Host", &tenant.domain)
            .acting_as(&owner)
            .await
            .assert_ok()
            .assert_inertia()
            .prop("workflow.retry_signing_in")
            .cloned()
            .unwrap_or_default()
    };

    // Counted by the server's clock, so the browser's can't shorten or stretch it.
    let left = retry_in().await.as_u64().expect("seconds left");
    assert!((39..=40).contains(&left), "{left} seconds left");

    app.travel(41.seconds());
    assert!(retry_in().await.is_null());

    Ok(())
}
