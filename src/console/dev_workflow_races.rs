//! Races workflow actions against each other on the real database.
//!
//! `#[laravel::test]` runs each test in one uncommitted transaction on one connection, so calls
//! made "at once" there run one after another and can't show a race. Here each call commits on its
//! own pooled connection, as concurrent requests do. The handlers' `LockModel` request lock is
//! bypassed on purpose: these check the database locks underneath it.
// Like the tests, this reads what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use laravel::console::{Console, command};
use laravel::db::{self, col, sqlx::types::uuid};
use laravel::http::StatusCode;
use laravel::str;

use crate::http::handlers::workflows::approval::{self, Decision};
use crate::http::handlers::workflows::draft::{SaveWorkflowLevel, SaveWorkflowRequest};
use crate::http::handlers::workflows::{create_action, destroy_action, start_action};
use crate::http::handlers::{workflow_recalls, workflow_signatories};
use crate::models::{
    Document, DocumentKind, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, ParticipantStatus, Tenant, TenantUser, User, UserSignatureDocument, WorkflowStatus,
};

/// Race workflow decisions and starts against each other on the local database, then clean up.
#[command("dev:workflow-races")]
async fn dev_workflow_races(
    /// How many times to run each race. Races depend on timing, so more rounds catch more.
    #[arg(long, default_value_t = 20)]
    rounds: u32,
    console: &mut Console,
) -> laravel::Result<u8> {
    if !laravel::config().app.env.is_local() {
        console.error("dev:workflow-races only runs in the local environment.");
        return Ok(1);
    }

    let mut made = Vec::new();
    let outcome = run(rounds, &mut made, console).await;

    clean_up(&made).await?;
    console.info(format!("Removed the {} organizations the races made.", made.len()));

    outcome
}

async fn run(rounds: u32, made: &mut Vec<Fixture>, console: &mut Console) -> laravel::Result<u8> {
    let mut failed = false;

    for race in Race::ALL {
        let mut problems = Vec::new();

        for _ in 0..rounds {
            let fixture = Fixture::create().await?;
            made.push(fixture.clone());

            if let Some(problem) = race.run(&fixture).await? {
                problems.push(problem);
            }
        }

        if problems.is_empty() {
            console.success(format!("{}: all {rounds} rounds held.", race.name()));
        } else {
            failed = true;
            console.error(format!(
                "{}: {} of {rounds} rounds failed.",
                race.name(),
                problems.len()
            ));
            for problem in problems.iter().take(3) {
                console.line(format!("    {problem}"));
            }
        }
    }

    Ok(u8::from(failed))
}

#[derive(Clone, Copy)]
enum Race {
    LastTwoApprovals,
    SameApprovalTwice,
    ApprovalAndRejection,
    TwoStarts,
    TwoCreates,
    DiscardAndStart,
    RecallAndApproval,
    TwoRecalls,
    RemovalAndOtherApproval,
    RemovalAndOwnApproval,
    TwoRemovals,
}

impl Race {
    const ALL: [Race; 11] = [
        Race::LastTwoApprovals,
        Race::SameApprovalTwice,
        Race::ApprovalAndRejection,
        Race::TwoStarts,
        Race::TwoCreates,
        Race::DiscardAndStart,
        Race::RecallAndApproval,
        Race::TwoRecalls,
        Race::RemovalAndOtherApproval,
        Race::RemovalAndOwnApproval,
        Race::TwoRemovals,
    ];

