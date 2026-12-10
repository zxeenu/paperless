# Paperless — Roadmap

Open work only. What's already built, and how it works, is in [`docs/features.md`](docs/features.md). The workflow design (schema, lifecycle, eligibility) is in [`docs/workflow-design.md`](docs/workflow-design.md), and the plan for running workflow actions as jobs with live updates is in [`docs/workflow-actions.md`](docs/workflow-actions.md). "Design §N" refers to sections of the workflow design.

When an item is finished, delete it here and describe it in `docs/features.md` (the `updating-roadmap` skill has the steps).

## Next up

- [ ] **Changing signatories mid-flow.** Remove a participant from a running workflow by soft removal, and re-add them with a fresh `pending` participation, without rewriting earlier decisions (design §5, §13.10–11).
    - [ ] Partial unique index on `(document_workflow_level_id, user_id) WHERE deleted_at IS NULL`, replacing physical deletion with soft deletion.
    - [ ] Rules: a running level keeps at least one active participant; removal never changes a completed decision or silently advances a level; decide what happens to a removed participant's boxes.
    - [ ] Lock the workflow row first, as decisions and recalls do, and re-evaluate the level's progress in the same transaction.
    - [ ] Audit entries and a notification for removal and re-addition.
    - [ ] Add removal/re-addition races to `laravel dev:workflow-races`.
- [ ] **Cancel a running workflow.** `WorkflowAction::Cancel` and the `cancelled` status exist, but nothing cancels yet: a route, who may cancel, an audit entry and a notification to signatories (design §9).
- [ ] **Audit every workflow action.** Draft edits (`PUT /workflows/{id}`) and box placement (`PUT /workflows/{id}/fields`) write no audit entry; cancellation and participant changes will need one when they land.

## Workflows

- [ ] Workflow comments (design §7): owners and eligible participants, separate from rejection reasons, with a notification type.
- [ ] Text boxes record what a signatory typed. They're placed but stay empty: needs a separate model for completed field values, keeping placements as definitions (design §13.6, §15).
- [ ] Document deactivation (tenant) and deletion (platform), including what happens to an ongoing workflow (design §2).
- [ ] Named guards for active level and active participant membership (`ensure_can_approve` and the like), used by decisions and participant changes (design §16).
- [ ] Notification types for level activated (to the creator), cancellation, participant removal and comments.
- [ ] Decide whether drafts expire, and how long they're kept (design §13.8).

## Data integrity

- [ ] `CHECK` constraints: `max_level > 0`, `current_level` between 1 and `max_level`, `level > 0`, `page > 0`, field coordinates in range (design §3, §4, §6).

## Access control

- [ ] Rename a document through a policy: `documents/rename_action.rs` is the last handler checking `Document::is_uploaded_by` directly.
- [ ] Department-head access to workflows and documents: define who counts as a department head, then widen the policies (`src/models/document_workflow.rs` notes where).
- [ ] Route-level tenant scoping for workflow children (levels, participants, fields) through their parent workflow.
- [ ] Let people see who else a shared folder is shared with (only the owner sees it now).

## Organizations and platform

- [ ] Bulk user upload from a CSV.
- [ ] `tenant_configs`: per-organization limits and plan, such as seats, subscription, and documents uploaded per term.

## Async workflow actions

The full design is in [`docs/workflow-actions.md`](docs/workflow-actions.md). Signed copies already have a durable pending marker, failure marker, retry and idempotency; the rest applies to every action.

- [ ] Shared domain function with an `ActionContext` (including `source`) for each workflow action; jobs as thin adapters.
- [ ] Typed error split: terminal domain errors vs retryable infrastructure errors, read by each job's retry policy.
- [ ] Redis processing key: set at acceptance, cleared in job middleware, TTL as a safety net; exposed in page props and list queries.
- [ ] A private workflow channel with pending, finished and failed events, sent after commit and after clearing Redis. (The existing `users.{id}` and `tenants.{id}.documents` channels are already private and authorized.)
- [ ] Event versioning and client-side rejection of stale events.
- [ ] Client pending-entry store (`sessionStorage`) whose expiry triggers a refetch; refetch on socket reconnect.
- [ ] Client-generated action ID echoed in events, optionally used as the idempotency key, with a friendly "already applied" for replays.
- [ ] Tests: sync failure leaves no state or audit row, retry only on transient errors, duplicate dispatch, lost-event recovery by refetch, cross-tenant channel and key isolation.

## Deployment and operations

- [ ] Document shared-service deployment (shared app and database, tenant hostnames, optional IP allowlists) separately from dedicated per-customer instances.
- [ ] Backup and restore, migration, retention, support and security-update policy for hosted and dedicated deployments.

## Someday

- [ ] SMS as a notification channel, once there's a reason (the framework's `log` SMS sender works the same way).
- [ ] Workflow templates, more field types, document versioning and supersession, advanced recall rules (design §14).
