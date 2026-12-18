// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    AuditActorType, Document, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowComment,
    DocumentWorkflowField, DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowRecall, RecallStatus,
    Tenant, TenantUser, User, UserSignatureDocument, WorkflowLevelStatus, WorkflowStatus,
};
use laravel::numeric::Decimal;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_workflow_tree_can_be_built_from_factories(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    let workflow = DocumentWorkflow::factory()
        .started()
        .has(
            DocumentWorkflow::levels,
            DocumentWorkflowLevel::factory().has(
                DocumentWorkflowLevel::participants,
                DocumentWorkflowParticipant::factory().count(2).has(
                    DocumentWorkflowParticipant::fields,
                    DocumentWorkflowField::factory().count(3),
                ),
            ),
        )
        .has(DocumentWorkflow::comments, DocumentWorkflowComment::factory().count(2))
        .has(DocumentWorkflow::recalls, DocumentWorkflowRecall::factory())
        .has(
            DocumentWorkflow::audit_logs,
            DocumentWorkflowAuditLog::factory().system(),
        )
        .recycle(&tenant)
        .create()
        .await?;

    assert_eq!(workflow.status, WorkflowStatus::Pending);
    assert_eq!(workflow.levels.len(), 1);
    assert_eq!(workflow.levels[0].status, WorkflowLevelStatus::Pending);
    assert_eq!(workflow.levels[0].participants.len(), 2);
    assert_eq!(workflow.levels[0].participants[0].fields.len(), 3);
    assert_eq!(workflow.comments.len(), 2);
    assert_eq!(workflow.recalls[0].status, RecallStatus::Pending);
    assert_eq!(workflow.audit_logs[0].actor_type, AuditActorType::System);

    let document = Document::find(workflow.original_document_id)
        .await?
        .expect("document should exist");
    assert_eq!(document.tenant_id, tenant.id);
    assert_eq!(Tenant::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn workflow_relationships_eager_load(_app: Application) -> laravel::Result<()> {
    let level = DocumentWorkflowLevel::factory()
        .has(
            DocumentWorkflowLevel::participants,
            DocumentWorkflowParticipant::factory(),
        )
        .create()
        .await?;

    let workflow = DocumentWorkflow::query()
        .with((
            DocumentWorkflow::original_document,
            DocumentWorkflow::created_by_user,
            DocumentWorkflow::signed_document,
            DocumentWorkflow::levels,
        ))
        .find_or_fail(level.document_workflow_id)
        .await?;

    assert_eq!(workflow.original_document.id, workflow.original_document_id);
    assert_eq!(workflow.created_by_user.id, workflow.created_by_user_id);
    assert!(workflow.signed_document.is_none());
    assert_eq!(workflow.levels[0].id, level.id);

    let participant = DocumentWorkflowParticipant::query()
        .with((
            DocumentWorkflowParticipant::document_workflow_level,
            DocumentWorkflowParticipant::user,
        ))
        .first()
        .await?
        .expect("participant should exist");

    assert_eq!(participant.document_workflow_level.id, level.id);
    assert_eq!(participant.user.id, participant.user_id);

    Ok(())
}

#[laravel::test]
async fn field_positions_fit_on_the_page(_app: Application) -> laravel::Result<()> {
    let one = Decimal::from(1);

    for field in DocumentWorkflowField::factory().count(10).create().await? {
        let field = DocumentWorkflowField::find(field.id)
            .await?
            .expect("field should exist");

        assert!(field.x.clone() + field.width.clone() <= one);
        assert!(field.y.clone() + field.height.clone() <= one);
        assert_eq!(field.scale, "1.00".parse::<Decimal>().unwrap());
        assert!(field.required);
    }

    Ok(())
}

#[laravel::test]
async fn audit_log_metadata_round_trips(_app: Application) -> laravel::Result<()> {
    let log = DocumentWorkflowAuditLog::factory()
        .state(|log, _| log.metadata(Some(serde_json::json!({ "levels": 1 }))))
        .create()
        .await?;

    let log = DocumentWorkflowAuditLog::find(log.id)
        .await?
        .expect("audit log should exist");

    assert_eq!(log.actor_type, AuditActorType::User);
    assert!(log.user_id.is_some());
    assert_eq!(log.metadata, Some(serde_json::json!({ "levels": 1 })));

    Ok(())
}

#[laravel::test]
async fn a_user_signature_document_belongs_to_its_user(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let signature = UserSignatureDocument::factory()
        .for_(UserSignatureDocument::user, &user)
        .create()
        .await?;

    assert_eq!(signature.user_id, user.id);
    assert_eq!(User::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn documents_for_a_tenant_do_not_create_another_tenant(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    Document::factory().for_tenant(tenant.id).create().await?;

    assert_eq!(Tenant::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn tenants_users_and_documents_list_their_related_records(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = User::factory().create().await?;
    let signer = User::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(owner.id)
        .create()
        .await?;
    UserSignatureDocument::factory()
        .for_(UserSignatureDocument::user, &signer)
        .recycle(&tenant)
        .create()
        .await?;

    let workflow = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::created_by_user, &owner)
        .has(
            DocumentWorkflow::levels,
            DocumentWorkflowLevel::factory().has(
                DocumentWorkflowLevel::participants,
                DocumentWorkflowParticipant::factory().for_(DocumentWorkflowParticipant::user, &signer),
            ),
        )
        .has(
            DocumentWorkflow::comments,
            DocumentWorkflowComment::factory().for_(DocumentWorkflowComment::user, &signer),
        )
        .has(
            DocumentWorkflow::recalls,
            DocumentWorkflowRecall::factory().for_(DocumentWorkflowRecall::requested_by_user, &owner),
        )
        .recycle(&tenant)
        .create()
        .await?;

    let signed = Document::factory().for_tenant(tenant.id).create().await?;
    workflow.versioned_update().signed_document_id(Some(signed.id)).await?;

    let tenant = Tenant::query()
        .with((Tenant::memberships, Tenant::documents, Tenant::workflows))
        .find_or_fail(tenant.id)
        .await?;

    assert_eq!(tenant.memberships.len(), 1);
    assert_eq!(tenant.documents.len(), 3);
    assert_eq!(tenant.workflows[0].id, workflow.id);

    let owner = User::query()
        .with((User::memberships, User::created_workflows, User::requested_recalls))
        .find_or_fail(owner.id)
        .await?;

    assert_eq!(owner.memberships[0].tenant_id, tenant.id);
    assert_eq!(owner.created_workflows[0].id, workflow.id);
    assert_eq!(owner.requested_recalls.len(), 1);

    let signer = User::query()
        .with((
            User::signature_documents,
            User::workflow_participations,
            User::workflow_comments,
            User::uploaded_documents,
        ))
        .find_or_fail(signer.id)
        .await?;

    assert_eq!(signer.signature_documents.len(), 1);
    assert_eq!(signer.workflow_participations.len(), 1);
    assert_eq!(signer.workflow_comments.len(), 1);
    assert!(signer.uploaded_documents.is_empty());

    let original = Document::query()
        .with((Document::tenant, Document::workflows, Document::signed_workflow))
        .find_or_fail(workflow.original_document_id)
        .await?;

    assert_eq!(original.tenant.id, tenant.id);
    assert_eq!(original.workflows[0].id, workflow.id);
    assert!(original.signed_workflow.is_none());

    let signed = Document::query()
        .with((Document::workflows, Document::signed_workflow))
        .find_or_fail(signed.id)
        .await?;

    assert!(signed.workflows.is_empty());
    assert_eq!(
        signed.signed_workflow.as_ref().map(|workflow| workflow.id),
        Some(workflow.id)
    );

    Ok(())
}

#[laravel::test]
async fn workflow_rows_inherit_the_tenant_of_their_document(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let document = Document::factory().for_tenant(tenant.id).create().await?;

    let field = DocumentWorkflowField::factory()
        .for_(
            DocumentWorkflowField::document_workflow_participant,
            DocumentWorkflowParticipant::factory().for_(
                DocumentWorkflowParticipant::document_workflow_level,
                DocumentWorkflowLevel::factory().for_(
                    DocumentWorkflowLevel::document_workflow,
                    DocumentWorkflow::factory().for_(DocumentWorkflow::original_document, &document),
                ),
            ),
        )
        .create()
        .await?;

    assert_eq!(field.tenant_id, tenant.id);
    assert_eq!(
        DocumentWorkflowParticipant::find_or_fail(field.document_workflow_participant_id)
            .await?
            .tenant_id,
        tenant.id
    );
    assert_eq!(
        DocumentWorkflow::query()
            .first()
            .await?
            .expect("workflow should exist")
            .tenant_id,
        tenant.id
    );

    Ok(())
}

#[laravel::test]
async fn workflow_rows_cannot_belong_to_another_tenant_than_their_parent(_app: Application) -> laravel::Result<()> {
    let other_tenant = Tenant::factory().create().await?;
    let workflow = DocumentWorkflow::factory().create().await?;
    let document = Document::factory().create().await?;

    let workflow_for_other_tenant = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &document)
        .state(move |workflow, _| workflow.tenant_id(other_tenant.id))
        .create()
        .await;
    assert_foreign_key_violation(workflow_for_other_tenant);

    let comment_for_other_tenant = DocumentWorkflowComment::factory()
        .for_(DocumentWorkflowComment::document_workflow, &workflow)
        .state(move |comment, _| comment.tenant_id(other_tenant.id))
        .create()
        .await;
    assert_foreign_key_violation(comment_for_other_tenant);

    let signature_for_other_tenant = UserSignatureDocument::factory()
        .for_(UserSignatureDocument::document, &document)
        .state(move |signature, _| signature.tenant_id(other_tenant.id))
        .create()
        .await;
    assert_foreign_key_violation(signature_for_other_tenant);

    Ok(())
}

#[laravel::test]
async fn stale_workflow_updates_are_rejected(_app: Application) -> laravel::Result<()> {
    let workflow = DocumentWorkflow::factory().create().await?;

    assert_eq!(workflow.version, 1);
    assert_eq!(workflow.versioned_update().name("First").await?, 1);
    assert_eq!(workflow.versioned_update().name("Stale").await?, 0);

    let reloaded = DocumentWorkflow::find_or_fail(workflow.id).await?;

    assert_eq!(reloaded.name, "First");
    assert_eq!(reloaded.version, 2);

    Ok(())
}

fn assert_foreign_key_violation<T>(result: laravel::Result<T>) {
    let Err(error) = result else {
        panic!("expected the insert to be rejected");
    };

    assert!(
        error.to_string().to_lowercase().contains("foreign key"),
        "expected a foreign key violation, got: {error}"
    );
}

#[laravel::test]
async fn a_workflow_has_at_most_one_active_level(_app: Application) -> laravel::Result<()> {
    let workflow = DocumentWorkflow::factory()
        .started()
        .state(|workflow, _| workflow.max_level(2i16))
        .create()
        .await?;
    let level = |number: i16| {
        DocumentWorkflowLevel::factory()
            .for_(DocumentWorkflowLevel::document_workflow, &workflow)
            .level(number)
    };

    level(1).active().create().await?;
    level(2).create().await?;

    let error = level(3).active().create().await.expect_err("a second active level");
    assert!(laravel::db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn the_database_refuses_impossible_levels_and_positions(_app: Application) -> laravel::Result<()> {
    let refused = |result: laravel::Result<_>| {
        let error = result.map(|_: ()| ()).expect_err("a value the database should refuse");
        assert!(laravel::db::is_check_violation(&error), "{error}");
    };

    refused(
        DocumentWorkflow::factory()
            .state(|workflow, _| workflow.max_level(0i16))
            .create()
            .await
            .map(drop),
    );
    refused(
        DocumentWorkflow::factory()
            .started()
            .state(|workflow, _| workflow.current_level(Some(2i16)))
            .create()
            .await
            .map(drop),
    );
    refused(DocumentWorkflowLevel::factory().level(0).create().await.map(drop));
    refused(DocumentWorkflowField::factory().on_page(0).create().await.map(drop));
    refused(
        DocumentWorkflowField::factory()
            .state(|field, _| field.x("1.5".parse::<Decimal>().unwrap()))
            .create()
            .await
            .map(drop),
    );

    Ok(())
}
