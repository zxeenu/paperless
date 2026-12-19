# Workflow Design

The design for Paperless's document workflows: schema, lifecycle, eligibility and the rules the implementation must keep. The migrations in `database/migrations/` are the source of truth where they differ; "Schema as built" lists the deliberate differences. Open work is tracked in [`TODO.md`](../TODO.md); how async actions, processing state and live updates should work is in [`workflow-actions.md`](workflow-actions.md).

## 1. Overview

Paperless will support generic document workflows, with `electronic_signature` as the first workflow type. A document can have multiple workflow executions over its lifetime, but only **one ongoing workflow at a time**. Workflow history must be preserved. Rejected, recalled, and cancelled workflows do not prevent a new workflow; an approved workflow permanently prevents another workflow from starting against the same document.

### Database structure

```text
tenants
  └── documents
        ├── document_workflows                (original_document_id, signed_document_id, tenant_id)
        │     ├── document_workflow_levels
        │     │     └── document_workflow_participants
        │     │            └── document_workflow_fields
        │     ├── document_workflow_comments
        │     ├── document_workflow_recalls
        │     └── document_workflow_audit_logs
        ├── deactivated_at
        └── deleted_at

users
  ├── tenant_users
  ├── user_signature_documents
  └── workflow participation/comments/recalls/audit actor references
```

### Schema as built

Treat migrations in `database/migrations/` as the source of truth. Deliberate differences from this design include:

- User foreign keys end in `_user_id`; `document_workflows.document_id` is `original_document_id`.
- Every document and workflow table carries `tenant_id` (`document_workflows`, levels, participants, fields, comments, recalls, audit logs, `user_signature_documents`). Each references its parent by `(parent_id, tenant_id)` → `(id, tenant_id)`, so the database rejects a row whose tenant differs from its parent's. Model `creating` hooks copy `tenant_id` from the parent when it isn't set.
- Signed output uses `signed_document_id` / `signed_document_sha256` and `original_document_sha256`.
- Recall restoration uses `previous_workflow_status` / `previous_current_level`; recall tracking uses `recalled_at` / `recalled_by_user_id`.
- Soft deletion columns exist on workflows, levels, participants, fields, and comments; workflows also have deactivation columns.
- Fields have `scale DECIMAL(5,2)`, default `1.00`.
- `user_signature_documents` stores reusable signature images; participants reference the chosen document and its hash.
- Audit logs are append-only (`created_at` only), with `actor_type`, `action`, optional polymorphic subject, and JSON metadata. The app's database user may only add and read them (`db:grants`), and they have no foreign keys, keeping ids and names as they were.

Use UUID primary/foreign keys and timezone-aware timestamps (`TIMESTAMPTZ`) consistently with the project schema.

### Decisions

- **A level only finishes with approvals.** The last signatory a level waits on can't be removed, only replaced by someone else (`409` otherwise), and nobody adds themselves to a running workflow. Earlier, removing them completed the level as if they'd approved, so one holder of `workflows.ongoing.change_signatories` could add themselves, remove everyone still waiting and approve: a workflow signed through by one person. Removal never touches a decision already made (`workflow_signatories/`).
- **A removed signatory's boxes are deleted, and someone added gets new ones.** Boxes are placement definitions, not completed values, so nothing signed is lost; a running workflow's placement page changes only the boxes of signatories added after it started.
- **Only the people a signed copy is about must have names in its audit-trail languages.** A workflow keeps the audit-trail languages it was created with, and its creator, the organization and each signatory must have names in them (checked at creating, starting and deciding). Anyone else in the history, such as whoever cancelled it, changed its signatories or acted as someone else, isn't checked: without a name in the trail's language they appear under their English name. Requiring them too would be a small change if it's ever wanted.
- **Reminders come half-way through a level's time to sign,** counted from when the level activated, or from when a signatory was added to it. They wait while a recall is pending and go out if it's refused. A level's time to sign is fixed once the workflow starts, and changing the organization's limit only affects levels saved after.
- **Users may belong to several organizations.** Memberships live in `tenant_users`; platform admins add one person to many organizations, and password resets open on the user's first organization's domain. There is no unique constraint on `tenant_users.user_id`.

## 2. Existing Table Changes