    fn name(self) -> &'static str {
        match self {
            Race::LastTwoApprovals => "The last two approvals of a level at once",
            Race::SameApprovalTwice => "The same approval twice at once",
            Race::ApprovalAndRejection => "An approval and a rejection at once",
            Race::TwoStarts => "Two starts at once",
            Race::TwoCreates => "Two new workflows for one document at once",
            Race::DiscardAndStart => "Discarding and starting a draft at once",
            Race::RecallAndApproval => "A recall and an approval at once",
            Race::TwoRecalls => "Two recalls at once",
            Race::RemovalAndOtherApproval => "Removing a signatory while the level's other one approves",
            Race::RemovalAndOwnApproval => "Removing a signatory while they approve",
            Race::TwoRemovals => "Removing both signatories of a level at once",
        }
    }

    /// Runs the race on `fixture`, returning what went wrong, if anything.
    async fn run(self, fixture: &Fixture) -> laravel::Result<Option<String>> {
        match self {
            Race::LastTwoApprovals => Box::pin(last_two_approvals(fixture)).await,
            Race::SameApprovalTwice => Box::pin(same_approval_twice(fixture)).await,
            Race::ApprovalAndRejection => Box::pin(approval_and_rejection(fixture)).await,
            Race::TwoStarts => Box::pin(two_starts(fixture)).await,
            Race::TwoCreates => Box::pin(two_creates(fixture)).await,
            Race::DiscardAndStart => Box::pin(discard_and_start(fixture)).await,
            Race::RecallAndApproval => Box::pin(recall_and_approval(fixture)).await,
            Race::TwoRecalls => Box::pin(two_recalls(fixture)).await,
            Race::RemovalAndOtherApproval => Box::pin(removal_and_other_approval(fixture)).await,
            Race::RemovalAndOwnApproval => Box::pin(removal_and_own_approval(fixture)).await,
            Race::TwoRemovals => Box::pin(two_removals(fixture)).await,
        }
    }
}

async fn last_two_approvals(fixture: &Fixture) -> laravel::Result<Option<String>> {
    fixture.go_live().await?;

    let (first, second) = tokio::join!(
        approval::decide(fixture.workflow_id, &fixture.first, Decision::Approve),
        approval::decide(fixture.workflow_id, &fixture.second, Decision::Approve),
    );
    if let Err(error) = first.and(second) {
        return Ok(Some(format!("an approval failed: {error}")));
    }

    let workflow = DocumentWorkflow::find_or_fail(fixture.workflow_id).await?;
    let activations = fixture.audit_count("level.activated").await?;

    Ok((workflow.current_level != Some(2) || activations != 1).then(|| {
        format!(
            "level {:?} is current after {activations} activations; expected level 2 after 1",
            workflow.current_level
        )
    }))
}

async fn same_approval_twice(fixture: &Fixture) -> laravel::Result<Option<String>> {
    fixture.go_live().await?;

    let (once, twice) = tokio::join!(
        approval::decide(fixture.workflow_id, &fixture.first, Decision::Approve),
        approval::decide(fixture.workflow_id, &fixture.first, Decision::Approve),
    );
    let succeeded = usize::from(once.is_ok()) + usize::from(twice.is_ok());
    let recorded = fixture.audit_count("participant.approved").await?;

    Ok((succeeded != 1 || recorded != 1)
        .then(|| format!("{succeeded} of 2 calls succeeded and {recorded} approvals were recorded; expected 1 and 1")))
}

async fn approval_and_rejection(fixture: &Fixture) -> laravel::Result<Option<String>> {
    fixture.go_live().await?;
    let reject = Decision::Reject {
        reason: "Racing.".to_string(),
    };

    let (approved, rejected) = tokio::join!(
        approval::decide(fixture.workflow_id, &fixture.first, Decision::Approve),
        approval::decide(fixture.workflow_id, &fixture.second, reject),
    );
    if let Err(error) = rejected {
        return Ok(Some(format!("the rejection failed: {error}")));
    }

    // Whichever came first, a rejection in level 1 ends the workflow there.
    let workflow = DocumentWorkflow::find_or_fail(fixture.workflow_id).await?;
    let activations = fixture.audit_count("level.activated").await?;
    let approver = fixture.participant(&fixture.first).await?.status;
    let expected = if approved.is_ok() {
        ParticipantStatus::Approved
    } else {
        ParticipantStatus::Pending
    };

    let consistent = workflow.status == WorkflowStatus::Rejected
        && workflow.current_level == Some(1)
        && activations == 0
        && approver == expected;

    Ok((!consistent).then(|| {
        format!(
            "the workflow is {:?} at level {:?} after {activations} activations, and the approver is {approver:?} though their call {}",
            workflow.status,
            workflow.current_level,
            if approved.is_ok() { "succeeded" } else { "failed" }
        )
    }))
}

