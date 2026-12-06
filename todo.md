# Paperless — Roadmap and Document Workflow Design

## 0. Progress

### Foundation

- [x] Route decorators with compile-time registration and OpenAPI generation (`crates/route-macros`).
- [x] Generated TypeScript API types (`npm run types:api`).
- [x] Domain-based tenant identification, membership enforcement, platform admin route group.
- [x] `#[tenant_owned]` + `EnsureTenantOwnership` route middleware.
- [x] `Lockable` + `LockModel` route middleware (distributed locks, `409` on contention, released even if the request is cancelled).
- [x] `#[versioned]` optimistic concurrency: generated `versioned_update()` (atomic compare-and-swap) and `updating()` hook.
- [ ] Decide whether a plain `update!` on a versioned model should be rejected, so `versioned_update()` is the only write path.
- [x] `EnsureVersion` route middleware: compares the bound model's version with the `version` field in the request body (`422` if missing, `409` if stale). Used by `PATCH /documents/{document}` (rename).
- [ ] Expose `version` in page props where records are edited (e.g. `DocumentListItem`), so forms can send it back.
- [ ] Row-level locking (`lock_for_update`) for workflow decisions once approve/reject exists.
- [x] Document upload via presigned URLs, RustFS webhook, `DocumentUploaded` broadcast.
- [x] Tenant-scoped document list with per-status workflow counts.
- [x] Light/dark theme.
- [ ] Apply `#[tenant_owned]` / `#[versioned]` to `DocumentWorkflow` (it has `tenant_id` and is edited concurrently).
- [ ] Route-level tenant scoping for workflow children, which have no `tenant_id` of their own (check through the parent workflow).
- [ ] Settings, Workflows, Signatures, and Folders pages (linked in the sidebar, not implemented).

### Workflow schema and models

- [x] Migrations for all workflow tables (sections 3–8), plus `user_signature_documents` and `document_workflow_audit_logs`.
- [x] Models, relationships, and factories for every workflow table.
- [ ] Partial unique index: one ongoing workflow per document (section 3).
- [ ] `CHECK` constraints: `max_level > 0`, `current_level` range, `level > 0`, `page > 0`, coordinate ranges (sections 3, 4, 6).
- [ ] Unique `(document_workflow_id, level)`. The migration creates a plain index.
- [ ] Partial unique `(document_workflow_level_id, user_id)` for active participants: preserve rows and use soft deletion instead of physical deletion.
- [ ] Typed enums for workflow, level, participant, recall, and field statuses/types (currently `String`).
- [ ] Model participant removal/addition fields and behavior: preserve decisions and audit history while allowing mid-flow removal and re-addition.
- [ ] Define and enforce rules for participant removal: at least one active participant must remain, pending decisions may be removed, and completed decisions remain in history.

### Workflow state machine

- [ ] Represent workflow transitions as typed states and actions, with explicit `from -> action -> to` transition definitions.
- [ ] Separate UI availability from transition eligibility: static transition rules determine valid actions, while database-backed guards determine whether an action is eligible now.
- [ ] Add named eligibility guards for database-dependent decisions, including permissions, active level, active participant membership, and workflow/document state.
- [ ] Re-check eligibility inside the write transaction, not only when rendering the UI.
- [ ] Lock the workflow, active level, and relevant participants inside the same transaction for approve, reject, recall, participant removal, and participant re-addition actions.
- [ ] Store transition metadata and actor information in the append-only audit log for every workflow action.
- [ ] Add concurrency tests for simultaneous decisions, duplicate workflow starts, participant removal/re-addition races, recall races, and workflow completion races.

### Workflow features

