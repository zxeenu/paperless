// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::events::workflows::WorkflowApproved;
use app::models::{
    Document, DocumentKind, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, NotificationDelivery, NotificationType, ParticipantStatus, PermissionName, Tenant,
    TenantUser, User, UserSignatureDocument, WorkflowLevelStatus, WorkflowStatus,
};
use app::testing::grant;
use laravel::db::sqlx::types::uuid::Uuid;
use laravel::event;
use laravel::http::StatusCode;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

struct Running {
    tenant: Tenant,
    workflow: DocumentWorkflow,
    owner: User,
    /// Holds `workflows.ongoing.change_signatories`.
    admin: User,
    /// Both sign in level 1, which is active.
    first: User,
    second: User,
    /// Signs in level 2 alone.
    last: User,
}

async fn member_of(tenant: &Tenant, name: &str) -> laravel::Result<User> {
    let name = name.to_string();
    let user = User::factory()
        .state(move |user, _| user.name(name.clone()))
        .create()
        .await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    let image = Document::factory()
        .for_tenant(tenant.id)
        .state(|document, _| {
            document
                .kind(DocumentKind::Signature)
                .sha256(Some("signature-hash".to_string()))
        })
        .create()
        .await?;
    UserSignatureDocument::factory()
        .for_(UserSignatureDocument::document, &image)
        .for_(UserSignatureDocument::user, &user)
        .create()
        .await?;

    Ok(user)
}

async fn signatory(level: &DocumentWorkflowLevel, user: &User) -> laravel::Result<()> {
    let participant = DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, level)
        .for_(DocumentWorkflowParticipant::user, user)
        .create()
        .await?;
    DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &participant)
        .create()
        .await?;

    Ok(())
}

async fn running_workflow() -> laravel::Result<Running> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant, "Olive Owner").await?;
    app::testing::without_identity_confirmation(tenant.id, &owner).await?;
    let admin = member_of(&tenant, "Ada Admin").await?;
    grant(tenant.id, &admin, PermissionName::ChangeOngoingSignatories).await?;
    grant(tenant.id, &admin, PermissionName::ViewAnyWorkflow).await?;
    let first = member_of(&tenant, "Fay First").await?;
    let second = member_of(&tenant, "Sam Second").await?;
    let last = member_of(&tenant, "Lee Last").await?;

    let document = Document::factory().for_tenant(tenant.id).create().await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &owner)
        .state(|workflow, _| workflow.name("Lease").max_level(2i16))
        .create()
        .await?;
    let level_one = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .active()
        .create()
        .await?;
    let level_two = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .level(2)
        .create()
        .await?;
    signatory(&level_one, &first).await?;
    signatory(&level_one, &second).await?;
    signatory(&level_two, &last).await?;
    // It starts once its signatories are in, as a real one does.
    workflow.versioned_update().started_at(Some(laravel::now())).await?;
    let workflow = DocumentWorkflow::find_or_fail(workflow.id).await?;

    Ok(Running {
        tenant,
        workflow,
        owner,
        admin,
        first,
        second,
        last,
    })
}

async fn participant(running: &Running, user: &User) -> laravel::Result<DocumentWorkflowParticipant> {
    let level_ids = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(running.workflow.id))
        .pluck(DocumentWorkflowLevel::id)
        .await?;

    Ok(DocumentWorkflowParticipant::query()
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::user_id.eq(user.id),
        )
        .order_by(DocumentWorkflowParticipant::created_at.desc())
        .first()
        .await?
        .expect("they sign in the workflow"))
}

fn remove(app: &Application, running: &Running, by: &User, participant_id: Uuid) -> TestRequest {
    app.delete(format!(
        "/workflows/{}/signatories/{participant_id}",
        running.workflow.id
    ))
    .header("Host", &running.tenant.domain)
    .acting_as(by)
    .json(json!({ "reason": "They left the organization." }))
}