### `documents`

Add `deactivated_at TIMESTAMPTZ NULL` and `deleted_at TIMESTAMPTZ NULL`.

- Tenant users with the right permission may deactivate documents; normal tenant listings exclude them. Tenant administrators may be allowed to restore them.
- Deactivation does not erase workflow history.
- Platform administrators alone may delete; platform-deleted documents are excluded from normal queries and cannot be restored by tenant users.
- Preserve audit/workflow history according to retention policy. Physical deletion, if ever required, is a separate retention operation.
- Normal tenant queries exclude rows where either timestamp is set:

```sql
WHERE documents.deactivated_at IS NULL
  AND documents.deleted_at IS NULL
```

Platform screens may explicitly include inactive documents. Ongoing workflows must be recalled/cancelled before tenant deactivation; platform deletion must explicitly handle active workflows.

## 3. `document_workflows`

One row represents one execution of a workflow against a document.

| Column                     | Type        | Nullable | Description                                                                      |
| -------------------------- | ----------- | -------- | -------------------------------------------------------------------------------- |
| `id`                       | UUID        | No       | Primary key                                                                      |
| `document_id`              | UUID        | No       | FK to `documents.id` (implemented as `original_document_id`)                     |
| `created_by`               | UUID        | No       | FK to `users.id`; workflow owner/initiator (implemented as `created_by_user_id`) |
| `type`                     | VARCHAR     | No       | e.g. `electronic_signature`                                                      |
| `status`                   | VARCHAR     | No       | Workflow status                                                                  |
| `max_level`                | SMALLINT    | No       | Configured approval level count                                                  |
| `current_level`            | SMALLINT    | Yes      | Active level                                                                     |
| `recall_policy`            | VARCHAR     | No       | `owner`, `permission`, or `approval`                                             |
| `started_at`               | TIMESTAMPTZ | Yes      | Start time                                                                       |
| `completed_at`             | TIMESTAMPTZ | Yes      | Terminal-state time                                                              |
| `created_at`, `updated_at` | TIMESTAMPTZ | No       | Timestamps                                                                       |

Statuses: `draft`, `pending`, `recall_pending`, `approved`, `rejected`, `recalled`, `cancelled`.

Constraints/indexes:

- `max_level > 0`.
- `current_level IS NULL OR current_level BETWEEN 1 AND max_level`.
- Index `(document_id, status)` and `(created_by, status)`.
- Only one ongoing workflow per document. Suggested PostgreSQL partial unique index:

```sql
CREATE UNIQUE INDEX document_workflows_one_active_per_document
ON document_workflows (document_id)
WHERE status IN ('draft', 'pending', 'recall_pending');
```

As built, the index (`document_workflows_one_ongoing_per_document`) also covers `approved` and ignores discarded drafts (`deleted_at IS NULL`), so the database itself refuses a new workflow on an approved document. Retaining `max_level` provides a snapshot of configured levels.

Recall policies: `owner` permits direct owner recall; `permission` requires the relevant permission; `approval` requires an eligible approver.

## 4. `document_workflow_levels`

Sequential approval stages. Fields include `id`, `document_workflow_id`, positive `level`, optional `name`, `status`, activation/completion timestamps, and created/updated timestamps. Level status is `pending`, `active`, `approved`, or `skipped`.

Constraints: unique `(document_workflow_id, level)`, `level > 0`, and index `(document_workflow_id, status)`.

- Levels execute sequentially.
- All active participants in a level must approve before progression.
- Any active participant rejection rejects the workflow and skips subsequent levels.
- Preserve prior approvals.
- Participant removal must not progress a level unless all remaining active participants have approved; enforce the rule atomically.

## 5. `document_workflow_participants`

A participant belongs to one workflow level. A user in multiple levels has a separate participation per level. Fields include `id`, `document_workflow_level_id`, `user_id`, `status`, `decision_at`, `rejection_reason`, `deleted_at`/`deleted_by_user_id`, and timestamps.

Constraints/indexes:

- Partial unique `(document_workflow_level_id, user_id)` for active rows, not a global unique constraint.
- Indexes `(user_id, status)`, `(document_workflow_level_id, status)`, and `(document_workflow_level_id, deleted_at)`.

