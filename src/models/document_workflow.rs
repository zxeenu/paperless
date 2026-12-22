use laravel::Enum;
use laravel::auth::{Access, policy};
use laravel::db::Json;
use laravel::db::sqlx::types::uuid;
use laravel::http::StatusCode;
use laravel::model::{BelongsTo, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::permission::allow_with;
use crate::models::tenant_owned::TenantOwned;
use crate::models::{
    Document, DocumentWorkflowAuditLog, DocumentWorkflowComment, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    DocumentWorkflowRecall, DynamicTenantConfig, Folder, ParticipantStatus, PermissionName, RecallStatus, Tenant, User,
    WorkflowLevelStatus,
};
use model_macros::{tenant_owned, versioned};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowType {
    ElectronicSignature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowStatus {
    Draft,
    Pending,
    RecallPending,
    Approved,
    Rejected,
    Recalled,
    Cancelled,
}

impl WorkflowStatus {
    /// While a document has a workflow in one of these, it can't start another: an ongoing
    /// workflow blocks until it finishes, and an approved one blocks for good.
    pub const BLOCKS_NEW_WORKFLOW: [Self; 4] = [Self::Draft, Self::Pending, Self::RecallPending, Self::Approved];

    /// The state machine: what may happen to a workflow in this status. Every handler checks
    /// here through [`DocumentWorkflow::ensure_allows`], and the `can` flags sent to the browser
    /// read it too, so this is the one place the rules live.
    pub const fn allowed_actions(self) -> &'static [WorkflowAction] {
        use WorkflowAction::*;

        match self {
            Self::Draft => &[Edit, PlaceFields, Start, Discard],
            Self::Pending => &[Decide, Recall, Cancel, ChangeSignatories],
            Self::RecallPending => &[DecideRecall, Cancel],
            Self::Approved => &[MakeSignedCopy],
            Self::Rejected | Self::Recalled | Self::Cancelled => &[],
        }
    }

    pub fn allows(self, action: WorkflowAction) -> bool {
        self.allowed_actions().contains(&action)
    }

    /// The key of what fits after "This workflow is …".
    fn describe(self) -> &'static str {
        match self {
            Self::Draft => "workflows.states.draft",
            Self::Pending => "workflows.states.pending",
            Self::RecallPending => "workflows.states.recallPending",
            Self::Approved => "workflows.states.approved",
            Self::Rejected => "workflows.states.rejected",
            Self::Recalled => "workflows.states.recalled",
            Self::Cancelled => "workflows.states.cancelled",
        }
    }
}

/// Everything that can happen to a workflow. [`WorkflowStatus::allowed_actions`] says when.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowAction {
    /// Change its name, levels and signatories.
    Edit,
    /// Place the signature boxes on the document.
    PlaceFields,
    /// Send it to the first level's signatories.
    Start,
    /// A signatory in the current level approves or rejects.
    Decide,
    /// Ask to take it back while it runs.
    Recall,
    /// Accept or refuse a recall.
    DecideRecall,
    /// Stop it while it runs, as an administrator, closing any recall request.
    Cancel,
    /// Remove signatories who haven't decided, add new ones, and place the new ones' boxes, while
    /// it runs and no recall is waiting.
    ChangeSignatories,
    /// Throw away a draft that was never sent, freeing its document for another workflow.
    Discard,
    /// Make the signed copy, from the queued listener or the Retry button.
    MakeSignedCopy,
}

impl WorkflowAction {
    /// The key of what fits after "so it can't …".
    fn describe(self) -> &'static str {
        match self {
            Self::Edit => "workflows.actions.edit",
            Self::PlaceFields => "workflows.actions.placeFields",
            Self::Start => "workflows.actions.start",
            Self::Decide => "workflows.actions.decide",
            Self::Recall => "workflows.actions.recall",
            Self::DecideRecall => "workflows.actions.decideRecall",
            Self::Cancel => "workflows.actions.cancel",
            Self::ChangeSignatories => "workflows.actions.changeSignatories",
            Self::Discard => "workflows.actions.discard",
            Self::MakeSignedCopy => "workflows.actions.makeSignedCopy",
        }
    }
}