fn add(app: &Application, running: &Running, by: &User, level: i16, user: &User) -> TestRequest {
    app.post(format!("/workflows/{}/signatories", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(by)
        .json(json!({ "level": level, "user_id": user.id }))
}

fn approve(app: &Application, running: &Running, user: &User) -> TestRequest {
    app.post(format!("/workflows/{}/decision", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .header("Accept", "application/json")
        .acting_as(user)
        .json(json!({ "decision": "approve" }))
}

async fn notified(user: &User, r#type: NotificationType) -> laravel::Result<bool> {
    NotificationDelivery::query()
        .filter(NotificationDelivery::user_id.eq(user.id) & NotificationDelivery::r#type.eq(r#type))
        .exists()
        .await
}

async fn details(running: &Running, action: &str) -> laravel::Result<Vec<String>> {
    Ok(DocumentWorkflowAuditLog::query()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(running.workflow.id)
                & DocumentWorkflowAuditLog::action.eq(action),
        )
        .first()
        .await?
        .expect("the change is audited")
        .details())
}

async fn levels(running: &Running) -> laravel::Result<Vec<DocumentWorkflowLevel>> {
    DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(running.workflow.id))
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await
}

#[laravel::test]
async fn only_holders_of_the_permission_change_signatories(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let newcomer = member_of(&running.tenant, "Nia New").await?;
    let second = participant(&running, &running.second).await?;

    remove(&app, &running, &running.owner, second.id)
        .await
        .assert_forbidden();
    add(&app, &running, &running.owner, 1, &newcomer)
        .await
        .assert_forbidden();

    app.get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("workflow.can.change_signatories", true);

    Ok(())
}

#[laravel::test]
async fn removing_a_signatory_keeps_their_row_drops_their_boxes_and_tells_them(
    app: Application,
) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let second = participant(&running, &running.second).await?;

    remove(&app, &running, &running.admin, second.id)
        .await
        .assert_redirect();

    let removed = DocumentWorkflowParticipant::find_or_fail(second.id).await?;
    assert!(removed.deleted_at.is_some());
    assert_eq!(removed.deleted_by_user_id, Some(running.admin.id));
    assert!(
        !DocumentWorkflowField::query()
            .filter(DocumentWorkflowField::document_workflow_participant_id.eq(second.id))
            .exists()
            .await?
    );
    assert_eq!(
        details(&running, "signatory.removed").await?,
        [
            format!("Sam Second <{}>", running.second.email),
            "Level 1".to_string(),
            "Reason: They left the organization.".to_string(),
        ]
    );
    assert!(notified(&running.second, NotificationType::SignatoriesChanged).await?);
    assert!(notified(&running.owner, NotificationType::SignatoriesChanged).await?);

    // First is still to decide, so level 1 waits for them.
    assert_eq!(levels(&running).await?[0].status, WorkflowLevelStatus::Active);
    approve(&app, &running, &running.second).await.assert_forbidden();

    Ok(())
}

fn replace(app: &Application, running: &Running, by: &User, participant_id: Uuid, with: &User) -> TestRequest {
    app.delete(format!(
        "/workflows/{}/signatories/{participant_id}",
        running.workflow.id
    ))
    .header("Host", &running.tenant.domain)
    .acting_as(by)
    .json(json!({ "reason": "They left the organization.", "replacement_user_id": with.id }))
}

#[laravel::test]
async fn the_last_one_a_level_waits_for_is_replaced_not_removed(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let newcomer = member_of(&running.tenant, "Nia New").await?;
    approve(&app, &running, &running.first).await.assert_ok();

    // Removing Sam would finish level 1 with only Fay's approval.
    let second = participant(&running, &running.second).await?;
    remove(&app, &running, &running.admin, second.id)
        .await
        .assert_status(StatusCode::CONFLICT);
    assert!(participant(&running, &running.second).await?.deleted_at.is_none());

    replace(&app, &running, &running.admin, second.id, &newcomer)
        .await
        .assert_redirect();

    assert!(participant(&running, &running.second).await?.deleted_at.is_some());
    let joined = participant(&running, &newcomer).await?;
    assert_eq!(joined.status, ParticipantStatus::Pending);
    assert_eq!(joined.document_workflow_level_id, second.document_workflow_level_id);
    // The level waits for the replacement to approve.
    assert_eq!(levels(&running).await?[0].status, WorkflowLevelStatus::Active);
    assert!(notified(&newcomer, NotificationType::SignatureRequested).await?);
    assert!(notified(&running.second, NotificationType::SignatoriesChanged).await?);

    Ok(())
}

#[laravel::test]
async fn nobody_finishes_a_workflow_by_removing_its_last_signatory(app: Application) -> laravel::Result<()> {
    let events = event::fake().only::<WorkflowApproved>();
    let running = running_workflow().await?;
    let extra = member_of(&running.tenant, "Eve Extra").await?;
    add(&app, &running, &running.admin, 2, &extra).await.assert_redirect();
    approve(&app, &running, &running.first).await.assert_ok();
    approve(&app, &running, &running.second).await.assert_ok();
    approve(&app, &running, &running.last).await.assert_ok();

    // Eve never got boxes, but she's the last one level 2 waits for.
    let eve = participant(&running, &extra).await?;
    remove(&app, &running, &running.admin, eve.id)
        .await
        .assert_status(StatusCode::CONFLICT);

    let workflow = DocumentWorkflow::find_or_fail(running.workflow.id).await?;
    assert_eq!(workflow.status, WorkflowStatus::Pending);
    events.assert_not_dispatched::<WorkflowApproved>();

    Ok(())
}

#[laravel::test]
async fn nobody_adds_themselves_to_a_running_workflow(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    grant(running.tenant.id, &running.admin, PermissionName::ManageUsers).await?;
    let second = participant(&running, &running.second).await?;

    add(&app, &running, &running.admin, 1, &running.admin)
        .await
        .assert_forbidden();
    replace(&app, &running, &running.admin, second.id, &running.admin)
        .await
        .assert_forbidden();
    remove_member(
        &app,
        &running,
        &running.admin,
        &running.second,
        json!({ "replacements": [{ "participant_id": second.id, "user_id": running.admin.id }] }),
    )
    .await
    .assert_forbidden();

    // Nothing changed: Sam still signs, still a member, and the admin signs nowhere.
    assert!(participant(&running, &running.second).await?.deleted_at.is_none());
    assert!(TenantUser::is_member(running.tenant.id, running.second.id).await?);
    let level_ids = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(running.workflow.id))
        .pluck(DocumentWorkflowLevel::id)
        .await?;
    assert!(
        !DocumentWorkflowParticipant::query()
            .filter(
                DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                    & DocumentWorkflowParticipant::user_id.eq(running.admin.id)
            )
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test]
async fn decided_signatories_and_a_levels_only_one_stay(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    approve(&app, &running, &running.first).await.assert_ok();

    let first = participant(&running, &running.first).await?;
    remove(&app, &running, &running.admin, first.id)
        .await
        .assert_status(StatusCode::CONFLICT);
    let last = participant(&running, &running.last).await?;
    remove(&app, &running, &running.admin, last.id)
        .await
        .assert_status(StatusCode::CONFLICT);

    assert_eq!(
        participant(&running, &running.first).await?.status,
        ParticipantStatus::Approved
    );
    assert!(participant(&running, &running.last).await?.deleted_at.is_none());

    Ok(())
}

#[laravel::test]
async fn someone_added_signs_once_their_boxes_are_placed(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let newcomer = member_of(&running.tenant, "Nia New").await?;

    add(&app, &running, &running.admin, 1, &newcomer)
        .await
        .assert_redirect();
    let joined = participant(&running, &newcomer).await?;
    assert_eq!(joined.status, ParticipantStatus::Pending);
    assert!(notified(&newcomer, NotificationType::SignatureRequested).await?);
    assert!(notified(&running.owner, NotificationType::SignatoriesChanged).await?);
    assert_eq!(
        details(&running, "signatory.added").await?,
        [format!("Nia New <{}>", newcomer.email), "Level 1".to_string()]
    );

    approve(&app, &running, &newcomer)
        .await
        .assert_status(StatusCode::CONFLICT);

    let _disk = laravel::storage::fake("s3")?;
    app.get(format!("/workflows/{}/signature-placement", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("running", true)
        .equals("levels.0.participants.0.editable", false)
        .equals("levels.0.participants.2.editable", true);

    // The creator, without the permission, can take over placing the newcomer's boxes.
    app.get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("workflow.can.place_new_boxes", true)
        .equals("workflow.can.change_signatories", false);

    // Only the newcomer's boxes can be placed; everyone else's stay as they were.
    let place = |by: &User, participant_id: Uuid| {
        app.put(format!("/workflows/{}/fields", running.workflow.id))
            .header("Host", &running.tenant.domain)
            .acting_as(by)
            .json(json!({ "fields": [{
                "participant_id": participant_id,
                "page": 1, "x": 0.5, "y": 0.8, "width": 0.25, "height": 0.06, "rotation": 0,
            }] }))
    };
    place(&running.first, joined.id)
        .await
        .assert_status(StatusCode::CONFLICT);
    let first = participant(&running, &running.first).await?;
    place(&running.owner, first.id)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    place(&running.owner, joined.id)
        .await
        .assert_ok()
        .assert_json_path_where("fields", |fields: Vec<Value>| fields.len() == 4);
    assert_eq!(DocumentWorkflowField::query().count().await?, 4);

    // Saved boxes are final.
    place(&running.owner, joined.id)
        .await
        .assert_status(StatusCode::CONFLICT);
    assert_eq!(DocumentWorkflowField::query().count().await?, 4);

    approve(&app, &running, &newcomer).await.assert_ok();
    assert_eq!(
        participant(&running, &newcomer).await?.status,
        ParticipantStatus::Approved
    );

    Ok(())
}

#[laravel::test]
async fn only_members_not_already_signing_join_levels_that_havent_finished(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let outsider = User::factory().create().await?;
    let newcomer = member_of(&running.tenant, "Nia New").await?;

    add(&app, &running, &running.admin, 1, &outsider)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY);
    add(&app, &running, &running.admin, 2, &running.first)
        .await
        .assert_status(StatusCode::CONFLICT);
    add(&app, &running, &running.admin, 3, &newcomer)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY);

    // Someone in a later level is told they were added, not asked to sign yet.
    add(&app, &running, &running.admin, 2, &newcomer)
        .await
        .assert_redirect();
    assert!(notified(&newcomer, NotificationType::SignatoriesChanged).await?);
    assert!(!notified(&newcomer, NotificationType::SignatureRequested).await?);

    let late = member_of(&running.tenant, "Lou Late").await?;
    approve(&app, &running, &running.first).await.assert_ok();
    approve(&app, &running, &running.second).await.assert_ok();
    add(&app, &running, &running.admin, 1, &late)
        .await
        .assert_status(StatusCode::CONFLICT);

    Ok(())
}

#[laravel::test]
async fn someone_removed_can_be_added_again(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let second = participant(&running, &running.second).await?;

    remove(&app, &running, &running.admin, second.id)
        .await
        .assert_redirect();
    add(&app, &running, &running.admin, 1, &running.second)
        .await
        .assert_redirect();

    let again = participant(&running, &running.second).await?;
    assert_ne!(again.id, second.id);
    assert_eq!(again.status, ParticipantStatus::Pending);
    assert!(again.deleted_at.is_none());

    Ok(())
}

#[laravel::test]
async fn signatories_change_only_while_it_runs(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let newcomer = member_of(&running.tenant, "Nia New").await?;
    running
        .workflow
        .versioned_update()
        .status(WorkflowStatus::RecallPending)
        .await?;

    add(&app, &running, &running.admin, 1, &newcomer)
        .await
        .assert_status(StatusCode::CONFLICT);

    Ok(())
}

#[laravel::test]
async fn the_creator_places_boxes_for_someone_added_to_a_later_level(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let newcomer = member_of(&running.tenant, "Nia New").await?;
    let offered = |app: &Application| {
        app.get("/workflows")
            .header("Host", &running.tenant.domain)
            .acting_as(&running.owner)
    };
    offered(&app)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("workflows.0.can.place_new_boxes", false);

    add(&app, &running, &running.admin, 2, &newcomer)
        .await
        .assert_redirect();
    let joined = participant(&running, &newcomer).await?;
    offered(&app)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("workflows.0.can.place_new_boxes", true);

    app.get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("workflow.can.place_new_boxes", true);

    let _disk = laravel::storage::fake("s3")?;
    app.get(format!("/workflows/{}/signature-placement", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("running", true)
        .equals("levels.1.participants.1.editable", true);

    app.put(format!("/workflows/{}/fields", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.owner)
        .json(json!({ "fields": [{
            "participant_id": joined.id,
            "page": 1, "x": 0.5, "y": 0.8, "width": 0.25, "height": 0.06, "rotation": 0,
        }] }))
        .await
        .assert_ok();

    // Nobody is left to place, so placing isn't offered any more.
    offered(&app)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("workflows.0.can.place_new_boxes", false);
    app.get(format!("/workflows/{}/signature-placement", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.owner)
        .await
        .assert_status(StatusCode::CONFLICT);

    Ok(())
}

#[laravel::test]
async fn every_decision_is_announced_live(app: Application) -> laravel::Result<()> {
    let broadcasts = laravel::broadcast::fake();
    let running = running_workflow().await?;
    approve(&app, &running, &running.first).await.assert_ok();
    approve(&app, &running, &running.second).await.assert_ok();
    let before = broadcasts.broadcast_named("WorkflowChanged").len();
    approve(&app, &running, &running.last).await.assert_ok();

    let after = broadcasts.broadcast_named("WorkflowChanged");
    assert!(after.len() > before, "the last approval was announced");
    assert!(
        after
            .iter()
            .all(|record| record.payload["workflow_id"] == running.workflow.id.to_string())
    );
    assert_eq!(
        DocumentWorkflow::find_or_fail(running.workflow.id).await?.status,
        WorkflowStatus::Approved
    );

    Ok(())
}

fn remove_member(app: &Application, running: &Running, by: &User, member: &User, body: Value) -> TestRequest {
    app.delete(format!("/users/{}/membership", member.id))
        .header("Host", &running.tenant.domain)
        .acting_as(by)
        .json(body)
}

#[laravel::test]
async fn removing_a_member_lists_the_workflows_they_still_have_to_sign(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    grant(running.tenant.id, &running.admin, PermissionName::ManageUsers).await?;
    let manager = member_of(&running.tenant, "Max Manager").await?;
    grant(running.tenant.id, &manager, PermissionName::ManageUsers).await?;
    let second = participant(&running, &running.second).await?;

    let pending = |by: &User, member: &User| {
        app.get(format!("/users/{}/pending-signatures", member.id))
            .header("Host", &running.tenant.domain)
            .header("Accept", "application/json")
            .acting_as(by)
    };

    pending(&running.admin, &running.second)
        .await
        .assert_ok()
        .assert_json_path("signatures.0.participant_id", second.id.to_string())
        .assert_json_path("signatures.0.workflow_name", "Lease")
        .assert_json_path("signatures.0.level_name", "Level 1")
        .assert_json_path("signatures.0.active", true)
        .assert_json_path("signatures.0.can_replace", true);
    // A later level counts too, and replacing needs the permission to change signatories.
    pending(&manager, &running.last)
        .await
        .assert_ok()
        .assert_json_path("signatures.0.active", false)
        .assert_json_path("signatures.0.can_replace", false);
    pending(&running.owner, &running.second).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn removing_a_member_puts_the_chosen_replacement_in_their_place(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    grant(running.tenant.id, &running.admin, PermissionName::ManageUsers).await?;
    let newcomer = member_of(&running.tenant, "Nia New").await?;
    let second = participant(&running, &running.second).await?;

    remove_member(
        &app,
        &running,
        &running.admin,
        &running.second,
        json!({ "replacements": [{ "participant_id": second.id, "user_id": newcomer.id }] }),
    )
    .await
    .assert_redirect();

    assert!(!TenantUser::is_member(running.tenant.id, running.second.id).await?);
    assert!(
        DocumentWorkflowParticipant::find_or_fail(second.id)
            .await?
            .deleted_at
            .is_some()
    );
    let replacement = participant(&running, &newcomer).await?;
    assert_eq!(
        replacement.document_workflow_level_id,
        second.document_workflow_level_id
    );
    assert_eq!(replacement.status, ParticipantStatus::Pending);
    assert_eq!(
        details(&running, "signatory.removed").await?[2],
        "Reason: Sam Second was removed from the organization."
    );
    assert!(notified(&newcomer, NotificationType::SignatureRequested).await?);

    Ok(())
}

#[laravel::test]
async fn replacing_needs_the_permission_to_change_signatories(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let manager = member_of(&running.tenant, "Max Manager").await?;
    grant(running.tenant.id, &manager, PermissionName::ManageUsers).await?;
    let newcomer = member_of(&running.tenant, "Nia New").await?;
    let second = participant(&running, &running.second).await?;

    remove_member(
        &app,
        &running,
        &manager,
        &running.second,
        json!({ "replacements": [{ "participant_id": second.id, "user_id": newcomer.id }] }),
    )
    .await
    .assert_forbidden();

    assert!(TenantUser::is_member(running.tenant.id, running.second.id).await?);
    assert!(
        DocumentWorkflowParticipant::find_or_fail(second.id)
            .await?
            .deleted_at
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn a_workflow_waiting_on_someone_who_cant_sign_is_flagged(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    grant(running.tenant.id, &running.admin, PermissionName::ManageUsers).await?;
    grant(running.tenant.id, &running.admin, PermissionName::ManageOrganization).await?;
    let organizer = member_of(&running.tenant, "Ora Organizer").await?;
    grant(running.tenant.id, &organizer, PermissionName::ManageOrganization).await?;

    let organization = |by: &User| {
        app.get("/organization")
            .header("Host", &running.tenant.domain)
            .acting_as(by)
    };
    organization(&running.admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("alerts", 0);

    // Removed with no replacement, Sam stays in level 1, which can't finish without them.
    remove_member(&app, &running, &running.admin, &running.second, json!({}))
        .await
        .assert_redirect();
    // Lee, disabled, waits in level 2, which hasn't started, so it isn't stuck yet.
    running.last.clone().update().disabled_at(Some(laravel::now())).await?;

    app.get(format!("/workflows/{}/approvals", running.workflow.id))
        .header("Host", &running.tenant.domain)
        .acting_as(&running.owner)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("levels.0.approvers.0.cant_sign", Value::Null)
        .equals("levels.0.approvers.1.cant_sign", "not_member")
        .equals("levels.1.approvers.0.cant_sign", "disabled");

    organization(&running.admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("alerts", 1)
        .equals("alerts.0.key", "stranded_workflows")
        .equals("alerts.0.links.0.label", "Lease")
        .equals(
            "alerts.0.links.0.detail",
            "Level 1: Sam Second (removed from the organization)",
        )
        .equals(
            "alerts.0.links.0.href",
            format!("/workflows/{}/approvals", running.workflow.id),
        );
    // Only those who could fix it see it.
    organization(&organizer)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("alerts", 0);

    // Removing them from the workflow clears it.
    let second = participant(&running, &running.second).await?;
    remove(&app, &running, &running.admin, second.id)
        .await
        .assert_redirect();
    organization(&running.admin)
        .await
        .assert_ok()
        .assert_inertia()
        .has_count("alerts", 0);

    Ok(())
}

#[laravel::test]
async fn platform_admins_see_how_many_workflows_wait_on_someone(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let platform_admin = User::factory().admin().create().await?;

    app.get(format!("/platform/users/{}", running.second.id))
        .header("Host", "platform.paperless.test")
        .acting_as(&platform_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("memberships.0.pending_signatures", 1_u64);

    Ok(())
}

#[laravel::test]
async fn whether_a_signatory_can_sign_is_announced_live(app: Application) -> laravel::Result<()> {
    let broadcasts = laravel::broadcast::fake();
    let running = running_workflow().await?;
    grant(running.tenant.id, &running.admin, PermissionName::ManageUsers).await?;
    let platform_admin = User::factory().admin().create().await?;
    let announced = || {
        broadcasts
            .broadcast_named("WorkflowChanged")
            .iter()
            .filter(|record| record.payload["workflow_id"] == running.workflow.id.to_string())
            .count()
    };

    // No replacement writes no audit entry, so the removal itself must be announced.
    remove_member(&app, &running, &running.admin, &running.second, json!({}))
        .await
        .assert_redirect();
    assert_eq!(announced(), 1);

    app.patch(format!("/platform/users/{}", running.last.id))
        .header("Host", "platform.paperless.test")
        .acting_as(&platform_admin)
        .json(json!({
            "name": running.last.name,
            "email": running.last.email,
            "platform_admin": false,
            "disabled": true,
        }))
        .await
        .assert_redirect();
    assert_eq!(announced(), 2);

    Ok(())
}

#[laravel::test]
async fn the_approvals_page_offers_changes_where_the_actions_allow_them(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let page = || {
        app.get(format!("/workflows/{}/approvals", running.workflow.id))
            .header("Host", &running.tenant.domain)
            .acting_as(&running.admin)
    };

    page()
        .await
        .assert_inertia()
        .equals("levels.0.open", true)
        .equals("levels.0.approvers.0.waiting", true)
        .equals("levels.1.open", true);

    approve(&app, &running, &running.first).await.assert_ok();
    approve(&app, &running, &running.second).await.assert_ok();

    // Level 1 finished: nobody joins it or leaves it, on the page or through the actions.
    page()
        .await
        .assert_inertia()
        .equals("levels.0.open", false)
        .equals("levels.0.approvers.0.waiting", false)
        .equals("levels.1.open", true)
        .equals("levels.1.approvers.0.waiting", true);
    let newcomer = member_of(&running.tenant, "Nia New").await?;
    add(&app, &running, &running.admin, 1, &newcomer)
        .await
        .assert_status(StatusCode::CONFLICT);
    let first = participant(&running, &running.first).await?;
    remove(&app, &running, &running.admin, first.id)
        .await
        .assert_status(StatusCode::CONFLICT);

    Ok(())
}

#[laravel::test]
async fn another_workflows_signatory_is_never_replaced_through_this_one(app: Application) -> laravel::Result<()> {
    let running = running_workflow().await?;
    let other = running_workflow().await?;
    grant(
        other.tenant.id,
        &running.admin,
        PermissionName::ChangeOngoingSignatories,
    )
    .await?;
    let newcomer = member_of(&running.tenant, "Nia New").await?;
    let theirs = participant(&other, &other.second).await?;

    replace(&app, &running, &running.admin, theirs.id, &newcomer)
        .await
        .assert_not_found();
    remove(&app, &running, &running.admin, theirs.id)
        .await
        .assert_not_found();

    assert!(participant(&other, &other.second).await?.deleted_at.is_none());
    let level_ids = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(running.workflow.id))
        .pluck(DocumentWorkflowLevel::id)
        .await?;
    assert!(
        !DocumentWorkflowParticipant::query()
            .filter(
                DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                    & DocumentWorkflowParticipant::user_id.eq(newcomer.id)
            )
            .exists()
            .await?
    );

    Ok(())
}
