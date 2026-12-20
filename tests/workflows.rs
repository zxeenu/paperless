// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::events::notifications::InboxNotificationArrived;
use app::events::user_notified::UserNotified;
use app::models::PermissionName;
use app::models::{
    ConfigKey, Document, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, DynamicTenantConfig, Tenant, TenantAlias, TenantUser, User, UserAlias,
    WorkflowFieldType, WorkflowLevelStatus, WorkflowStatus,
};
use app::testing::grant;
use laravel::broadcast;
use laravel::testing::prelude::*;

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;

    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

/// A draft on the document, started by whoever uploaded it.
async fn draft_workflow(document: &Document, signatories: &[&User]) -> laravel::Result<DocumentWorkflow> {
    let creator = document.created_by_user_id;
    let workflow = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, document)
        .state(move |workflow, _| match creator {
            Some(creator) => workflow.created_by_user_id(creator),
            None => workflow,
        })
        .create()
        .await?;

    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .create()
        .await?;

    for signatory in signatories {
        DocumentWorkflowParticipant::factory()
            .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
            .for_(DocumentWorkflowParticipant::user, *signatory)
            .create()
            .await?;
    }

    Ok(workflow)
}

async fn participant_of(user: &User) -> laravel::Result<DocumentWorkflowParticipant> {
    Ok(DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::user_id.eq(user.id))
        .first()
        .await?
        .expect("participant should exist"))
}

fn field(participant_id: impl ToString, x: f64) -> serde_json::Value {
    json!({
        "participant_id": participant_id.to_string(),
        "page": 1,
        "x": x,
        "y": 0.5,
        "width": 0.25,
        "height": 0.06,
        "rotation": 0,
    })
}

#[laravel::test]
async fn guests_cannot_create_workflows(app: Application) -> laravel::Result<()> {
    let document = Document::factory().create().await?;

    app.post(format!("/documents/{}/workflows", document.id))
        .json(json!({ "name": "Approval", "levels": [] }))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn members_can_create_a_draft_workflow(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let reviewer = member_of(&tenant).await?;
    let approver = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .create()
        .await?;

    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .json(json!({
            "name": " Contract approval ",
            "levels": [
                { "name": "Review", "user_ids": [reviewer.id] },
                { "name": "Approval", "user_ids": [approver.id, owner.id] },
            ],
        }))
        .await
        .assert_ok()
        .assert_json_path_where("id", |id: String| !id.is_empty());

    let workflow = DocumentWorkflow::query()
        .with(DocumentWorkflow::levels.with(DocumentWorkflowLevel::participants))
        .first()
        .await?
        .expect("workflow should exist");

    assert_eq!(workflow.name, "Contract approval");
    assert_eq!(workflow.status, WorkflowStatus::Draft);
    assert_eq!(workflow.original_document_id, document.id);
    assert_eq!(workflow.created_by_user_id, owner.id);
    assert_eq!(workflow.max_level, 2);

    let mut levels = workflow.levels;
    levels.sort_by_key(|level| level.level);

    assert_eq!(levels[0].name.as_deref(), Some("Review"));
    assert_eq!(levels[0].participants.len(), 1);
    assert_eq!(levels[0].participants[0].user_id, reviewer.id);
    assert_eq!(levels[1].participants.len(), 2);

    Ok(())
}

#[laravel::test]
async fn workflows_cannot_be_created_for_another_tenants_document(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory().create().await?;

    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [user.id] }] }))
        .await
        .assert_not_found();

    assert_eq!(DocumentWorkflow::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn workflows_cannot_be_created_while_the_document_is_uploading(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .incomplete()
        .create()
        .await?;

    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [user.id] }] }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn a_document_can_only_have_one_ongoing_workflow(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    draft_workflow(&document, &[&user]).await?;

    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [user.id] }] }))
        .await
        .assert_status(409);

    assert_eq!(DocumentWorkflow::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn an_approved_document_cannot_have_another_workflow(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    draft_workflow(&document, &[&user])
        .await?
        .versioned_update()
        .status(WorkflowStatus::Approved)
        .await?;

    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [user.id] }] }))
        .await
        .assert_status(409);

    assert_eq!(DocumentWorkflow::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_rejected_or_recalled_document_can_have_a_new_workflow(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;

    for ended in [WorkflowStatus::Rejected, WorkflowStatus::Recalled] {
        let document = Document::factory()
            .for_tenant(tenant.id)
            .uploaded_by(user.id)
            .create()
            .await?;
        draft_workflow(&document, &[&user])
            .await?
            .versioned_update()
            .status(ended)
            .await?;

        app.post(format!("/documents/{}/workflows", document.id))
            .header("Host", &tenant.domain)
            .acting_as(&user)
            .json(json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [user.id] }] }))
            .await
            .assert_ok();

        assert_eq!(
            DocumentWorkflow::query()
                .filter(DocumentWorkflow::original_document_id.eq(document.id))
                .count()
                .await?,
            2
        );
    }

    Ok(())
}