/// Who may recall a running workflow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecallPolicy {
    Owner,
    Permission,
    Approval,
}

#[tenant_owned]
#[versioned]
#[model(hooks)]
pub struct DocumentWorkflow {
    pub id: uuid::Uuid,

    pub original_document_id: uuid::Uuid,
    pub original_document_sha256: Option<String>,

    pub signed_document_id: Option<uuid::Uuid>,
    pub signed_document_sha256: Option<String>,

    pub created_by_user_id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,

    pub name: String,
    pub r#type: WorkflowType,
    pub status: WorkflowStatus,

    pub max_level: i16,
    pub current_level: Option<i16>,

    pub previous_workflow_status: Option<WorkflowStatus>,
    pub previous_current_level: Option<i16>,

    pub recall_policy: RecallPolicy,

    /// The languages its signed copy's audit trail is written in, by code, saved from the
    /// organization's setting when it was created: every name check and the trail read these.
    #[default]
    pub audit_trail_languages: Json<Vec<String>>,

    pub recalled_at: Option<Timestamp>,
    pub started_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,

    pub recalled_by_user_id: Option<uuid::Uuid>,

    /// Who stopped it as an administrator, when and why; see `workflow_cancellations`.
    pub cancelled_at: Option<Timestamp>,
    pub cancelled_by_user_id: Option<uuid::Uuid>,
    pub cancellation_reason: Option<String>,

    pub deactivated_at: Option<Timestamp>,
    pub deactivated_by_user_id: Option<uuid::Uuid>,

    pub deleted_at: Option<Timestamp>,
    pub deleted_by_user_id: Option<uuid::Uuid>,

    #[default]
    pub version: i64,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub original_document: BelongsTo<Document>,
    #[belongs_to]
    pub signed_document: BelongsTo<Option<Document>>,
    #[belongs_to]
    pub created_by_user: BelongsTo<User>,
    #[belongs_to]
    pub tenant: BelongsTo<Tenant>,
    #[belongs_to]
    pub recalled_by_user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub deactivated_by_user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub deleted_by_user: BelongsTo<Option<User>>,

    #[has_many]
    pub levels: HasMany<DocumentWorkflowLevel>,
    #[has_many]
    pub comments: HasMany<DocumentWorkflowComment>,
    #[has_many]
    pub recalls: HasMany<DocumentWorkflowRecall>,
    #[has_many]
    pub audit_logs: HasMany<DocumentWorkflowAuditLog>,
}

impl DocumentWorkflow {
    /// The workflow, re-read and locked for the rest of the transaction; `404` when it's gone.
    pub async fn lock(id: uuid::Uuid) -> laravel::Result<Self> {
        // Unscoped: the id is of a workflow the route already checked is this organization's.
        Self::unscoped()
            .filter(Self::id.eq(id))
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))
    }
}

// Who may see or act on a workflow; `DocumentWorkflowPolicy` widens these, such as through folders that show workflows.
impl DocumentWorkflow {
    /// The languages its history keeps names in: the organization's now, and always the ones its
    /// audit trail was saved with, so the trail has them even after the organization drops one.
    pub async fn name_languages(&self) -> laravel::Result<Vec<String>> {
        let mut languages = DynamicTenantConfig::extra_languages(self.tenant_id).await?;
        for code in self.audit_trail_languages.iter() {
            if !languages.contains(code) {
                languages.push(code.clone());
            }
        }
        Ok(languages)
    }

    pub fn allows(&self, action: WorkflowAction) -> bool {
        self.status.allows(action)
    }