- [x] Signature placement UI (PDF rendering, field placement, signatory picker).
- [ ] Persist the workflow builder (currently kept in `sessionStorage`) as a `draft` workflow with levels, participants, and fields.
- [ ] `signature_placement_page` loads the real workflow and document (currently returns placeholder data).
- [ ] Start a workflow: `draft` → `pending`, activate level 1, notify participants.
- [ ] Approve / reject decisions, level progression, skipping later levels on rejection (sections 4, 5).
- [ ] Remove participants during an active flow through soft removal, preserving their existing decisions in audit history.
- [ ] Re-add removed participants with a fresh `pending` status where permitted, rather than rewriting an historical participant decision.
- [ ] Recall flows for each recall policy, including `recall_pending` and restoring the previous state (section 8).
- [ ] Workflow comments.
- [ ] Audit log entries for every workflow action.
- [ ] Email and in-app notifications (section 12).
- [ ] Workflow eligibility rules, including no new workflow after `approved` (section 10).
- [ ] Signing: completed field values, signature artifacts, signed document output with SHA-256 (sections 6, 13).
- [ ] Document deactivation (tenant) and deletion (platform), including handling of ongoing workflows (section 2).

## 1. Overview

Paperless will support generic document workflows, with `electronic_signature` as the first workflow type.

A document can have multiple workflow executions over its lifetime, but only **one ongoing workflow at a time**.

Workflow history must be preserved. Rejected, recalled, and cancelled workflows do not prevent a new workflow from being created. An approved workflow permanently prevents another workflow from being started against the same document.

### Database structure

```text
tenants
  └── documents
        |
        ├── document_workflows                (original_document_id, signed_document_id)
        │     |
        │     ├── document_workflow_levels
        │     │     |
        │     │     └── document_workflow_participants
        │     │            |
        │     │            └── document_workflow_fields
        │     |
        │     ├── document_workflow_comments
        │     ├── document_workflow_recalls
        │     └── document_workflow_audit_logs
        |
        ├── deactivated_at
        └── deleted_at

users
  ├── user_signature_documents               (user_id, document_id)
  ├── document_workflows.created_by_user_id
  ├── document_workflow_participants.user_id / user_signature_document_id
  ├── document_workflow_comments.user_id
  ├── document_workflow_recalls.requested_by_user_id / reviewed_by_user_id
  └── document_workflow_audit_logs.user_id
```

### Schema as built

The migrations follow this design with a few deliberate differences. The tables in the sections below describe intent. Treat the migrations in `database/migrations/` as the source of truth.

- **Column naming:** user foreign keys end in `_user_id` (`created_by_user_id`, `requested_by_user_id`, `reviewed_by_user_id`). `document_workflows.document_id` is `original_document_id`.
- **Tenant ownership:** `document_workflows` carries its own `tenant_id`.
- **Signed output:** `document_workflows` has `signed_document_id` / `signed_document_sha256`, plus `original_document_sha256`.
- **Recall restoration:** `previous_workflow_status` / `previous_current_level` record the state to restore when a recall is rejected (consideration 7).
- **Recall tracking:** `recalled_at` / `recalled_by_user_id` record who recalled the workflow and when.
- **Soft deletion:** `deleted_at` / `deleted_by_user_id` exist on workflows, levels, participants, fields, and comments. `deactivated_at` / `deactivated_by_user_id` exist on workflows.
- **Field scale:** `document_workflow_fields` has `scale DECIMAL(5,2)`, default `1.00`.
- **Signatures:** `user_signature_documents` stores a user's reusable signature images (section 14). Participants reference the one they signed with, along with its hash.
- **Audit log:** `document_workflow_audit_logs` is an append-only log (`created_at` only) with `actor_type`, `action`, an optional polymorphic subject, and JSON `metadata`.

Use UUIDs for primary and foreign keys, following the project's existing conventions. Use timezone-aware timestamps (`TIMESTAMPTZ`) if consistent with the rest of the database.

---

# 2. Existing Table Changes

## `documents`

Add the following columns:

| Column           | Type        | Nullable | Description                                        |
| ---------------- | ----------- | -------- | -------------------------------------------------- |
| `deactivated_at` | TIMESTAMPTZ | Yes      | When the tenant deactivated the document           |
| `deleted_at`     | TIMESTAMPTZ | Yes      | When a platform administrator deleted the document |