async fn two_starts(fixture: &Fixture) -> laravel::Result<Option<String>> {
    let (once, twice) = tokio::join!(
        start_action::start(fixture.workflow_id, &fixture.owner),
        start_action::start(fixture.workflow_id, &fixture.owner),
    );
    let succeeded = usize::from(once.is_ok()) + usize::from(twice.is_ok());
    let started = fixture.audit_count("workflow.started").await?;

    Ok((succeeded != 1 || started != 1)
        .then(|| format!("{succeeded} of 2 starts succeeded and {started} were recorded; expected 1 and 1")))
}

async fn two_creates(fixture: &Fixture) -> laravel::Result<Option<String>> {
    let document = Document::factory()
        .for_tenant(fixture.tenant_id)
        .uploaded_by(fixture.owner.id)
        .create()
        .await?;
    let request = || SaveWorkflowRequest {
        name: "Race".to_string(),
        levels: vec![SaveWorkflowLevel {
            name: "Review".to_string(),
            user_ids: vec![fixture.first.id],
            sla_days: None,
        }],
    };
    let (first, second) = (request(), request());

    let english = || vec!["en".to_string()];
    let (once, twice) = tokio::join!(
        create_action::create(&document, &fixture.owner, &first, english()),
        create_action::create(&document, &fixture.owner, &second, english()),
    );
    let succeeded = usize::from(once.is_ok()) + usize::from(twice.is_ok());
    let created = DocumentWorkflow::query()
        .filter(DocumentWorkflow::original_document_id.eq(document.id))
        .get()
        .await?
        .len();

    Ok((succeeded != 1 || created != 1).then(|| {
        format!("{succeeded} of 2 creates succeeded and the document has {created} workflows; expected 1 and 1")
    }))
}

async fn discard_and_start(fixture: &Fixture) -> laravel::Result<Option<String>> {
    let (discarded, started) = tokio::join!(
        destroy_action::discard(fixture.workflow_id, &fixture.owner),
        start_action::start(fixture.workflow_id, &fixture.owner),
    );
    let workflow = DocumentWorkflow::find_or_fail(fixture.workflow_id).await?;
    let gone = workflow.deleted_at.is_some();
    let running = workflow.status == WorkflowStatus::Pending;

    // Exactly one wins, and the workflow shows which: discarded drafts never run.
    let consistent = discarded.is_ok() != started.is_ok() && gone == discarded.is_ok() && running == started.is_ok();

    Ok((!consistent).then(|| {
        format!(
            "discard {} and start {}, leaving a {:?} workflow that is {}discarded",
            if discarded.is_ok() { "succeeded" } else { "failed" },
            if started.is_ok() { "succeeded" } else { "failed" },
            workflow.status,
            if gone { "" } else { "not " }
        )
    }))
}

async fn recall_and_approval(fixture: &Fixture) -> laravel::Result<Option<String>> {
    fixture.go_live().await?;

    let (recalled, approved) = tokio::join!(
        workflow_recalls::request(fixture.workflow_id, &fixture.owner, "Racing.".to_string()),
        approval::decide(fixture.workflow_id, &fixture.first, Decision::Approve),
    );
    if let Err(error) = recalled {
        return Ok(Some(format!("the recall failed: {error}")));
    }

    // Whichever came first, the workflow ends recalled in level 1, and the approval stands only
    // if it got in before the recall.
    let workflow = DocumentWorkflow::find_or_fail(fixture.workflow_id).await?;
    let approver = fixture.participant(&fixture.first).await?.status;
    let expected = if approved.is_ok() {
        ParticipantStatus::Approved
    } else {
        ParticipantStatus::Pending
    };
    let consistent =
        workflow.status == WorkflowStatus::Recalled && workflow.current_level == Some(1) && approver == expected;

    Ok((!consistent).then(|| {
        format!(
            "the workflow is {:?} at level {:?}, and the approver is {approver:?} though their call {}",
            workflow.status,
            workflow.current_level,
            if approved.is_ok() { "succeeded" } else { "failed" }
        )
    }))
}