    /// Refuses with `409` when the workflow's status doesn't allow `action`. Check it on a row
    /// locked for the rest of the transaction, so the status can't change before the write.
    pub fn ensure_allows(&self, action: WorkflowAction) -> laravel::Result<()> {
        self.ensure_exists()?;

        if !self.allows(action) {
            laravel::abort!(
                StatusCode::CONFLICT,
                crate::tr!(
                    "workflows.thisWorkflowIsSo",
                    status = crate::i18n::translate(crate::i18n::current(), self.status.describe(), &[]),
                    action = crate::i18n::translate(crate::i18n::current(), action.describe(), &[])
                )
            );
        }

        Ok(())
    }

    /// A discarded draft is soft-deleted, but routes still find it by its ID, so pages and actions
    /// check here and answer as if it were gone.
    pub fn ensure_exists(&self) -> laravel::Result<()> {
        if self.deleted_at.is_some() {
            laravel::abort!(StatusCode::NOT_FOUND, crate::tr!("workflows.thisWorkflowWasDiscarded"));
        }

        Ok(())
    }

    /// Refuses unless `participation`, a signatory's place and its level, lets them decide now: the
    /// workflow is waiting for decisions (`409`), they're in its current level (`403`), that level
    /// is active (`409`), and they haven't decided yet (`409`). Run it on a locked workflow before a
    /// decision, and through [`can_decide`](Self::can_decide) wherever the page offers one.
    pub fn ensure_can_decide(
        &self,
        participation: Option<(&DocumentWorkflowLevel, &DocumentWorkflowParticipant)>,
    ) -> laravel::Result<()> {
        self.ensure_allows(WorkflowAction::Decide)?;

        let in_current_level = participation.filter(|(level, participant)| {
            level.document_workflow_id == self.id
                && self.current_level == Some(level.level)
                && participant.document_workflow_level_id == level.id
                && participant.deleted_at.is_none()
        });
        let Some((level, participant)) = in_current_level else {
            laravel::abort!(StatusCode::FORBIDDEN, crate::tr!("workflows.youArentASignatory"));
        };
        if level.status != WorkflowLevelStatus::Active {
            laravel::abort!(StatusCode::CONFLICT, crate::tr!("workflows.thisWorkflowIsntWaiting"));
        }
        if participant.status != ParticipantStatus::Pending {
            laravel::abort!(StatusCode::CONFLICT, crate::tr!("workflows.youveAlreadyDecidedOn"));
        }

        Ok(())
    }

    /// Whether [`ensure_can_decide`](Self::ensure_can_decide) lets them decide.
    pub fn can_decide(&self, participation: Option<(&DocumentWorkflowLevel, &DocumentWorkflowParticipant)>) -> bool {
        self.ensure_can_decide(participation).is_ok()
    }

    /// `user_id`'s place in the workflow's active level, with the level, if they have one.
    pub async fn active_participation(
        &self,
        user_id: uuid::Uuid,
    ) -> laravel::Result<Option<(DocumentWorkflowLevel, DocumentWorkflowParticipant)>> {
        let Some(current_level) = self.current_level else {
            return Ok(None);
        };
        // Loaded through the workflow and checked below, so a wrong level fails loudly.
        let Some(level) = DocumentWorkflowLevel::unscoped()
            .filter(
                DocumentWorkflowLevel::document_workflow_id.eq(self.id)
                    & DocumentWorkflowLevel::level.eq(current_level)
                    & DocumentWorkflowLevel::deleted_at.is_null(),
            )
            .first()
            .await?
        else {
            return Ok(None);
        };
        level.ensure_belongs_to(self.tenant_id)?;
        // Loaded through the level and checked below, so a wrong signatory fails loudly.
        let participant = DocumentWorkflowParticipant::unscoped()
            .filter(
                DocumentWorkflowParticipant::document_workflow_level_id.eq(level.id)
                    & DocumentWorkflowParticipant::user_id.eq(user_id)
                    & DocumentWorkflowParticipant::deleted_at.is_null(),
            )
            .first()
            .await?;
        if let Some(participant) = &participant {
            participant.ensure_belongs_to(self.tenant_id)?;
        }

        Ok(participant.map(|participant| (level, participant)))
    }