### Deactivation

- Tenant users with the appropriate permission can deactivate documents.
- Deactivated documents are excluded from normal tenant document listings.
- Tenant administrators may be allowed to restore deactivated documents.
- Deactivation does not erase workflow history or associated records.

### Deletion

- Reserved for platform administrators.
- Deleted documents are excluded from normal application queries.
- Tenant users cannot restore platform-deleted documents.
- Audit and workflow history should be preserved according to the platform's retention policy.
- Physical deletion, if ever required, should be a separate retention operation.

### Default document visibility

Normal tenant queries exclude documents where either timestamp is set:

```sql
WHERE documents.deactivated_at IS NULL
  AND documents.deleted_at IS NULL
```

Platform administration screens can explicitly include deactivated or deleted documents.

If a document has an ongoing workflow, it must be recalled or cancelled before tenant deactivation. Platform deletion must explicitly handle ongoing workflows rather than leaving active processes referencing inaccessible documents.

---

# 3. `document_workflows`

The main workflow execution record. Each row represents one execution of a workflow against a document.

| Column          | Type        | Nullable | Description                                |
| --------------- | ----------- | -------- | ------------------------------------------ |
| `id`            | UUID        | No       | Primary key                                |
| `document_id`   | UUID        | No       | FK to `documents.id`                       |
| `created_by`    | UUID        | No       | FK to `users.id`; workflow owner/initiator |
| `type`          | VARCHAR     | No       | Workflow type, e.g. `electronic_signature` |
| `status`        | VARCHAR     | No       | Workflow status                            |
| `max_level`     | SMALLINT    | No       | Total number of configured approval levels |
| `current_level` | SMALLINT    | Yes      | Currently active level                     |
| `recall_policy` | VARCHAR     | No       | `owner`, `permission`, or `approval`       |
| `started_at`    | TIMESTAMPTZ | Yes      | When workflow processing started           |
| `completed_at`  | TIMESTAMPTZ | Yes      | When workflow reached a terminal state     |
| `created_at`    | TIMESTAMPTZ | No       | Creation timestamp                         |
| `updated_at`    | TIMESTAMPTZ | No       | Last modification timestamp                |

### Workflow statuses

| Status           | Description                                                |
| ---------------- | ---------------------------------------------------------- |
| `draft`          | Workflow is being configured and has not been sent         |
| `pending`        | Workflow is active and awaiting participant actions        |
| `recall_pending` | Recall has been requested and requires authorization       |
| `approved`       | All required levels have been approved                     |
| `rejected`       | A participant rejected the workflow                        |
| `recalled`       | Workflow was successfully withdrawn                        |
| `cancelled`      | Workflow was cancelled through another permitted operation |

### Recall policies

| Policy       | Description                                                       |
| ------------ | ----------------------------------------------------------------- |
| `owner`      | Workflow owner can recall without additional approval             |
| `permission` | Owner can recall directly if they possess the required permission |
| `approval`   | Recall requires authorization from an eligible approver           |

### Constraints and indexes

- `max_level > 0`.
- `current_level IS NULL OR current_level BETWEEN 1 AND max_level`.
- Index on `(document_id, status)`.
- Index on `(created_by, status)`.

Only one ongoing workflow is permitted per document.

Suggested PostgreSQL partial unique index:

```sql
CREATE UNIQUE INDEX document_workflows_one_active_per_document
ON document_workflows (document_id)
WHERE status IN ('draft', 'pending', 'recall_pending');
```

The application must also prevent new workflows from being created for documents with a previously approved workflow.

`max_level` could be derived from the levels table, but retaining it provides a convenient snapshot of the configured workflow.

---

# 4. `document_workflow_levels`

Represents the sequential approval stages of a workflow.