```sql
CREATE UNIQUE INDEX document_workflow_participants_one_active_user
ON document_workflow_participants (document_workflow_level_id, user_id)
WHERE deleted_at IS NULL;
```

This permits removal and later re-addition while preventing duplicate active memberships.

- Multiple active participants may belong to a level; all active participants at its active level must approve before progression.
- Any active participant rejection terminates the workflow; later-level participants are skipped.
- Soft-remove participants during a flow; preserve the row and decisions.
- Re-add only when allowed; create a new participation with fresh `pending` status or safely reactivate without overwriting prior decisions. Audit the operation.
- A running level must retain at least one active participant. Reject removal/reconfiguration that leaves it empty.
- Removal must not erase or change a completed decision or silently advance a level.
- Explicitly define field-placement lifecycle for removed participants; never overwrite completed values/signature artifacts.

## 6. `document_workflow_fields`

Stores placement/configuration, not completed signature actions. Fields belong to participants and support signature, initials, date, text, and future field types. Columns include `id`, `document_workflow_participant_id`, `type`, `page`, normalized `x`, `y`, `width`, `height`, `rotation`, `required`, and timestamps.

Constraints: `page > 0`; `x,y` in `[0,1]`; `width,height` in `(0,1]`; `rotation` defaults to 0; index on participant ID. Coordinates are normalized against PDF page dimensions, independent of browser viewport. Store submitted values and artifacts separately; never overwrite placement configuration on submission.

## 7. `document_workflow_comments`

Comments belong to a workflow. Store `id`, `document_workflow_id`, `user_id`, `body`, and timestamps. Index `(document_workflow_id, created_at)` and `(user_id)`. Owners and eligible participants may comment after authorization; comments are distinct from decision/rejection reasons.

## 8. `document_workflow_recalls`

Separate recall records preserve attempts/outcomes. Store workflow ID, requester, reason, status (`pending`, `approved`, `rejected`, `cancelled`), reviewer, review time/comment, completion time, and timestamps. Index workflow/status, requester/status, and reviewer.

- Apply the workflow's recall policy.
- Pending authorization sets workflow status `recall_pending`; approval sets it to `recalled`.
- Rejected recall restores the previous active state.
- Notify owner, participants, and relevant approvers.
- Do not silently recall a completed approved workflow; reversal/supersession is a separate operation.

## 9. Workflow Lifecycle

```text
draft -> pending
           ├─ all required active participants approve -> approved
           ├─ any active participant rejects ----------> rejected
           ├─ permitted direct recall -----------------> recalled
           ├─ recall needs authorization --------------> recall_pending
           │                                               ├─ approved -> recalled
           │                                               └─ rejected -> previous active state
           └─ permitted cancellation ------------------> cancelled
```

As built, cancelling is an administrator's action (`workflows.cancel_any`), from `pending` or `recall_pending`, never on one's own workflow, whose creator recalls it instead; it closes a pending recall request as `cancelled` (see Workflows in `docs/features.md`).

Participant removal/re-addition are typed, audited configuration actions; they do not erase prior decisions or independently create a terminal workflow state. A recall does not erase earlier approvals.

## 10. Document Workflow Eligibility

| Existing workflow state              | Can start another? |
| ------------------------------------ | ------------------ |
| No previous workflow                 | Yes                |
| `draft`, `pending`, `recall_pending` | No                 |
| `approved`                           | No                 |
| `rejected`, `recalled`, `cancelled`  | Yes                |

The partial unique index enforces both rules under concurrency, since it covers `approved` as well as the ongoing states; creating a workflow answers `409` when it trips. To re-approve, create a new document version or derived document.

## 11. Document List Behaviour

Expose ongoing-workflow count per document (0 or 1) and optionally active workflow ID/status. Ongoing states: `draft`, `pending`, `recall_pending`.

```sql
SELECT documents.*, COUNT(document_workflows.id) AS ongoing_workflows_count
FROM documents
LEFT JOIN document_workflows
    ON document_workflows.document_id = documents.id
    AND document_workflows.status IN ('draft', 'pending', 'recall_pending')
WHERE documents.deactivated_at IS NULL
  AND documents.deleted_at IS NULL
GROUP BY documents.id;
```

