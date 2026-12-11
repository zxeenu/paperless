use laravel::auth::{Authenticated, Authorizable};
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::inertia::{HttpResponse, Inertia};
use laravel::model::Relation as _;
use laravel::routing::Bound;
use laravel::validation::{ValidRequest, Validate};
use route_macros::delete;
use serde::Deserialize;

use crate::events::workflows::WorkflowChanged;
use crate::http::handlers::workflow_signatories;
use crate::http::middleware::forbid_impersonation::forbid_impersonation;
use crate::messages::Message;
use crate::models::{
    DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowPolicy, Role, TenantUser, User, UserPolicy,
};
use crate::tenancy::current_tenant_id;

#[laravel::input]
#[validate(authenticated)]
#[derive(schemars::JsonSchema)]
pub struct RemoveMemberRequest {
    /// Who signs in their place in running workflows they still have to sign. Workflows left out
    /// keep waiting on them until someone changes their signatories.
    #[serde(default)]
    #[validate(max_items(100))]
    pub replacements: Vec<SignatoryReplacement>,
}

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
pub struct SignatoryReplacement {
    /// Their place in the workflow, from `GET /users/{user}/pending-signatures`.
    pub participant_id: uuid::Uuid,
    /// The member who signs instead.
    pub user_id: uuid::Uuid,
}

/// Removes someone from the organization, first putting the chosen members in their place in
/// running workflows they still have to sign (which needs `DocumentWorkflowPolicy::change_signatories`).
/// Their roles and direct grants here are deactivated, not deleted, so they come back switched off
/// if the person is added again. Their account, and any other organizations they belong to, are
/// left alone.
#[delete(
    path = "/users/{user}/membership",
    group = Web,
    body = RemoveMemberRequest,
    responses(StatusCode::FOUND, StatusCode::FORBIDDEN, StatusCode::NOT_FOUND, StatusCode::CONFLICT, StatusCode::UNPROCESSABLE_ENTITY),
    middleware(forbid_impersonation)
)]
pub async fn handler(
    viewer: Authenticated<User>,
    inertia: Inertia,
    Bound(user): Bound<User>,
    request: ValidRequest<RemoveMemberRequest>,
) -> laravel::Result<HttpResponse> {
    viewer.authorize(UserPolicy::manage, ()).await?;

    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    if !TenantUser::is_member(tenant_id, user.id).await? {
        laravel::abort!(StatusCode::NOT_FOUND);
    }
    if user.id == viewer.id {
        laravel::abort!(StatusCode::CONFLICT, "You can't remove yourself from the organization.");
    }
    if user.is_platform_admin() {
        laravel::abort!(
            StatusCode::CONFLICT,
            "Platform admins can only be removed on the platform."
        );
    }
    // Before any replacement, so a refusal here changes nothing.
    Role::ensure_not_last_protected_holder(tenant_id, user.id).await?;

    let reason = format!("{} was removed from the organization.", user.name);
    for replacement in &request.replacements {
        let participant = DocumentWorkflowParticipant::query()
            .filter(
                DocumentWorkflowParticipant::id.eq(replacement.participant_id)
                    & DocumentWorkflowParticipant::tenant_id.eq(tenant_id)
                    & DocumentWorkflowParticipant::user_id.eq(user.id)
                    & DocumentWorkflowParticipant::deleted_at.is_null(),
            )
            .with(DocumentWorkflowParticipant::document_workflow_level.with(DocumentWorkflowLevel::document_workflow))
            .first()
            .await?
            .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
        let workflow = &*participant.document_workflow_level.document_workflow;

        viewer
            .authorize(DocumentWorkflowPolicy::change_signatories, workflow)
            .await?;
        workflow_signatories::replace(
            workflow.id,
            &viewer,
            participant.id,
            replacement.user_id,
            reason.clone(),
        )
        .await?;
    }

    TenantUser::remove(tenant_id, user.id, viewer.id).await?;
    WorkflowChanged::announce_for_signatory(tenant_id, user.id).await;

    let waiting = DocumentWorkflowParticipant::awaiting(tenant_id, user.id).await?.len();
    let message = match waiting {
        0 => format!("{} was removed from the organization.", user.name),
        1 => format!(
            "{} was removed from the organization. A running workflow still waits on them: change its signatories from its approvals page.",
            user.name
        ),
        n => format!(
            "{} was removed from the organization. {n} running workflows still wait on them: change their signatories from each one's approvals page.",
            user.name
        ),
    };

    Ok(inertia.flash("message", Message::info(message)).back())
}