async fn two_recalls(fixture: &Fixture) -> laravel::Result<Option<String>> {
    fixture.go_live().await?;

    let (once, twice) = tokio::join!(
        workflow_recalls::request(fixture.workflow_id, &fixture.owner, "Racing.".to_string()),
        workflow_recalls::request(fixture.workflow_id, &fixture.owner, "Racing.".to_string()),
    );
    let succeeded = usize::from(once.is_ok()) + usize::from(twice.is_ok());
    let recorded = fixture.audit_count("workflow.recalled").await?;

    Ok((succeeded != 1 || recorded != 1)
        .then(|| format!("{succeeded} of 2 recalls succeeded and {recorded} were recorded; expected 1 and 1")))
}

async fn removal_and_other_approval(fixture: &Fixture) -> laravel::Result<Option<String>> {
    fixture.go_live().await?;
    let removed = fixture.participant(&fixture.second).await?;

    let (removal, approval) = tokio::join!(
        fixture.remove(&removed),
        approval::decide(fixture.workflow_id, &fixture.first, Decision::Approve),
    );
    if let Err(error) = approval {
        return Ok(Some(format!("the approval failed: {error}")));
    }

    // Removed first, the approval finishes the level and it moves on exactly once. Approved first,
    // the removal is refused, since it would finish the level without them, and the level waits.
    let workflow = DocumentWorkflow::find_or_fail(fixture.workflow_id).await?;
    let activations = fixture.audit_count("level.activated").await?;
    let expected = if removal.is_ok() { (Some(2), 1) } else { (Some(1), 0) };

    Ok(((workflow.current_level, activations) != expected).then(|| {
        format!(
            "level {:?} is current after {activations} activations; expected level {:?} after {}",
            workflow.current_level, expected.0, expected.1
        )
    }))
}

async fn removal_and_own_approval(fixture: &Fixture) -> laravel::Result<Option<String>> {
    fixture.go_live().await?;
    let participant = fixture.participant(&fixture.first).await?;

    let (removal, approval) = tokio::join!(
        fixture.remove(&participant),
        approval::decide(fixture.workflow_id, &fixture.first, Decision::Approve),
    );

    // Exactly one wins: an approval keeps them in, a removal leaves them undecided and gone.
    let participant = DocumentWorkflowParticipant::find_or_fail(participant.id).await?;
    let gone = participant.deleted_at.is_some();
    let consistent = removal.is_ok() != approval.is_ok()
        && gone == removal.is_ok()
        && (participant.status == ParticipantStatus::Approved) == approval.is_ok();

    Ok((!consistent).then(|| {
        format!(
            "removal {} and approval {}, leaving them {:?} and {}removed",
            if removal.is_ok() { "succeeded" } else { "failed" },
            if approval.is_ok() { "succeeded" } else { "failed" },
            participant.status,
            if gone { "" } else { "not " }
        )
    }))
}

async fn two_removals(fixture: &Fixture) -> laravel::Result<Option<String>> {
    fixture.go_live().await?;
    let first = fixture.participant(&fixture.first).await?;
    let second = fixture.participant(&fixture.second).await?;

    let (once, twice) = tokio::join!(fixture.remove(&first), fixture.remove(&second));
    let succeeded = usize::from(once.is_ok()) + usize::from(twice.is_ok());
    let recorded = fixture.audit_count("signatory.removed").await?;

    // A level never loses its last signatory.
    Ok((succeeded != 1 || recorded != 1)
        .then(|| format!("{succeeded} of 2 removals succeeded and {recorded} were recorded; expected 1 and 1")))
}

/// A draft workflow in its own organization: `first` and `second` sign in level 1, `last` in
/// level 2, and everyone has a saved signature.
#[derive(Clone)]
struct Fixture {
    tenant_id: uuid::Uuid,
    workflow_id: uuid::Uuid,
    owner: User,
    first: User,
    second: User,
    user_ids: Vec<uuid::Uuid>,
}