Show an appropriate badge for no workflow, draft, pending, recall pending, approved, rejected, recalled, or cancelled. Active badges link to workflow detail; history can be shown separately.

## 12. Notifications

Send both email and in-app notifications for workflow start, level activation, participant decisions, workflow completion, recall lifecycle, cancellation, and participant removal/re-addition. Notify relevant participants and the workflow owner. Email links to Paperless; it is not the sole record of a decision.

## 13. Important Implementation Considerations

1. **Tenant isolation:** Scope workflow, document, participant, comment, and recall access to the correct tenant. Enforce in application queries and, where practical, database constraints.
2. **Authorization:** Only owners/eligible participants access a workflow; check recall policy and permissions.
3. **Audit history:** Preserve workflow executions and participant decisions; avoid destructive history updates.
4. **Signature output:** Keep original PDF immutable; store signed output separately with an integrity hash such as SHA-256.
5. **Signature meaning:** A signature image is an electronic signature representation, not automatically a cryptographic digital signature.
6. **Completed values:** Add a separate persistence model for submitted field values/signature artifacts; placement rows remain definitions.
7. **Recall rejection:** Define exact restoration of the previous active state.
8. **Draft lifecycle:** Decide expiry/retention. Drafts count as ongoing workflows.
9. **Workflow configuration:** Once started, levels, participants, and placements are immutable except through explicitly audited operations.
10. **Participant removal:** Soft-remove; retain decisions. Partial unique index applies only to active `(level, user)` membership. Re-add without rewriting historical decisions.
11. **Participant eligibility:** Lock workflow/level; re-check active membership and level status; require at least one active participant; re-evaluate progression atomically.
12. **State machine:** Use typed states/actions and named DB-backed guards. Static rules determine possible actions; guards determine actor/data eligibility. Re-check during the write transaction.
13. **Deactivation/deletion:** Define effects on ongoing workflows.
14. **Foreign keys:** Confirm `ON DELETE`; prevent accidental cascades from erasing history.
15. **Database constraints:** Validate enum values, coordinate ranges, uniqueness, and tenant ownership; application validation alone is insufficient for concurrency-sensitive rules.
16. **Concurrency:** Test simultaneous decisions, duplicate starts, participant removal/re-addition, recall, and completion races. Use row locks and database constraints together.

## 14. Future Considerations

- Additional workflow and interactive PDF field types.
- Document versioning/supersession, advanced recall rules, and workflow templates.

Already built from this list: saved signature images (`user_signature_documents`), the audit log (`document_workflow_audit_logs`), notification preferences at platform, organization and member level, and completed text boxes (`document_workflow_field_values`, see Notes).

## 15. Notes

Completed signature submissions should have their own persistence model. This keeps placement instructions intact and provides an audit trail of what each participant actually submitted. As built: what a signatory types into a text box is a `document_workflow_field_values` row, one per box, written in the approval's transaction; the signature itself stays recorded on the participant (`user_signature_document_id` and `user_signature_sha256`).

## 16. State Machine Implementation Sketch (Illustrative)