| Column                 | Type        | Nullable | Description                                |
| ---------------------- | ----------- | -------- | ------------------------------------------ |
| `id`                   | UUID        | No       | Primary key                                |
| `document_workflow_id` | UUID        | No       | FK to `document_workflows.id`              |
| `level`                | SMALLINT    | No       | Sequence number, starting at 1             |
| `name`                 | VARCHAR     | Yes      | Optional display name                      |
| `status`               | VARCHAR     | No       | `pending`, `active`, `approved`, `skipped` |
| `activated_at`         | TIMESTAMPTZ | Yes      | When this level became active              |
| `completed_at`         | TIMESTAMPTZ | Yes      | When this level completed                  |
| `created_at`           | TIMESTAMPTZ | No       | Creation timestamp                         |
| `updated_at`           | TIMESTAMPTZ | No       | Last modification timestamp                |

### Constraints and indexes

- Unique `(document_workflow_id, level)`.
- `level > 0`.
- Index on `(document_workflow_id, status)`.

### Behaviour

- Levels execute sequentially.
- All active participants in a level must approve before the next level becomes active.
- If any active participant rejects, the workflow is immediately rejected.
- Subsequent levels are marked as `skipped`.
- Previous approvals remain recorded.
- Participant removal must not cause a level to progress unless every remaining active participant has already approved.

---

# 5. `document_workflow_participants`

Represents people involved in a workflow and their decisions.

A participant belongs to one workflow level. If the same user participates at multiple levels, they receive a separate participant record for each level.

| Column                       | Type        | Nullable | Description                                  |
| ---------------------------- | ----------- | -------- | -------------------------------------------- |
| `id`                         | UUID        | No       | Primary key                                  |
| `document_workflow_level_id` | UUID        | No       | FK to `document_workflow_levels.id`          |
| `user_id`                    | UUID        | No       | FK to `users.id`                             |
| `status`                     | VARCHAR     | No       | `pending`, `approved`, `rejected`, `skipped` |
| `decision_at`                | TIMESTAMPTZ | Yes      | When participant approved or rejected        |
| `rejection_reason`           | TEXT        | Yes      | Optional reason for rejection                |
| `created_at`                 | TIMESTAMPTZ | No       | Creation timestamp                       |
| `updated_at`                 | TIMESTAMPTZ | No       | Last modification timestamp                 |

### Constraints and indexes

- Partial unique `(document_workflow_level_id, user_id)` for active rows. Use `deleted_at IS NULL` in PostgreSQL rather than a plain global uniqueness constraint.
- Index on `(user_id, status)`.
- Index on `(document_workflow_level_id, status)`.
- Index on `(document_workflow_level_id, deleted_at)` for active participant queries.

### Behaviour

- Multiple active participants can belong to the same level.
- All active participants at the active level must approve before progression.
- Any active participant rejection terminates the workflow.
- Participants at later levels are skipped if the workflow is rejected.
- Participants may be soft removed while the workflow is running. Preserve the participant row and its decision history.
- Re-adding a soft-deleted participant is permitted when workflow rules allow it. Create or reactivate a participant with a fresh `pending` status and audit the action.
- A level must retain at least one active participant where the workflow is active. Reject the removal or reconfiguration transaction if it would leave the level empty.
- If a participant has already approved or rejected, removal must not erase or rewrite their historical decision.
- Removing a participant must not silently advance a level. Progression must be reevaluated from the remaining active participants.
- Participant fields should follow the participant lifecycle: remove or preserve field placements explicitly, but never overwrite completed field values or signature artifacts.

### Suggested partial unique index

```sql
CREATE UNIQUE INDEX document_workflow_participants_one_active_user
ON document_workflow_participants (document_workflow_level_id, user_id)
WHERE deleted_at IS NULL;
```

This index permits a participant to be removed and later re-added while preventing duplicate active memberships at the same level.

---

# 6. `document_workflow_fields`

Stores the positions and configuration of interactive fields on the PDF.

Fields belong to participants rather than levels because each participant can have multiple fields across multiple pages.

The table is generic to support signatures, initials, dates, text fields, and other future field types.