#[laravel::test]
async fn the_database_refuses_a_workflow_on_an_approved_document(_app: Application) -> laravel::Result<()> {
    let document = Document::factory().create().await?;
    let new_workflow = || {
        DocumentWorkflow::factory()
            .for_(DocumentWorkflow::original_document, &document)
            .create()
    };

    new_workflow()
        .await?
        .versioned_update()
        .status(WorkflowStatus::Approved)
        .await?;

    let error = new_workflow().await.expect_err("a workflow on an approved document");
    assert!(laravel::db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn signatories_must_be_members_and_appear_once(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let outsider = User::factory().create().await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({
            "name": "Approval",
            "levels": [
                { "name": "Review", "user_ids": [user.id, outsider.id] },
                { "name": "Approval", "user_ids": [user.id] },
            ],
        }))
        .await
        .assert_status(422)
        .assert_json_path_where("errors", |errors: serde_json::Value| {
            errors.get("levels.0.user_ids.1").is_some() && errors.get("levels.1.user_ids.0").is_some()
        });

    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "name": "Approval", "levels": [] }))
        .await
        .assert_status(422)
        .assert_json_path_where("errors.levels", |errors: Vec<String>| !errors.is_empty());

    assert_eq!(DocumentWorkflow::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_placement_page_shows_the_saved_draft(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&user]).await?;
    let participant = participant_of(&user).await?;

    DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &participant)
        .create()
        .await?;

    app.get(format!("/workflows/{}/signature-placement", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Workflows/SignaturePlacement")
        .equals("workflow.name", workflow.name)
        .equals("document.id", document.id.to_string())
        .equals("levels.0.participants.0.user_id", user.id.to_string())
        .equals("levels.0.participants.0.name", user.name)
        .equals("fields.0.participant_id", participant.id.to_string());

    Ok(())
}

#[laravel::test]
async fn the_placement_page_is_scoped_to_the_tenant(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let workflow = DocumentWorkflow::factory().create().await?;

    app.get(format!("/workflows/{}/signature-placement", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn only_drafts_can_be_placed(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &user)
        .create()
        .await?;

    app.get(format!("/workflows/{}/signature-placement", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_status(409);

    app.put(format!("/workflows/{}/fields", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "fields": [] }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn saving_placement_replaces_the_boxes(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&user]).await?;
    let participant = participant_of(&user).await?;

    app.put(format!("/workflows/{}/fields", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "fields": [field(participant.id, 0.1), field(participant.id, 0.2)] }))
        .await
        .assert_ok()
        .assert_json_path_where("message", |message: serde_json::Value| {
            message == json!({ "type": "info", "message": "Signature placement saved." })
        })
        .assert_json_path_where("fields", |fields: Vec<serde_json::Value>| fields.len() == 2);

    app.put(format!("/workflows/{}/fields", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "fields": [field(participant.id, 0.4)] }))
        .await
        .assert_ok();

    let fields = DocumentWorkflowField::query().get().await?;

    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].document_workflow_participant_id, participant.id);
    assert_eq!(fields[0].tenant_id, tenant.id);
    assert_eq!(fields[0].x.to_f64(), Some(0.4));

    Ok(())
}

#[laravel::test]
async fn boxes_are_placed_as_signature_date_or_text(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&user]).await?;
    let participant = participant_of(&user).await?;
    let typed = |x: f64, kind: &str, required: bool| {
        let mut box_ = field(participant.id, x);
        box_["type"] = json!(kind);
        box_["required"] = json!(required);
        box_
    };

    app.put(format!("/workflows/{}/fields", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "fields": [
            field(participant.id, 0.1),
            typed(0.2, "date", false),
            typed(0.3, "text", false),
            typed(0.4, "text", true),
        ] }))
        .await
        .assert_ok()
        .assert_json_path_where("fields", |fields: Vec<serde_json::Value>| {
            fields.iter().filter(|field| field["type"] == "text").count() == 2
        });

    let fields = DocumentWorkflowField::query()
        .order_by(DocumentWorkflowField::x.asc())
        .get()
        .await?;
    let kinds: Vec<(WorkflowFieldType, bool)> = fields.iter().map(|field| (field.r#type, field.required)).collect();
    // Only a text box may be optional; the rest are always filled.
    assert_eq!(
        kinds,
        vec![
            (WorkflowFieldType::Signature, true),
            (WorkflowFieldType::Date, true),
            (WorkflowFieldType::Text, false),
            (WorkflowFieldType::Text, true),
        ]
    );

    Ok(())
}

#[laravel::test]
async fn boxes_must_belong_to_the_workflow_and_fit_on_the_page(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let other = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&user]).await?;
    let participant = participant_of(&user).await?;

    let other_document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    draft_workflow(&other_document, &[&other]).await?;
    let other_participant = participant_of(&other).await?;

    app.put(format!("/workflows/{}/fields", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "fields": [field(other_participant.id, 0.1), field(participant.id, 0.9)] }))
        .await
        .assert_status(422)
        .assert_json_path_where("errors", |errors: serde_json::Value| {
            errors.get("fields.0.participant_id").is_some() && errors.get("fields.1.width").is_some()
        });

    assert_eq!(DocumentWorkflowField::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_draft_can_be_loaded_for_editing(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&user]).await?;

    app.get(format!("/workflows/{}", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json(json!({
            "id": workflow.id.to_string(),
            "name": workflow.name,
            "status": "draft",
        }))
        .assert_json_path_where("levels.0.signatories.0.id", |id: String| id == user.id.to_string());

    Ok(())
}

#[laravel::test]
async fn editing_a_draft_keeps_the_boxes_of_signatories_who_stay(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let kept = member_of(&tenant).await?;
    let removed = member_of(&tenant).await?;
    let added = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(kept.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&kept, &removed]).await?;

    for user in [&kept, &removed] {
        DocumentWorkflowField::factory()
            .for_(
                DocumentWorkflowField::document_workflow_participant,
                &participant_of(user).await?,
            )
            .create()
            .await?;
    }

    app.put(format!("/workflows/{}", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&kept)
        .json(json!({
            "name": "Revised approval",
            "levels": [
                { "name": "Initial Approval", "user_ids": [added.id] },
                { "name": "Final Approval", "user_ids": [kept.id] },
            ],
        }))
        .await
        .assert_ok();

    let workflow = DocumentWorkflow::query()
        .with(DocumentWorkflow::levels.with(DocumentWorkflowLevel::participants))
        .find_or_fail(workflow.id)
        .await?;

    assert_eq!(workflow.name, "Revised approval");
    assert_eq!(workflow.max_level, 2);
    assert_eq!(workflow.version, 2);

    let mut levels = workflow.levels;
    levels.sort_by_key(|level| level.level);

    assert_eq!(levels.len(), 2);
    assert_eq!(levels[0].name.as_deref(), Some("Initial Approval"));
    assert_eq!(levels[0].participants[0].user_id, added.id);
    assert_eq!(levels[1].participants[0].user_id, kept.id);

    let kept_participant = participant_of(&kept).await?;
    assert_eq!(kept_participant.document_workflow_level_id, levels[1].id);

    let fields = DocumentWorkflowField::query().get().await?;
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].document_workflow_participant_id, kept_participant.id);

    assert!(
        DocumentWorkflowParticipant::query()
            .filter(DocumentWorkflowParticipant::user_id.eq(removed.id))
            .first()
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn removing_levels_from_a_draft_deletes_them(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;

    let other = member_of(&tenant).await?;
    let workflow = draft_workflow(&document, &[&user]).await?;
    DocumentWorkflowLevel::factory()
        .level(2)
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .has(
            DocumentWorkflowLevel::participants,
            DocumentWorkflowParticipant::factory().for_(DocumentWorkflowParticipant::user, &other),
        )
        .create()
        .await?;

    app.put(format!("/workflows/{}", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "name": "Approval", "levels": [{ "name": "Only", "user_ids": [other.id] }] }))
        .await
        .assert_ok();

    let levels = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(workflow.id))
        .get()
        .await?;

    assert_eq!(levels.len(), 1);
    assert_eq!(levels[0].name.as_deref(), Some("Only"));
    assert_eq!(participant_of(&other).await?.document_workflow_level_id, levels[0].id);
    assert_eq!(DocumentWorkflowParticipant::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn only_drafts_of_the_current_tenant_can_be_edited(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let started = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &user)
        .create()
        .await?;
    let foreign = DocumentWorkflow::factory().create().await?;
    let body = json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [user.id] }] });

    app.put(format!("/workflows/{}", started.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(body.clone())
        .await
        .assert_status(409);

    app.put(format!("/workflows/{}", foreign.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(body)
        .await
        .assert_not_found();

    app.get(format!("/workflows/{}", foreign.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_draft_cannot_start_until_everyone_has_a_box(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let placed = member_of(&tenant).await?;
    let waiting = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(placed.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&placed, &waiting]).await?;

    DocumentWorkflowField::factory()
        .for_(
            DocumentWorkflowField::document_workflow_participant,
            &participant_of(&placed).await?,
        )
        .create()
        .await?;
    // A text box beside a signature isn't somewhere to sign.
    DocumentWorkflowField::factory()
        .for_(
            DocumentWorkflowField::document_workflow_participant,
            &participant_of(&waiting).await?,
        )
        .state(|field, _| field.r#type(WorkflowFieldType::Text))
        .create()
        .await?;

    app.post(format!("/workflows/{}/start", workflow.id))
        .header("Host", &tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&placed)
        .await
        .assert_status(422)
        .assert_json_path_where("message", |message: String| {
            message == format!("{} still needs a signature box.", waiting.name)
        });

    assert_eq!(
        DocumentWorkflow::find_or_fail(workflow.id).await?.status,
        WorkflowStatus::Draft
    );
    broadcasts.assert_not_broadcasted::<UserNotified>();

    Ok(())
}

#[laravel::test]
async fn starting_a_draft_activates_its_first_level(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let first_signer = member_of(&tenant).await?;
    let later_signer = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&first_signer]).await?;

    let second_level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .level(2)
        .create()
        .await?;
    DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &second_level)
        .for_(DocumentWorkflowParticipant::user, &later_signer)
        .create()
        .await?;

    for signer in [&first_signer, &later_signer] {
        DocumentWorkflowField::factory()
            .for_(
                DocumentWorkflowField::document_workflow_participant,
                &participant_of(signer).await?,
            )
            .create()
            .await?;
    }

    app.post(format!("/workflows/{}/start", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_json_path_where("status", |status: String| status == "pending");

    let workflow = DocumentWorkflow::find_or_fail(workflow.id).await?;
    assert_eq!(workflow.status, WorkflowStatus::Pending);
    assert_eq!(workflow.current_level, Some(1));
    assert!(workflow.started_at.is_some());
    assert_eq!(workflow.original_document_sha256, document.sha256);
    assert_eq!(workflow.version, 2);

    let levels = DocumentWorkflowLevel::query()
        .filter(DocumentWorkflowLevel::document_workflow_id.eq(workflow.id))
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await?;
    assert_eq!(levels[0].status, WorkflowLevelStatus::Active);
    assert!(levels[0].activated_at.is_some());
    assert_eq!(levels[1].status, WorkflowLevelStatus::Pending);

    let audit = DocumentWorkflowAuditLog::query()
        .filter(DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id))
        .get()
        .await?;
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].action, "workflow.started");
    assert_eq!(audit[0].user_id, Some(owner.id));
    assert_eq!(audit[0].subject_id, Some(levels[0].id));

    // Only the active level is asked to sign; the owner hears that it went out.
    let channel_of = |user: &User| format!("presence-users.{}", user.id);
    broadcasts.assert_broadcasted_where::<InboxNotificationArrived>(|event| {
        event.channels == [channel_of(&first_signer)]
            && event.payload["notification"]["title"] == "Your signature is needed"
    });
    broadcasts.assert_broadcasted_times::<InboxNotificationArrived>(1);
    broadcasts.assert_broadcasted_where::<UserNotified>(|event| {
        event.channels == [channel_of(&owner)] && event.payload["title"] == "Workflow started"
    });
    broadcasts.assert_broadcasted_times::<UserNotified>(1);

    Ok(())
}

#[laravel::test]
async fn a_workflow_can_only_start_once(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&user]).await?;

    DocumentWorkflowField::factory()
        .for_(
            DocumentWorkflowField::document_workflow_participant,
            &participant_of(&user).await?,
        )
        .create()
        .await?;

    let start = || {
        app.post(format!("/workflows/{}/start", workflow.id))
            .header("Host", &tenant.domain)
            .header("Accept", "application/json")
            .acting_as(&user)
    };

    start().await.assert_ok();
    start()
        .await
        .assert_status(409)
        .assert_json_path_where("message", |message: String| {
            message == "This workflow is waiting for decisions, so it can't be started."
        });

    assert_eq!(DocumentWorkflowAuditLog::query().count().await?, 1);

    // Once it runs, the state machine stops it being changed, and the page stops offering it.
    app.put(format!("/workflows/{}/fields", workflow.id))
        .header("Host", &tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&user)
        .json(serde_json::json!({ "fields": [] }))
        .await
        .assert_status(409)
        .assert_json_path_where("message", |message: String| {
            message == "This workflow is waiting for decisions, so it can't have its signature boxes placed."
        });
    app.get(format!("/workflows/{}/approvals", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("workflow.can.update", false);

    Ok(())
}

#[laravel::test]
async fn only_drafts_of_the_current_tenant_can_start(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let started = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, &user)
        .create()
        .await?;

    app.post(format!("/workflows/{}/start", started.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_status(409);

    let other_tenant = Tenant::factory().create().await?;
    let other_document = Document::factory().for_tenant(other_tenant.id).create().await?;
    let other_draft = draft_workflow(&other_document, &[]).await?;

    app.post(format!("/workflows/{}/start", other_draft.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn starting_while_impersonating_records_the_real_user(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let impersonator = member_of(&tenant).await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&user]).await?;

    DocumentWorkflowField::factory()
        .for_(
            DocumentWorkflowField::document_workflow_participant,
            &participant_of(&user).await?,
        )
        .create()
        .await?;

    app.post(format!("/workflows/{}/start", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .with_session(serde_json::json!({ "impersonator_id": impersonator.id, "impersonated_tenant_id": tenant.id }))
        .await
        .assert_ok();

    let audit = DocumentWorkflowAuditLog::query()
        .filter(DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id))
        .first()
        .await?
        .expect("starting records an audit entry");

    assert_eq!(audit.user_id, Some(user.id));
    assert_eq!(audit.impersonator_id, Some(impersonator.id));

    Ok(())
}

#[laravel::test]
async fn ordinary_audit_entries_have_no_impersonator(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&user]).await?;

    DocumentWorkflowField::factory()
        .for_(
            DocumentWorkflowField::document_workflow_participant,
            &participant_of(&user).await?,
        )
        .create()
        .await?;

    app.post(format!("/workflows/{}/start", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_ok();

    let audit = DocumentWorkflowAuditLog::query()
        .filter(DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id))
        .first()
        .await?
        .expect("starting records an audit entry");

    assert_eq!(audit.impersonator_id, None);

    Ok(())
}

#[laravel::test]
async fn the_creator_can_discard_a_draft_and_start_over(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&user]).await?;

    app.delete(format!("/workflows/{}", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_redirect();

    let discarded = DocumentWorkflow::find_or_fail(workflow.id).await?;
    assert!(discarded.deleted_at.is_some());
    assert_eq!(discarded.deleted_by_user_id, Some(user.id));
    assert_eq!(
        DocumentWorkflowAuditLog::query()
            .filter(DocumentWorkflowAuditLog::action.eq("workflow.discarded"))
            .count()
            .await?,
        1
    );

    // Gone for every page and action...
    app.get(format!("/workflows/{}/approvals", workflow.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .await
        .assert_not_found();
    app.post(format!("/workflows/{}/start", workflow.id))
        .header("Host", &tenant.domain)
        .header("Accept", "application/json")
        .acting_as(&user)
        .await
        .assert_not_found();

    // ...and the document is free for a new workflow.
    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&user)
        .json(json!({ "name": "Approval", "levels": [{ "name": "Review", "user_ids": [user.id] }] }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn only_the_creator_or_a_permission_holder_can_discard_and_only_drafts(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let colleague = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let draft = draft_workflow(&document, &[&user]).await?;
    let running = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(user.id)
        .create()
        .await?;
    let started = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &running)
        .for_(DocumentWorkflow::created_by_user, &user)
        .create()
        .await?;
    let foreign = DocumentWorkflow::factory().create().await?;
    let discard = |workflow: &DocumentWorkflow, by: &User| {
        app.delete(format!("/workflows/{}", workflow.id))
            .header("Host", &tenant.domain)
            .header("Accept", "application/json")
            .acting_as(by)
    };

    discard(&draft, &colleague).await.assert_forbidden();
    discard(&started, &user)
        .await
        .assert_status(409)
        .assert_json_path_where("message", |message: String| {
            message == "This workflow is waiting for decisions, so it can't be discarded."
        });
    discard(&foreign, &user).await.assert_not_found();

    assert_eq!(
        DocumentWorkflow::query()
            .filter(DocumentWorkflow::deleted_at.is_not_null())
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn the_database_allows_one_ongoing_workflow_per_document(_app: Application) -> laravel::Result<()> {
    let document = Document::factory().create().await?;
    let second_draft = || {
        DocumentWorkflow::factory()
            .for_(DocumentWorkflow::original_document, &document)
            .create()
    };

    let first = second_draft().await?;
    let error = second_draft().await.expect_err("a second ongoing workflow");
    assert!(laravel::db::is_unique_violation(&error));

    // A discarded draft no longer counts.
    first.versioned_update().deleted_at(Some(laravel::now())).await?;
    second_draft().await?;

    Ok(())
}

#[laravel::test]
async fn the_database_allows_each_level_number_once(_app: Application) -> laravel::Result<()> {
    let workflow = DocumentWorkflow::factory().create().await?;
    let level = |number: i16| {
        DocumentWorkflowLevel::factory()
            .for_(DocumentWorkflowLevel::document_workflow, &workflow)
            .level(number)
            .create()
    };

    level(1).await?;
    let error = level(1).await.expect_err("a duplicate level");
    assert!(laravel::db::is_unique_violation(&error));
    level(2).await?;

    Ok(())
}

#[laravel::test]
async fn anyone_allowed_to_discard_any_draft_can_discard_a_colleagues(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let creator = member_of(&tenant).await?;
    let admin = member_of(&tenant).await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(creator.id)
        .create()
        .await?;
    let draft = draft_workflow(&document, &[&creator]).await?;
    grant(tenant.id, &admin, PermissionName::DiscardAnyDraft).await?;
    grant(tenant.id, &admin, PermissionName::ViewAnyWorkflow).await?;

    // The organization's list offers discarding, but not editing or starting someone else's draft.
    app.get("/organization/workflows")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("workflows.0.can.discard", true)
        .equals("workflows.0.can.update", false);

    app.delete(format!("/workflows/{}", draft.id))
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_redirect();

    let discarded = DocumentWorkflow::find_or_fail(draft.id).await?;
    assert_eq!(discarded.deleted_by_user_id, Some(admin.id));

    Ok(())
}

#[laravel::test]
async fn a_draft_cannot_start_while_the_organization_has_no_name_in_its_audit_trails_language(
    app: Application,
) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    for (key, value) in [
        (ConfigKey::ExtraLanguages, serde_json::json!(["dv"])),
        (ConfigKey::AuditTrailMode, serde_json::json!("both")),
        (ConfigKey::AuditTrailLanguage, serde_json::json!("dv")),
    ] {
        DynamicTenantConfig::set(tenant.id, key, value, owner.id).await?;
    }
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .create()
        .await?;
    let workflow = draft_workflow(&document, &[&owner]).await?;
    // Created while the organization had chosen Dhivehi.
    workflow
        .versioned_update()
        .audit_trail_languages(laravel::db::Json(vec!["en".to_string(), "dv".to_string()]))
        .await?;
    DocumentWorkflowField::factory()
        .for_(
            DocumentWorkflowField::document_workflow_participant,
            &participant_of(&owner).await?,
        )
        .create()
        .await?;
    // Going back to English since doesn't reach the draft.
    DynamicTenantConfig::set(
        tenant.id,
        ConfigKey::AuditTrailMode,
        serde_json::json!("english"),
        owner.id,
    )
    .await?;
    let start = || {
        app.post(format!("/workflows/{}/start", workflow.id))
            .header("Host", &tenant.domain)
            .header("Accept", "application/json")
            .acting_as(&owner)
    };

    start()
        .await
        .assert_status(409)
        .assert_json_path_where("message", |message: String| {
            message.starts_with("The organization's name in Dhivehi is needed first")
        });
    assert_eq!(
        DocumentWorkflow::find_or_fail(workflow.id).await?.status,
        WorkflowStatus::Draft
    );

    TenantAlias::set(tenant.id, "dv", Some("އެކްމީ")).await?;
    // The trail also names whoever created it.
    start()
        .await
        .assert_status(409)
        .assert_json_path_where("message", |message: String| {
            message == "Add your name in Dhivehi under Settings → Profile first: this organization's signed copies record it."
        });

    UserAlias::set(owner.id, "dv", Some("އޭޑާ")).await?;
    start().await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn creating_a_workflow_needs_your_name_in_the_audit_trails_language(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let approver = member_of(&tenant).await?;
    for (key, value) in [
        (ConfigKey::ExtraLanguages, json!(["dv"])),
        (ConfigKey::AuditTrailMode, json!("language")),
        (ConfigKey::AuditTrailLanguage, json!("dv")),
    ] {
        DynamicTenantConfig::set(tenant.id, key, value, owner.id).await?;
    }
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .create()
        .await?;
    let create = || {
        app.post(format!("/documents/{}/workflows", document.id))
            .header("Host", &tenant.domain)
            .header("Accept", "application/json")
            .acting_as(&owner)
            .json(json!({
                "name": "Contract approval",
                "levels": [{ "name": "Approval", "user_ids": [approver.id] }],
            }))
    };

    create()
        .await
        .assert_status(409)
        .assert_json_path_where("message", |message: String| {
            message == "Add your name in Dhivehi under Settings → Profile first: this organization's signed copies record it."
        });
    assert!(
        DocumentWorkflow::query()
            .filter(DocumentWorkflow::original_document_id.eq(document.id))
            .first()
            .await?
            .is_none()
    );

    UserAlias::set(owner.id, "dv", Some("އޭޑާ")).await?;
    create().await.assert_ok();
    // Saved with it: its checks and signed copy follow these, whatever the organization chooses later.
    let workflow = DocumentWorkflow::query()
        .filter(DocumentWorkflow::original_document_id.eq(document.id))
        .first()
        .await?
        .expect("the workflow was created");
    assert_eq!(*workflow.audit_trail_languages, ["dv"]);

    Ok(())
}