As built, the transition table is `WorkflowStatus::allowed_actions` in `src/models/document_workflow.rs`, checked with `workflow.ensure_allows(action)` beside the policy, and re-checked on the locked row inside the write transaction. The named guards are built too: `DocumentWorkflow::ensure_can_decide` (with `active_participation` to load the actor's place, and `can_decide` for the review page), `DocumentWorkflow::ensure_can_remove`, and `DocumentWorkflowLevel::ensure_can_join`, each run under the workflow's row lock; the approvals and review pages read the same checks rather than their own copies. They take loaded rows rather than locking them themselves: the workflow row lock serializes every change to its levels and participants, and conditional updates back it up.

This is a design sketch, not framework-ready code. Keep the pure transition definition separate from async database eligibility checks, and adapt transaction/query APIs to the installed Laravel for Rust version. The UI can use available actions for presentation, but every command must re-check authorization and eligibility inside its transaction.

### Typed state and action

```rust
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkflowStatus {
    Draft,
    Pending,
    RecallPending,
    Approved,
    Rejected,
    Recalled,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkflowAction {
    Start,
    Approve,
    Reject,
    RequestRecall,
    ApproveRecall,
    RejectRecall,
    Cancel,
    RemoveParticipant,
    AddParticipant,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Transition {
    pub from: WorkflowStatus,
    pub action: WorkflowAction,
    pub to: WorkflowStatus,
}

const TRANSITIONS: &[Transition] = &[
    Transition { from: WorkflowStatus::Draft, action: WorkflowAction::Start, to: WorkflowStatus::Pending },
    Transition { from: WorkflowStatus::Pending, action: WorkflowAction::Approve, to: WorkflowStatus::Pending },
    Transition { from: WorkflowStatus::Pending, action: WorkflowAction::Reject, to: WorkflowStatus::Rejected },
    Transition { from: WorkflowStatus::Pending, action: WorkflowAction::RequestRecall, to: WorkflowStatus::RecallPending },
    Transition { from: WorkflowStatus::RecallPending, action: WorkflowAction::ApproveRecall, to: WorkflowStatus::Recalled },
    Transition { from: WorkflowStatus::RecallPending, action: WorkflowAction::RejectRecall, to: WorkflowStatus::Pending },
];

fn transition_for(from: WorkflowStatus, action: WorkflowAction) -> Option<Transition> {
    TRANSITIONS.iter().copied().find(|t| t.from == from && t.action == action)
}
```

`Approve` may keep the overall workflow `Pending` while a level advances; when the final required level is complete, the domain operation produces `Approved`. Participant add/remove can be modeled as commands with state-specific guards, without pretending they always change the workflow status. The pure transition layer should reject impossible `(state, action)` pairs before querying the database.

### Database-backed eligibility and transactional execution

```rust
async fn perform_action(
    workflow_id: Uuid,
    actor: &User,
    action: WorkflowAction,
) -> Result<(), WorkflowError> {
    database::transaction(|tx| async move {
        // Illustrative only: use the framework's actual row-lock/query APIs.
        let workflow = load_workflow_for_update(tx, workflow_id).await?;
        let transition = transition_for(workflow.status, action)
            .ok_or(WorkflowError::InvalidTransition)?;

        // Guards read the authoritative DB state and actor permissions.
        ensure_actor_may_access_tenant(tx, actor, workflow.tenant_id).await?;
        ensure_action_eligible(tx, actor, &workflow, action).await?;

        // Lock and re-check the relevant level/participant rows before applying
        // an approval, rejection, recall, or participant membership change.
        apply_action_and_progress_levels(tx, actor, &workflow, transition, action).await?;
        append_audit_log(tx, actor, &workflow, action).await?;

        Ok(())
    }).await
}
```

The pseudocode highlights the intended boundary, not the exact framework API. In particular:

- Load the workflow and relevant level/participants under row locks in the same transaction.
- Check tenant scope, actor permission, current status, active participation, and action-specific business data against the locked/current rows.
- Apply participant decision and determine level/workflow progression atomically.
- Insert the audit row in the same transaction; dispatch external notifications after commit (or via an outbox) so failed transactions do not send misleading notifications.
- Treat a UI `available_actions` query as advisory; re-run all guards when executing the command.

### Database-backed guard example

```rust
async fn ensure_can_approve(
    tx: &mut Transaction<'_>,
    actor: &User,
    workflow: &DocumentWorkflow,
) -> Result<(), WorkflowError> {
    if workflow.status != WorkflowStatus::Pending {
        return Err(WorkflowError::ActionNotEligible);
    }

    let level = load_active_level_for_update(tx, workflow.id)
        .await?
        .ok_or(WorkflowError::NoActiveLevel)?;

    let participant = load_active_participant_for_update(tx, level.id, actor.id)
        .await?
        .ok_or(WorkflowError::NotAnActiveParticipant)?;

    if participant.status != ParticipantStatus::Pending {
        return Err(WorkflowError::AlreadyDecided);
    }

    Ok(())
}
```

Keep guards small and named (`ensure_can_start`, `ensure_can_approve`, `ensure_can_remove_participant`, etc.). Test both allowed and denied transitions, stale/concurrent commands, tenant mismatches, and participant removal/re-addition. Avoid putting async DB callbacks directly in a static transition table until there is a concrete need for that additional Rust complexity.