| Column                             | Type         | Nullable | Description                                   |
| ---------------------------------- | ------------ | -------- | --------------------------------------------- |
| `id`                               | UUID         | No       | Primary key                                   |
| `document_workflow_participant_id` | UUID         | No       | FK to `document_workflow_participants.id`     |
| `type`                             | VARCHAR      | No       | `signature`, `initials`, `date`, `text`, etc. |
| `page`                             | INTEGER      | No       | PDF page number, starting at 1                |
| `x`                                | DECIMAL(8,7) | No       | Normalized horizontal position (0–1)          |
| `y`                                | DECIMAL(8,7) | No       | Normalized vertical position (0–1)            |
| `width`                            | DECIMAL(8,7) | No       | Normalized width (0–1)                        |
| `height`                           | DECIMAL(8,7) | No       | Normalized height (0–1)                       |
| `rotation`                         | SMALLINT     | No       | Rotation in degrees; default 0                |
| `required`                         | BOOLEAN      | No       | Whether the field must be completed           |
| `created_at`                       | TIMESTAMPTZ  | No       | Creation timestamp                            |
| `updated_at`                       | TIMESTAMPTZ  | No       | Last modification timestamp                  |

### Constraints and indexes

- `page > 0`.
- `x >= 0 AND x <= 1`.
- `y >= 0 AND y <= 1`.
- `width > 0 AND width <= 1`.
- `height > 0 AND height <= 1`.
- `rotation` defaults to `0`.
- Index on `(document_workflow_participant_id)`.

### Coordinate system

Coordinates are normalized against the PDF page dimensions, not the rendered viewport.

This ensures that field placements remain consistent regardless of browser dimensions or PDF rendering scale.

### Important distinction

`document_workflow_fields` stores placement definitions, not completed signature actions.

Completed field values and uploaded signature artifacts should be stored separately when implementing the signing stage. The placement configuration should not be overwritten when a participant submits their signature.

---

# 7. `document_workflow_comments`

Stores discussion associated with a workflow.

Comments belong to the workflow rather than an individual participant.

| Column                 | Type        | Nullable | Description                      |
| ---------------------- | ----------- | -------- | -------------------------------- |
| `id`                   | UUID        | No       | Primary key                      |
| `document_workflow_id` | UUID        | No       | FK to `document_workflows.id`    |
| `user_id`               | UUID        | No       | FK to `users.id`; comment author |
| `body`                 | TEXT        | No       | Comment content                  |
| `created_at`           | TIMESTAMPTZ | No       | Creation timestamp               |
| `updated_at`           | TIMESTAMPTZ | No       | Last modification timestamp     |

### Constraints and indexes

- Index on `(document_workflow_id, created_at)`.
- Index on `(user_id)`.

### Behaviour

- Workflow owners and eligible participants can comment.
- Authorization must be checked before allowing a user to access or contribute to the discussion.
- Comments are separate from rejection reasons.
- A rejection reason is part of a decision; a comment is part of the workflow conversation.

---

# 8. `document_workflow_recalls`

Stores recall requests and their authorization lifecycle.

Recalls are separate records so that recall attempts and their outcomes can be preserved in workflow history.

| Column                 | Type        | Nullable | Description                                    |
| ---------------------- | ----------- | -------- | ---------------------------------------------- |
| `id`                   | UUID        | No       | Primary key                                    |
| `document_workflow_id` | UUID        | No       | FK to `document_workflows.id`                  |
| `requested_by`         | UUID        | No       | FK to `users.id`; requester                    |
| `reason`               | TEXT        | Yes      | Reason for recall                              |
| `status`               | VARCHAR     | No       | `pending`, `approved`, `rejected`, `cancelled` |
| `reviewed_by`          | UUID        | Yes      | FK to `users.id`; authorizing reviewer         |
| `reviewed_at`          | TIMESTAMPTZ | Yes      | When the request was reviewed                  |
| `review_comment`       | TEXT        | Yes      | Optional reviewer comment                      |
| `completed_at`         | TIMESTAMPTZ | Yes      | When recall was completed                      |
| `created_at`           | TIMESTAMPTZ | No       | Creation timestamp                             |
| `updated_at`           | TIMESTAMPTZ | No       | Last modification timestamp                    |

