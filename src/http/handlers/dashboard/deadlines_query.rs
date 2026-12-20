use std::collections::HashMap;

use laravel::auth::Authenticated;
use laravel::db::{self, sqlx::types::uuid};
use laravel::http::{Json, Query, StatusCode};
use laravel::time::{ToSpan, civil};
use laravel_openapi::schemars;
use route_macros::get;
use serde::Serialize;

use crate::http::handlers::signatures::signatures_page::{SignatureTab, participations};
use crate::models::{
    DocumentWorkflow, DocumentWorkflowLevel, DocumentWorkflowParticipant, DocumentWorkflowReminder, ParticipantStatus,
    Tenant, User, WorkflowLevelStatus, WorkflowStatus,
};
use crate::tenancy::current_tenant_id;

/// Deadlines per page: the calendar loads a month's pages one after another.
const PER_PAGE: u64 = 100;

#[laravel::query]
#[derive(schemars::JsonSchema)]
pub struct DeadlinesQuery {
    /// Any day of the month to show, as `YYYY-MM-DD`; the month runs in the user's timezone.
    #[schemars(with = "String")]
    pub month: civil::Date,
    /// The page, from 1, which the paginator reads; the calendar asks for each until `last_page`.
    pub page: Option<u64>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct SignatureDeadline {
    pub id: uuid::Uuid,
    pub workflow_id: uuid::Uuid,
    pub workflow_name: String,
    /// Who still has to decide.
    pub signatory_name: String,
    /// Whether it's the user's own signature, rather than one they're waiting on.
    pub yours: bool,
    pub deadline_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct DeadlinesResponse {
    pub deadlines: Vec<SignatureDeadline>,
    pub current_page: u64,
    pub last_page: u64,
}

/// The deadlines in a month of the signatures still to be given that the user waits on or owes,
/// soonest first, a page at a time (`page`).
#[get(path = "/dashboard/deadlines", group = Web, query = DeadlinesQuery, responses(StatusCode::OK))]
pub async fn handler(
    user: Authenticated<User>,
    Query(params): Query<DeadlinesQuery>,
) -> laravel::Result<Json<DeadlinesResponse>> {
    let tenant_id = current_tenant_id().ok_or_else(|| laravel::abort(StatusCode::INTERNAL_SERVER_ERROR))?;
    let tenant = Tenant::find(tenant_id).await?;
    let timezone = user.reads_times_in(tenant.as_ref());

    let first = params.month.first_of_month();
    let start = first.in_tz(&timezone)?.timestamp();
    let end = first.checked_add(1.month())?.in_tz(&timezone)?.timestamp();

    let yours = participations(SignatureTab::Waiting, tenant_id, user.id)
        .await?
        .pluck(DocumentWorkflowParticipant::id)
        .await?;
    let paginator = pending_reminders(tenant_id, &user)
        .await?
        .filter(DocumentWorkflowReminder::deadline_at.ge(start) & DocumentWorkflowReminder::deadline_at.lt(end))
        .with((
            DocumentWorkflowReminder::document_workflow,
            DocumentWorkflowReminder::document_workflow_participant,
        ))
        .order_by(DocumentWorkflowReminder::deadline_at.asc())
        .order_by(DocumentWorkflowReminder::id.asc())
        .paginate(PER_PAGE)
        .await?;
    let (current_page, last_page) = (paginator.current_page(), paginator.last_page());
    let reminders = paginator.into_items();

    let signatory_ids: Vec<uuid::Uuid> = reminders
        .iter()
        .map(|reminder| reminder.document_workflow_participant.user_id)
        .collect();
    let names: HashMap<uuid::Uuid, String> = User::query()
        .filter(User::id.is_in(&signatory_ids))
        .get()
        .await?
        .into_iter()
        .map(|signatory| (signatory.id, signatory.name))
        .collect();

    let deadlines = reminders
        .iter()
        .map(|reminder| {
            let participant = &reminder.document_workflow_participant;
            SignatureDeadline {
                id: reminder.id,
                workflow_id: reminder.document_workflow_id,
                workflow_name: reminder.document_workflow.name.clone(),
                signatory_name: names.get(&participant.user_id).cloned().unwrap_or_default(),
                yours: yours.contains(&participant.id),
                deadline_at: reminder.deadline_at.to_string(),
            }
        })
        .collect();

    Ok(Json(DeadlinesResponse {
        deadlines,
        current_page,
        last_page,
    }))
}

/// The reminders, still standing, of the signatures the user owes and of the signatories still to
/// decide in the active level of workflows the user started.
pub async fn pending_reminders(
    tenant_id: uuid::Uuid,
    user: &User,
) -> laravel::Result<db::Builder<DocumentWorkflowReminder>> {
    let started = DocumentWorkflow::scoped(tenant_id)
        .filter(
            DocumentWorkflow::created_by_user_id.eq(user.id)
                & DocumentWorkflow::status.eq(WorkflowStatus::Pending)
                & DocumentWorkflow::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflow::id)
        .await?;
    let active_levels = DocumentWorkflowLevel::scoped(tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.is_in(&started)
                & DocumentWorkflowLevel::status.eq(WorkflowLevelStatus::Active)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowLevel::id)
        .await?;
    let mut participant_ids = DocumentWorkflowParticipant::scoped(tenant_id)
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&active_levels)
                & DocumentWorkflowParticipant::status.eq(ParticipantStatus::Pending)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .pluck(DocumentWorkflowParticipant::id)
        .await?;
    participant_ids.extend(
        participations(SignatureTab::Waiting, tenant_id, user.id)
            .await?
            .pluck(DocumentWorkflowParticipant::id)
            .await?,
    );

    Ok(DocumentWorkflowReminder::scoped(tenant_id).filter(
        DocumentWorkflowReminder::document_workflow_participant_id.is_in(&participant_ids)
            & DocumentWorkflowReminder::cancelled_at.is_null(),
    ))
}