    /// Refuses with `409` unless `participant` can be removed from `level`, their level: they're
    /// still to decide, it hasn't finished, and someone else in it is still to decide too. Needs
    /// their `user` loaded, to name them.
    pub async fn ensure_can_remove(
        &self,
        level: &DocumentWorkflowLevel,
        participant: &DocumentWorkflowParticipant,
    ) -> laravel::Result<()> {
        let name = &participant.user.name;
        if !participant.is_waiting_in(level) {
            laravel::abort!(
                StatusCode::CONFLICT,
                crate::tr!("workflows.alreadyDecidedSoThey", name = name)
            );
        }

        // Removing the last one waiting would finish the level without them, as if they'd
        // approved: one person could then push a workflow through alone.
        let others_waiting = DocumentWorkflowParticipant::scoped(level.tenant_id)
            .filter(
                DocumentWorkflowParticipant::document_workflow_level_id.eq(level.id)
                    & DocumentWorkflowParticipant::id.ne(participant.id)
                    & DocumentWorkflowParticipant::status.eq(ParticipantStatus::Pending)
                    & DocumentWorkflowParticipant::deleted_at.is_null(),
            )
            .exists()
            .await?;
        if !others_waiting {
            laravel::abort!(
                StatusCode::CONFLICT,
                crate::tr!("workflows.isTheLastOne", name = name, levelName = level.display_name())
            );
        }

        Ok(())
    }

    pub fn is_started_by(&self, user_id: uuid::Uuid) -> bool {
        self.created_by_user_id == user_id
    }

    /// Whether anyone ever asked for approval to recall it.
    pub async fn has_recall_requests(&self) -> laravel::Result<bool> {
        DocumentWorkflowRecall::scoped(self.tenant_id)
            .filter(
                DocumentWorkflowRecall::document_workflow_id.eq(self.id)
                    // A direct recall is approved at once, with nobody reviewing it.
                    & (DocumentWorkflowRecall::status.ne(RecallStatus::Approved)
                        | DocumentWorkflowRecall::reviewed_by_user_id.is_not_null()),
            )
            .exists()
            .await
    }

    /// Whether the user started the workflow or signs in it, at any level.
    pub async fn involves(&self, user_id: uuid::Uuid) -> laravel::Result<bool> {
        Ok(self.is_started_by(user_id) || signs_in_any(self.tenant_id, &[self.id], user_id).await?)
    }

    /// Everyone who signs in the workflow, at any level.
    pub async fn signatory_user_ids(&self) -> laravel::Result<Vec<uuid::Uuid>> {
        let level_ids = DocumentWorkflowLevel::scoped(self.tenant_id)
            .filter(
                DocumentWorkflowLevel::document_workflow_id.eq(self.id) & DocumentWorkflowLevel::deleted_at.is_null(),
            )
            .pluck(DocumentWorkflowLevel::id)
            .await?;

        DocumentWorkflowParticipant::scoped(self.tenant_id)
            .filter(
                DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                    & DocumentWorkflowParticipant::deleted_at.is_null(),
            )
            .pluck(DocumentWorkflowParticipant::user_id)
            .await
    }
}

pub struct DocumentWorkflowPolicy;

#[policy]
impl DocumentWorkflowPolicy {
    /// Seeing every workflow in the current tenant, not only ones the user started or signs in.
    pub async fn view_any(user: &User) -> laravel::Result<Access> {
        allow_with(
            user,
            PermissionName::ViewAnyWorkflow,
            "workflows.notAllowedToSeeEveryWorkflow",
        )
        .await
    }

    /// Only the creator may change a workflow, place its signature boxes, or start it.
    pub fn update(user: &User, workflow: &DocumentWorkflow) -> Access {
        if workflow.is_started_by(user.id) {
            Access::allow()
        } else {
            Access::deny(crate::tr!("workflows.onlyCreatorCanChange"))
        }
    }