impl Fixture {
    async fn create() -> laravel::Result<Self> {
        let tenant = Tenant::factory()
            .state(|tenant, _| {
                let slug = format!("race-{}", str::uuid().simple());
                tenant
                    .domain(format!("{slug}.race.test"))
                    .slug(slug)
                    .name("Workflow race")
            })
            .create()
            .await?;

        let mut users = Vec::new();
        for _ in 0..4 {
            let user = User::factory()
                .state(|user, _| user.email(format!("race-{}@race.test", str::uuid().simple())))
                .create()
                .await?;
            TenantUser::factory()
                .for_tenant(tenant.id)
                .for_user(user.id)
                .create()
                .await?;
            users.push(user);
        }
        let [owner, first, second, last] = <[User; 4]>::try_from(users.clone()).expect("four users");

        let document = Document::factory()
            .for_tenant(tenant.id)
            .uploaded_by(owner.id)
            .create()
            .await?;
        let workflow = DocumentWorkflow::factory()
            .for_(DocumentWorkflow::original_document, &document)
            .for_(DocumentWorkflow::created_by_user, &owner)
            .state(|workflow, _| workflow.name("Race").max_level(2i16))
            .create()
            .await?;

        for (level, signatories) in [(1, vec![&first, &second]), (2, vec![&last])] {
            let level = DocumentWorkflowLevel::factory()
                .for_(DocumentWorkflowLevel::document_workflow, &workflow)
                .level(level)
                .create()
                .await?;

            for user in signatories {
                let participant = DocumentWorkflowParticipant::factory()
                    .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
                    .for_(DocumentWorkflowParticipant::user, user)
                    .create()
                    .await?;
                DocumentWorkflowField::factory()
                    .for_(DocumentWorkflowField::document_workflow_participant, &participant)
                    .create()
                    .await?;

                let image = Document::factory()
                    .for_tenant(tenant.id)
                    .state(|document, _| {
                        document
                            .kind(DocumentKind::Signature)
                            .sha256(Some("race-signature".to_string()))
                    })
                    .create()
                    .await?;
                UserSignatureDocument::factory()
                    .for_(UserSignatureDocument::document, &image)
                    .for_(UserSignatureDocument::user, user)
                    .create()
                    .await?;
            }
        }

        Ok(Self {
            tenant_id: tenant.id,
            workflow_id: workflow.id,
            user_ids: users.iter().map(|user| user.id).collect(),
            owner,
            first,
            second,
        })
    }

    /// Starts the workflow the ordinary way, so decisions race on a running one.
    async fn go_live(&self) -> laravel::Result<()> {
        start_action::start(self.workflow_id, &self.owner).await.map(|_| ())
    }

    async fn participant(&self, user: &User) -> laravel::Result<DocumentWorkflowParticipant> {
        let level_ids = DocumentWorkflowLevel::query()
            .filter(DocumentWorkflowLevel::document_workflow_id.eq(self.workflow_id))
            .pluck(DocumentWorkflowLevel::id)
            .await?;

        DocumentWorkflowParticipant::query()
            .filter(
                DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                    & DocumentWorkflowParticipant::user_id.eq(user.id),
            )
            .first()
            .await?
            .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))
    }

    async fn remove(&self, participant: &DocumentWorkflowParticipant) -> laravel::Result<()> {
        workflow_signatories::remove(self.workflow_id, &self.owner, participant.id, "Racing.".to_string()).await
    }

    async fn audit_count(&self, action: &str) -> laravel::Result<usize> {
        Ok(DocumentWorkflowAuditLog::query()
            .filter(
                DocumentWorkflowAuditLog::document_workflow_id.eq(self.workflow_id)
                    & DocumentWorkflowAuditLog::action.eq(action),
            )
            .get()
            .await?
            .len())
    }
}

/// Deletes the organizations, people and documents the races made, children first. Their audit
/// entries stay: the app can't delete from audit tables (`db:grants`), and they name only these
/// throwaway workflows.
async fn clean_up(fixtures: &[Fixture]) -> laravel::Result<()> {
    let tenant_ids: Vec<uuid::Uuid> = fixtures.iter().map(|fixture| fixture.tenant_id).collect();
    let user_ids: Vec<uuid::Uuid> = fixtures.iter().flat_map(|fixture| fixture.user_ids.clone()).collect();

    for table in [
        "notification_deliveries",
        "document_workflow_recalls",
        "document_workflows",
        "user_signature_documents",
        "documents",
        "tenant_users",
    ] {
        db::table(table)
            .filter(col("tenant_id").is_in(&tenant_ids))
            .delete()
            .await?;
    }
    db::table("users").filter(col("id").is_in(&user_ids)).delete().await?;
    db::table("tenants")
        .filter(col("id").is_in(&tenant_ids))
        .delete()
        .await?;

    Ok(())
}