### Constraints and indexes

- Index on `(document_workflow_id, status)`.
- Index on `(requested_by, status)`.
- Index on `(reviewed_by)`.

### Recall behaviour

- Under the `owner` policy, the workflow owner can recall directly.
- Under the `permission` policy, the owner can recall directly if they have the required permission.
- Under the `approval` policy, an eligible approver must approve the recall request.
- A recall awaiting authorization changes the workflow status to `recall_pending`.
- An approved recall changes the workflow status to `recalled`.
- A rejected recall returns the workflow to its previous active state.
- Notify the owner, participants, and relevant approvers of recall events.

A completed (`approved`) workflow must not be silently recalled. Reversing or superseding an already approved document should be a separate business operation.

---

# 9. Workflow Lifecycle

```text
draft
  |
  v
pending
  |
  ├── All active participants in all levels approve ──> approved
  |
  ├── Any active participant rejects ────────────────> rejected
  |
  ├── Owner recalls directly ───────────────────────> recalled
  |
  ├── Recall requires approval ─────────────────────> recall_pending
  |                                                |
  |                              ┌─────────────────┴──────────────┐
  |                              v                                v
  |                          recalled                    Previous active state
  |                                                   (if recall rejected)
  |
  └── Permitted cancellation ───────────────────────> cancelled
```

Participant removal and re-addition are configuration operations that must occur through typed, audited transitions. They do not erase previous decisions or move the workflow to a terminal state by themselves.

Previous participant decisions must remain in the audit history. A recall does not erase approvals that occurred before the recall.

---

# 10. Document Workflow Eligibility

A document can have multiple historical workflows, but only one ongoing workflow.

| Existing workflow state | Can start another workflow? |
| ----------------------- | --------------------------- |
| No previous workflow    | Yes                         |
| `draft`                 | No                          |
| `pending`               | No                          |
| `recall_pending`        | No                          |
| `approved`              | No                          |
| `rejected`              | Yes                         |
| `recalled`              | Yes                         |
| `cancelled`             | Yes                         |

The database partial unique index enforces the one-ongoing-workflow rule under concurrent requests.

The application must enforce the additional restriction on approved documents.

An approved document should not be sent through another workflow as though it were new. If another approval process is needed, create a new document version or a derived document and start a workflow against that.

---

# 11. Document List Behaviour

The document list should expose the count of ongoing workflows for each document.

Since the database guarantees at most one ongoing workflow per document, the count will be either `0` or `1`.

### Ongoing workflow statuses

- `draft`
- `pending`
- `recall_pending`

### Example query

```sql
SELECT
    documents.*,
    COUNT(document_workflows.id) AS ongoing_workflows_count
FROM documents
LEFT JOIN document_workflows
    ON document_workflows.document_id = documents.id
    AND document_workflows.status IN (
        'draft',
        'pending',
        'recall_pending'
    )
WHERE documents.deactivated_at IS NULL
  AND documents.deleted_at IS NULL
GROUP BY documents.id;
```

The query can also retrieve the active workflow ID and status so the UI can link directly to the workflow.

### Suggested badges

| Workflow state   | Suggested indicator                       |
| ---------------- | ----------------------------------------- |
| No workflow      | No badge                                  |
| `draft`          | Draft                                     |
| `pending`        | In progress, with workflow/signature icon |
| `recall_pending` | Recall pending                            |
| `approved`       | Approved                                  |
| `rejected`       | Rejected                                  |
| `recalled`       | Recalled                                  |
| `cancelled`      | Cancelled                                 |

The active workflow badge should link to its details. Historical workflow status can be displayed separately where useful.

---

# 12. Notifications

Notifications should be sent through both email and in-app notifications.