    /// Discarding a draft: its creator, or anyone holding `workflows.discard_any_draft` in its
    /// tenant.
    pub async fn discard(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Access> {
        if workflow.is_started_by(user.id)
            || user
                .has_permission(workflow.tenant_id, PermissionName::DiscardAnyDraft)
                .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("workflows.onlyCreatorCanDiscard")))
    }

    /// Recalling a running workflow, or asking to: its creator.
    pub fn recall(user: &User, workflow: &DocumentWorkflow) -> Access {
        if workflow.is_started_by(user.id) {
            Access::allow()
        } else {
            Access::deny(crate::tr!("workflows.onlyCreatorCanRecall"))
        }
    }

    /// Cancelling a running workflow: anyone holding `workflows.cancel_any` in its tenant, except
    /// its creator, who recalls it instead so the organization's recall approval still applies.
    pub async fn cancel(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Access> {
        if workflow.is_started_by(user.id) {
            return Ok(Access::deny(crate::tr!("workflows.youStartedSoRecall")));
        }
        if user
            .has_permission(workflow.tenant_id, PermissionName::CancelAnyWorkflow)
            .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("workflows.notAllowedToCancel")))
    }

    /// Changing the signatories of a running workflow: anyone holding
    /// `workflows.ongoing.change_signatories` in its tenant, its creator included.
    pub async fn change_signatories(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Access> {
        if user
            .has_permission(workflow.tenant_id, PermissionName::ChangeOngoingSignatories)
            .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("workflows.notAllowedToChangeSignatories")))
    }

    /// Placing the boxes of signatories added to a running workflow: whoever may change its
    /// signatories, and its creator, who placed everyone else's, so an admin can add someone and
    /// leave the boxes to them.
    pub async fn place_new_boxes(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Access> {
        if workflow.created_by_user_id == user.id
            || user
                .has_permission(workflow.tenant_id, PermissionName::ChangeOngoingSignatories)
                .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("workflows.onlyCreatorPlacesNewBoxes")))
    }

    /// Approving or refusing a recall request: anyone holding `workflows.decide_recalls` in the
    /// workflow's tenant.
    pub async fn decide_recall(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Access> {
        if user
            .has_permission(workflow.tenant_id, PermissionName::DecideRecalls)
            .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("workflows.notAllowedToDecideRecalls")))
    }

    /// Making the signed copy of an approved workflow when it wasn't made: its creator, or anyone
    /// holding `electronic_signatures.retry` in its tenant.
    pub async fn retry_signing(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Access> {
        if workflow.is_started_by(user.id)
            || user
                .has_permission(workflow.tenant_id, PermissionName::RetrySigning)
                .await?
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("workflows.onlyCreatorRetriesSignedCopy")))
    }

    /// The creator and signatories may see a workflow's approvals; so may anyone holding
    /// `workflows.view_any` in its tenant, anyone who may decide recalls, once someone asked
    /// to recall it, and, once it has started, anyone who can see a folder its document is in
    /// that shows its documents' workflows.
    pub async fn view(user: &User, workflow: &DocumentWorkflow) -> laravel::Result<Access> {
        if workflow.involves(user.id).await?
            || user
                .has_permission(workflow.tenant_id, PermissionName::ViewAnyWorkflow)
                .await?
            || (workflow.has_recall_requests().await?
                && user
                    .has_permission(workflow.tenant_id, PermissionName::DecideRecalls)
                    .await?)
            || (workflow.status != WorkflowStatus::Draft
                && Folder::shows_workflows_of(
                    &Document::scoped(workflow.tenant_id)
                        .find_or_fail(workflow.original_document_id)
                        .await?,
                    user.id,
                )
                .await?)
        {
            return Ok(Access::allow());
        }

        Ok(Access::deny(crate::tr!("workflows.onlyInvolvedSeeApprovals")))
    }
}

