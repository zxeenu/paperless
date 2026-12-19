use laravel::auth::{Auth, Authorizable};
use laravel::db::{self, sqlx::types::uuid};
use laravel::http::Json;
use laravel::http::StatusCode;
use laravel::model::create;
use laravel::routing::Bound;
use laravel::validation::ValidRequest;
use route_macros::post;
use serde::Serialize;

use super::draft::{SaveWorkflowRequest, ensure_signatories_are_members, snapshot};
use crate::http::middleware::{EnsureTenantOwnership, LockModel};
use crate::models::{
    Document, DocumentPolicy, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, RecallPolicy, User, UserAlias, WorkflowStatus, WorkflowType,
};

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct CreateWorkflowResponse {
    pub id: uuid::Uuid,
}

/// Creates a draft electronic signature workflow with its levels and signatories.
#[post(
    path = "/documents/{document}/workflows",
    group = Web,
    body = SaveWorkflowRequest,
    responses(StatusCode::OK),
    middleware(EnsureTenantOwnership::<Document>::new()),
    middleware(LockModel::<Document>::new())
)]
pub async fn handler(
    auth: Auth<User>,
    Bound(document): Bound<Document>,
    request: ValidRequest<SaveWorkflowRequest>,
) -> laravel::Result<Json<CreateWorkflowResponse>> {
    let Some(user) = auth.user().await? else {
        laravel::abort!(StatusCode::UNAUTHORIZED);
    };

    document.ensure_is_document()?;

    user.authorize(DocumentPolicy::start_workflow, &document).await?;
    laravel::abort_if(document.upload_ended.is_none(), StatusCode::CONFLICT)?;
    // The signed copy's audit trail names whoever created the workflow.
    UserAlias::ensure_named_for_audit_trail(user.id, document.tenant_id).await?;
    ensure_signatories_are_members(document.tenant_id, &request.levels).await?;

    let workflow = create(&document, &user, &request).await?;

    Ok(Json(CreateWorkflowResponse { id: workflow.id }))
}

pub(crate) async fn create(
    document: &Document,
    user: &User,
    request: &SaveWorkflowRequest,
) -> laravel::Result<DocumentWorkflow> {
    laravel::abort_if(has_blocking_workflow(document).await?, StatusCode::CONFLICT)?;

    // The request lock already stops two creates for one document; the unique index catches
    // whatever gets past it.
    match create_draft(document, user, request).await {
        Err(error) if db::is_unique_violation(&error) => laravel::abort!(StatusCode::CONFLICT),
        result => result,
    }
}

async fn has_blocking_workflow(document: &Document) -> laravel::Result<bool> {
    DocumentWorkflow::scoped(document.tenant_id)
        .filter(
            DocumentWorkflow::original_document_id.eq(document.id)
                & DocumentWorkflow::status.is_in(WorkflowStatus::BLOCKS_NEW_WORKFLOW)
                & DocumentWorkflow::deleted_at.is_null(),
        )
        .exists()
        .await
}

async fn create_draft(
    document: &Document,
    user: &User,
    request: &SaveWorkflowRequest,
) -> laravel::Result<DocumentWorkflow> {
    db::transaction(async |_| {
        let workflow = create!(DocumentWorkflow {
            original_document_id: document.id,
            tenant_id: document.tenant_id,
            created_by_user_id: user.id,
            name: request.name.trim().to_string(),
            r#type: WorkflowType::ElectronicSignature,
            status: WorkflowStatus::Draft,
            max_level: request.levels.len() as i16,
            recall_policy: RecallPolicy::Owner,
        })
        .await?;

        for (index, level) in request.levels.iter().enumerate() {
            let workflow_level = create!(DocumentWorkflowLevel {
                document_workflow_id: workflow.id,
                tenant_id: workflow.tenant_id,
                level: index as i16 + 1,
                name: Some(level.name.trim().to_string()),
            })
            .await?;

            for user_id in &level.user_ids {
                create!(DocumentWorkflowParticipant {
                    document_workflow_level_id: workflow_level.id,
                    tenant_id: workflow.tenant_id,
                    user_id: *user_id,
                })
                .await?;
            }
        }

        DocumentWorkflowAuditLog::record(
            &workflow,
            user,
            "workflow.created",
            Some(serde_json::json!({
                "name": workflow.name,
                "level_signatories": snapshot(workflow.tenant_id, workflow.id).await?,
            })),
        )
        .await?;

        Ok(workflow)
    })
    .await
}
