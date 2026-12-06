# Workflow Actions as Jobs

## Goal

Represent workflow actions as job-style application use cases that can be invoked in two ways:

- `dispatch_sync().await` for HTTP handlers and immediate command execution
- Normal queue dispatch for deferred or retryable execution

The HTTP handler and queue worker should invoke the same job implementation and middleware pipeline.

```text
HTTP handler
  -> WorkflowActionJob
  -> queue middleware
  -> domain transaction
  -> audit log
  -> response or domain error

Queue worker
  -> WorkflowActionJob
  -> queue middleware
  -> domain transaction
  -> audit log
  -> retry/success/failure
```

## Example

```rust
let result = ApproveWorkflow {
    tenant_id,
    actor_id,
    workflow_id,
    participant_id,
    idempotency_key,
}
.dispatch_sync()
.await?;
```

```rust
pub struct ApproveWorkflow {
    pub tenant_id: Uuid,
    pub actor_id: Uuid,
    pub workflow_id: Uuid,
    pub participant_id: Uuid,
    pub idempotency_key: Uuid,
}

impl ApproveWorkflow {
    pub async fn handle(&self) -> laravel::Result<WorkflowOutcome> {
        // Illustrative: use Laravel for Rust's actual transaction,
        // row-lock, model, and middleware APIs.
        database::transaction(|tx| async move {
            let workflow = load_workflow_for_update(
                tx,
                self.tenant_id,
                self.workflow_id,
            )
            .await?;

            ensure_workflow_is_pending(&workflow)?;
            ensure_tenant_matches(self.tenant_id, &workflow)?;

            let level = load_active_level_for_update(
                tx,
                workflow.id,
            )
            .await?
            .ok_or(WorkflowError::NoActiveLevel)?;

            let participant = load_active_participant_for_update(
                tx,
                level.id,
                self.participant_id,
                self.actor_id,
            )
            .await?
            .ok_or(WorkflowError::NotAnActiveParticipant)?;

            ensure_participant_is_pending(&participant)?;

            apply_approval(
                tx,
                &workflow,
                &level,
                &participant,
            )
            .await?;

            progress_workflow_if_complete(
                tx,
                &workflow,
                &level,
            )
            .await?;

            append_audit_log(
                tx,
                self.tenant_id,
                self.actor_id,
                &workflow,
                "workflow.participant.approved",
                json!({
                    "workflow_id": workflow.id,
                    "level_id": level.id,
                    "participant_id": participant.id,
                    "idempotency_key": self.idempotency_key,
                }),
            )
            .await?;

            Ok(WorkflowOutcome::Progressed)
        })
        .await
    }
}
```

## HTTP adapter

Keep route handlers thin:

```rust
#[post(
    path = "/workflows/{workflow}/approve",
    group = Web,
    body = ApproveWorkflowRequest,
)]
pub async fn handler(
    Bound(workflow): Bound<DocumentWorkflow>,
    Valid(input): Valid<ApproveWorkflowRequest>,
    actor: AuthenticatedUser,
) -> laravel::Result<Json<WorkflowOutcomeResponse>> {
    let outcome = ApproveWorkflow {
        tenant_id: workflow.tenant_id,
        actor_id: actor.id,
        workflow_id: workflow.id,
        participant_id: input.participant_id,
        idempotency_key: Uuid::new_v4(),
    }
    .dispatch_sync()
    .await?;

    Ok(Json(outcome.into()))
}
```

Route middleware may provide early feedback, but the job is the authoritative execution boundary. It must re-check tenant scope and eligibility because requests and queued executions have different lifetimes and synchronous dispatch must still enforce the same rules as queued dispatch.

## Available actions

- `StartWorkflow`
- `ApproveWorkflow`
- `RejectWorkflow`
- `RequestWorkflowRecall`
- `ApproveWorkflowRecall`
- `RejectWorkflowRecall`
- `CancelWorkflow`
- `RemoveWorkflowParticipant`
- `AddWorkflowParticipant`
- `GenerateSignedDocument`
- `SendWorkflowNotifications`

Feature-specific jobs should remain close to their workflow slice rather than becoming a large generic workflow job system.

## Job middleware

Use the existing queue/job middleware path for both sync and async dispatch. Candidate middleware includes:

- Tenant context validation
- Actor context validation
- Distributed or row-level locking
- Workflow/action eligibility
- Idempotency enforcement
- Audit context
- Timeout/retry metadata
- Structured tracing

Authoritative transaction guards belong in the job implementation or domain operation, not only in middleware. Middleware is useful for short-circuiting invalid jobs, but the transaction must re-load locked records and re-evaluate eligibility.

## Domain operation boundary

It can be useful to keep a result-returning domain operation beneath the job:

```rust
pub async fn approve_workflow(
    context: ActionContext,
    input: ApproveWorkflowInput,
) -> Result<WorkflowOutcome, WorkflowError> {
    // Transaction, locks, guards, state changes, and audit writes.
}
```

The job then becomes an adapter:

```rust
impl ApproveWorkflow {
    pub async fn handle(&self) -> laravel::Result<WorkflowOutcome> {
        approve_workflow(
            ActionContext {
                tenant_id: self.tenant_id,
                actor_id: self.actor_id,
                source: ActionSource::Queue,
            },
            ApproveWorkflowInput {
                workflow_id: self.workflow_id,
                participant_id: self.participant_id,
                idempotency_key: self.idempotency_key,
            },
        )
        .await
        .map_err(Into::into)
    }
}
```

This separation keeps HTTP and queue code as adapters instead of duplicating workflow behavior.

## Idempotency

Jobs must be safe under retries and repeated dispatch.

- Give each workflow decision or configuration command an idempotency key.
- Store it with the resulting audit or decision record.
- Add a uniqueness constraint for the relevant operation.
- On replay, return the original result or a semantically stable already-applied result.
- Do not create duplicate audit entries or duplicate notifications.

A unique `(workflow_id, participant_id, action, idempotency_key)` decision key is one option. Another is a separate command/outbox table, which is useful for workflows with multiple side effects.

## Transaction boundaries

For synchronous user actions:

1. Load and lock the workflow.
2. Load and lock the active level and participant set.
3. Re-check tenant, actor, status, membership, and command-specific eligibility.
4. Apply the decision or configuration change.
5. Progress or complete the workflow if applicable.
6. Insert audit entries in the same transaction.
7. Commit.
8. Dispatch notification/PDF jobs after commit.

For queued user or system actions, use the same sequence. External side effects should not be inside the database transaction unless they are themselves required and transactional.

## Notifications and generated documents

Do not place notification delivery or PDF generation inside the state-transition transaction.

Use separate jobs such as:

- `SendWorkflowNotification`
- `GenerateSignedDocument`
- `PublishWorkflowEvent`
- `ExportWorkflowAuditPackage`

Dispatch these after commit, preferably with an outbox or durable queue. They should be independently idempotent.

## Concurrency tests

Add tests for:

- Two simultaneous approvals by the same participant
- Two participants approving the final level concurrently
- Approval racing with participant removal
- Participant removal racing with re-addition
- Recall request racing with workflow approval/rejection
- Duplicate synchronous dispatch
- Duplicate queued retry
- Tenant mismatch in synchronous and queued dispatch
- Missing or stale idempotency key
- Audit and notification count after duplicate delivery
- HTTP response while the synchronous job returns success, domain failure, or infrastructure failure
- Queue retry behavior for transient failures only
- No audit or state mutation when the transaction rolls back
- Notification/PDF jobs not running twice after retry