/// Whether the user is a signatory in any of the workflows.
pub(crate) async fn signs_in_any(
    tenant_id: uuid::Uuid,
    workflow_ids: &[uuid::Uuid],
    user_id: uuid::Uuid,
) -> laravel::Result<bool> {
    let level_ids = DocumentWorkflowParticipant::scoped(tenant_id)
        .filter(DocumentWorkflowParticipant::user_id.eq(user_id) & DocumentWorkflowParticipant::deleted_at.is_null())
        .pluck(DocumentWorkflowParticipant::document_workflow_level_id)
        .await?;

    DocumentWorkflowLevel::scoped(tenant_id)
        .filter(
            DocumentWorkflowLevel::id.is_in(&level_ids)
                & DocumentWorkflowLevel::document_workflow_id.is_in(workflow_ids)
                & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .exists()
        .await
}

#[versioned]
impl Hooks for DocumentWorkflow {
    async fn creating(workflow: &mut Draft<Self>) -> laravel::Result<()> {
        if workflow.get(DocumentWorkflow::tenant_id).is_none()
            && let Some(&document_id) = workflow.get(DocumentWorkflow::original_document_id)
        {
            // A workflow takes its organization from its document, so this is how it learns it.
            let tenant_id = Document::unscoped().find_or_fail(document_id).await?.tenant_id;
            workflow.set(DocumentWorkflow::tenant_id, tenant_id);
        }

        Ok(())
    }
}

#[factory(DocumentWorkflow)]
pub struct DocumentWorkflowFactory;

impl DocumentWorkflowFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<DocumentWorkflow> {
        create!(DocumentWorkflow {
            original_document: Document::factory(),
            created_by_user: User::factory(),
            name: "Approval",
            r#type: WorkflowType::ElectronicSignature,
            status: WorkflowStatus::Draft,
            max_level: 1i16,
            recall_policy: RecallPolicy::Owner,
        })
    }

    pub fn started(self) -> Self {
        self.state(|workflow, _| {
            workflow
                .status(WorkflowStatus::Pending)
                .current_level(Some(1i16))
                .started_at(Some(laravel::now()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUSES: [WorkflowStatus; 7] = [
        WorkflowStatus::Draft,
        WorkflowStatus::Pending,
        WorkflowStatus::RecallPending,
        WorkflowStatus::Approved,
        WorkflowStatus::Rejected,
        WorkflowStatus::Recalled,
        WorkflowStatus::Cancelled,
    ];

    fn statuses_allowing(action: WorkflowAction) -> Vec<WorkflowStatus> {
        STATUSES.into_iter().filter(|status| status.allows(action)).collect()
    }

    #[test]
    fn only_drafts_are_changed_and_started() {
        for action in [WorkflowAction::Edit, WorkflowAction::PlaceFields, WorkflowAction::Start] {
            assert_eq!(statuses_allowing(action), [WorkflowStatus::Draft], "{action:?}");
        }
    }

    #[test]
    fn running_workflows_take_decisions_recalls_and_cancellation() {
        assert_eq!(statuses_allowing(WorkflowAction::Decide), [WorkflowStatus::Pending]);
        assert_eq!(statuses_allowing(WorkflowAction::Recall), [WorkflowStatus::Pending]);
        assert_eq!(
            statuses_allowing(WorkflowAction::DecideRecall),
            [WorkflowStatus::RecallPending]
        );
        assert_eq!(
            statuses_allowing(WorkflowAction::Cancel),
            [WorkflowStatus::Pending, WorkflowStatus::RecallPending]
        );
    }

    #[test]
    fn only_approved_workflows_get_a_signed_copy() {
        assert_eq!(
            statuses_allowing(WorkflowAction::MakeSignedCopy),
            [WorkflowStatus::Approved]
        );
    }

    #[test]
    fn finished_workflows_allow_nothing() {
        for status in [
            WorkflowStatus::Rejected,
            WorkflowStatus::Recalled,
            WorkflowStatus::Cancelled,
        ] {
            assert!(status.allowed_actions().is_empty(), "{status:?}");
        }
    }
}