| Event                              | Suggested recipients                     |
| ---------------------------------- | ---------------------------------------- |
| Workflow started                   | Assigned participants                    |
| Participant's level becomes active | Participants in that level               |
| Participant approves               | Workflow owner                           |
| Participant rejects                | Workflow owner and relevant participants |
| Workflow approved                  | Workflow owner and all participants      |
| Recall requested                   | Eligible recall approvers                |
| Recall approved/completed          | Workflow owner and all participants      |
| Recall rejected                    | Workflow owner                           |
| Workflow cancelled                 | Workflow owner and all participants      |
| Participant removed/re-added       | Removed or re-added participant, owner   |

Emails should link back to the workflow in Paperless. Email should not be the only place where a notification or decision is recorded.

---

# 13. Important Implementation Considerations

1. **Tenant isolation:** Scope workflow, document, participant, comment, and recall access to the correct tenant. Enforce this in application queries and, where practical, database constraints.

2. **Authorization:** Only the workflow owner or eligible participants should access a workflow. Recall approval must be checked against the applicable policy and permissions.

3. **Audit history:** Preserve workflow executions and participant decisions. Avoid destructive updates to historical records.

4. **Signature output:** Keep the original PDF immutable. Store generated/signed output separately and retain an appropriate hash, such as SHA-256, for integrity verification.

5. **Signature meaning:** An uploaded signature image is an electronic signature representation, not automatically a cryptographic digital signature.

6. **Completed field values:** Add a separate table for submitted field values and signature artifacts when implementing the signing stage. `document_workflow_fields` stores only placement definitions.

7. **Recall rejection:** Define the exact transition back to the previous active workflow state after a recall request is rejected.

8. **Draft lifecycle:** Decide whether drafts expire or can remain indefinitely. A draft counts as an ongoing workflow for the one-workflow-per-document restriction.

9. **Workflow configuration:** Once a workflow starts, its levels, participants, and field placements should be treated as immutable, or changed only through explicitly audited operations.

10. **Participant removal:** Use soft deletion for mid-flow participant removal. Keep historical participant and decision rows intact. Use a partial unique index so only active `(level, user)` combinations are unique. Re-addition should create or reactivate a participant without rewriting previous decisions.

11. **Participant eligibility:** Removal and re-addition are eligibility-sensitive database operations. Lock the workflow and level, re-check active membership and level status, require at least one active participant, and re-evaluate level progression atomically.

12. **State machine design:** Use explicit typed states/actions and named database-backed guards. Static transition tables determine which actions exist; guards determine whether they are allowed for the current actor and database state. Re-check guards during every write transaction.

13. **Deactivation and deletion:** Define what happens to ongoing workflows before a document is deactivated or platform-deleted.

14. **Foreign-key behaviour:** Confirm `ON DELETE` behaviour for all foreign keys. Historical workflow and audit records should not disappear through accidental cascading deletes.

15. **Database constraints:** Validate enum values, coordinate ranges, unique constraints, and tenant ownership. Application-level validation alone is insufficient for concurrency-sensitive rules.

16. **Concurrency:** Test simultaneous participant decisions, duplicate workflow starts, participant removal/re-addition races, recall races, and workflow completion races. Row-level locks and database unique constraints should be used together.

---

## 14. Future Considerations

These are not required for the initial implementation, but the schema leaves room for them:

- Additional workflow types beyond electronic signatures.
- Additional interactive PDF field types.
- ~~Signature and initials images stored in user profiles.~~ Schema added as `user_signature_documents`.
- Completed signature field values and uploaded artifacts.
- Document versioning and supersession.
- More advanced recall authorization rules.
- Workflow templates and reusable approval configurations.
- ~~More detailed audit events for every workflow action.~~ Schema added as `document_workflow_audit_logs`; writing events is still to do.
- Configurable notification preferences.

## 15. Notes

The schema above describes the workflow configuration and decisions, but completed signature submissions should eventually have their own persistence model. That keeps the original placement instructions intact and gives you a proper audit trail of what each participant actually submitted.
