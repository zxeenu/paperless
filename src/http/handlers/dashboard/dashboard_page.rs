use laravel::auth::Authenticated;
use laravel::db::sqlx::types::uuid;
use laravel::{
    http::middleware::Throttle,
    inertia::{self, Page},
};
use route_macros::get;
use serde::Serialize;

use super::deadlines_query;
use crate::http::handlers::signatures::saved::{SavedSignature, saved_signature};
use crate::http::handlers::signatures::signatures_page::{
    SignatureRequest, SignatureTab, participations, signature_request, with_request_details,
};
use crate::http::handlers::workflows::workflows_page::{
    WorkflowListItem, list_items, participating_workflow_ids, with_list_details,
};
use crate::models::{
    Document, DocumentKind, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowParticipant, User,
    WorkflowStatus,
};
use crate::signing::activity_title;
use crate::signing::wording::Wording;
use crate::tenancy::CurrentTenant;

#[derive(Serialize, schemars::JsonSchema)]
pub struct DashboardPageProps {
    pub title: String,
    pub stats: DashboardStats,
    /// The oldest requests waiting for the user's signature.
    pub waiting: Vec<SignatureRequest>,
    /// Workflows the user started that are still running, most recently started first.
    pub in_progress: Vec<WorkflowListItem>,
    /// The latest steps in workflows the user started or signs in.
    pub activity: Vec<ActivityEntry>,
    pub recent_documents: Vec<RecentDocument>,
    pub saved_signature: Option<SavedSignature>,
    /// Whether any signature still to be given has a deadline, so the calendar is worth showing;
    /// it loads them a month at a time from `/dashboard/deadlines`.
    pub has_deadlines: bool,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct DashboardStats {
    pub waiting_for_you: u64,
    /// Workflows the user started that are pending or paused for a recall.
    pub in_progress: u64,
    pub drafts: u64,
    /// Workflows the user started that were approved since the start of the month.
    pub approved_this_month: u64,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct ActivityEntry {
    pub id: uuid::Uuid,
    /// Such as `participant.approved`.
    pub action: String,
    /// Who did it; `None` when the system did.
    pub actor_name: Option<String>,
    /// What happened, naming who did it, in the page's language.
    pub title: String,
    /// Who really did it, when they were impersonating `actor_name`.
    pub impersonator_name: Option<String>,
    pub workflow_id: uuid::Uuid,
    pub workflow_name: String,
    pub created_at: String,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct RecentDocument {
    pub id: uuid::Uuid,
    pub original_filename: String,
    pub uploaded_at: String,
    /// Whether the file finished uploading.
    pub uploaded: bool,
}

/// The signed-in member's home: what's waiting for their signature and the workflows they started.
#[get(path = "/dashboard",
      group = Web,
      middleware(Throttle::per_minute(60)),
      props = DashboardPageProps
)]
#[laravel::auth::page(home)]
pub async fn handler(user: Authenticated<User>, CurrentTenant(tenant): CurrentTenant) -> laravel::Result<Page> {
    let waiting = participations(SignatureTab::Waiting, tenant.id, user.id);
    let waiting_for_you = waiting.clone().count().await?;
    let has_deadlines = deadlines_query::pending_reminders(tenant.id, &user).exists().await?;
    let waiting = with_request_details(waiting)
        .order_by(DocumentWorkflowParticipant::updated_at.asc())
        .limit(5)
        .get()
        .await?
        .iter()
        .map(signature_request)
        .collect();

    let started = DocumentWorkflow::scoped(tenant.id)
        .filter(DocumentWorkflow::created_by_user_id.eq(user.id) & DocumentWorkflow::deleted_at.is_null());
    let running = started
        .clone()
        .filter(DocumentWorkflow::status.is_in([WorkflowStatus::Pending, WorkflowStatus::RecallPending]));

    let stats = DashboardStats {
        waiting_for_you,
        in_progress: running.clone().count().await?,
        drafts: started
            .clone()
            .filter(DocumentWorkflow::status.eq(WorkflowStatus::Draft))
            .count()
            .await?,
        approved_this_month: started
            .clone()
            .filter(
                DocumentWorkflow::status.eq(WorkflowStatus::Approved)
                    & DocumentWorkflow::completed_at.ge(laravel::now().first_of_month()?.start_of_day()?),
            )
            .count()
            .await?,
    };

    let running = with_list_details(running)
        .order_by(DocumentWorkflow::started_at.desc())
        .limit(5)
        .get()
        .await?;
    let in_progress = list_items(&user, &running).await?;

    let mut involved = started.pluck(DocumentWorkflow::id).await?;
    involved.extend(participating_workflow_ids(tenant.id, user.id).await?);

    let wording = Wording::current();
    let activity = DocumentWorkflowAuditLog::scoped(tenant.id)
        .filter(DocumentWorkflowAuditLog::document_workflow_id.is_in(&involved))
        .with((
            DocumentWorkflowAuditLog::user,
            DocumentWorkflowAuditLog::impersonator,
            DocumentWorkflowAuditLog::document_workflow,
        ))
        .order_by(DocumentWorkflowAuditLog::created_at.desc())
        .order_by(DocumentWorkflowAuditLog::id.desc())
        .limit(10)
        .get()
        .await?
        .iter()
        .map(|entry| ActivityEntry {
            id: entry.id,
            action: entry.action.clone(),
            actor_name: entry.actor().map(|(name, _)| name),
            title: activity_title(entry, &wording),
            impersonator_name: entry.impersonated_by().map(|(name, _)| name),
            workflow_id: entry.document_workflow_id,
            workflow_name: entry.document_workflow.name.clone(),
            created_at: entry.created_at.to_string(),
        })
        .collect();

    let recent_documents = Document::scoped(tenant.id)
        .filter(
            Document::created_by_user_id.eq(Some(user.id))
                & Document::kind.eq(DocumentKind::Document)
                & Document::deactivated_at.is_null()
                & Document::deleted_at.is_null(),
        )
        .order_by(Document::upload_started.desc())
        .limit(5)
        .get()
        .await?
        .into_iter()
        .map(|document| RecentDocument {
            id: document.id,
            uploaded_at: document.upload_started.to_string(),
            uploaded: document.upload_ended.is_some(),
            original_filename: document.original_filename,
        })
        .collect();

    Ok(inertia::render(
        "Overview",
        DashboardPageProps {
            title: "Overview".to_string(),
            stats,
            waiting,
            in_progress,
            activity,
            recent_documents,
            saved_signature: saved_signature(tenant.id, user.id).await?,
            has_deadlines,
        },
    ))
}
