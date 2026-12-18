// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowParticipant, Tenant, TenantUser, User,
};
use laravel::db::sqlx::types::uuid::Uuid;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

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

    Ok(user)
}

async fn entries(workflow_id: Uuid, action: &str) -> laravel::Result<Vec<DocumentWorkflowAuditLog>> {
    DocumentWorkflowAuditLog::query()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(workflow_id)
                & DocumentWorkflowAuditLog::action.eq(action),
        )
        .order_by(DocumentWorkflowAuditLog::created_at.asc())
        .get()
        .await
}

struct Draft {
    tenant: Tenant,
    owner: User,
    ada: User,
    grace: User,
    alan: User,
    workflow: DocumentWorkflow,
}

/// A draft created the way the builder creates one: Ada reviews, then Grace approves.
async fn draft(app: &Application) -> laravel::Result<Draft> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant, "Olive Owner").await?;
    let ada = member_of(&tenant, "Ada Lovelace").await?;
    let grace = member_of(&tenant, "Grace Hopper").await?;
    let alan = member_of(&tenant, "Alan Turing").await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .create()
        .await?;

    let mut id = String::new();
    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .json(json!({
            "name": "Lease",
            "levels": [
                { "name": "Review", "user_ids": [ada.id] },
                { "name": "Approval", "user_ids": [grace.id] },
            ],
        }))
        .await
        .assert_ok()
        .assert_json_path_where("id", |value: String| {
            id = value;
            true
        });
    let workflow = DocumentWorkflow::find_or_fail(id.parse::<Uuid>().unwrap()).await?;

    Ok(Draft {
        tenant,
        owner,
        ada,
        grace,
        alan,
        workflow,
    })
}

fn edit(app: &Application, draft: &Draft, body: Value) -> laravel::testing::TestRequest {
    app.put(format!("/workflows/{}", draft.workflow.id))
        .header("Host", &draft.tenant.domain)
        .acting_as(&draft.owner)
        .json(body)
}

#[laravel::test]
async fn creating_a_draft_records_its_name_levels_and_signatories(app: Application) -> laravel::Result<()> {
    let draft = draft(&app).await?;

    let created = entries(draft.workflow.id, "workflow.created").await?;
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].user_id, Some(draft.owner.id));
    assert_eq!(
        created[0].details(),
        [
            "Named “Lease”".to_string(),
            format!("Review: Ada Lovelace <{}>", draft.ada.email),
            format!("Approval: Grace Hopper <{}>", draft.grace.email),
        ]
    );

    Ok(())
}

#[laravel::test]
async fn editing_a_draft_records_only_what_changed(app: Application) -> laravel::Result<()> {
    let draft = draft(&app).await?;

    // Grace moves up, Ada leaves, Alan joins, the second level is renamed and a third added.
    edit(
        &app,
        &draft,
        json!({
            "name": "Lease renewal",
            "levels": [
                { "name": "Review", "user_ids": [draft.grace.id] },
                { "name": "Sign-off", "user_ids": [draft.alan.id] },
                { "name": "Board", "user_ids": [draft.owner.id] },
            ],
        }),
    )
    .await
    .assert_ok();

    let updated = entries(draft.workflow.id, "workflow.updated").await?;
    assert_eq!(updated.len(), 1);
    assert_eq!(
        updated[0].details(),
        [
            "Renamed from “Lease” to “Lease renewal”".to_string(),
            "Levels: 2 → 3".to_string(),
            "Level 2 renamed from “Approval” to “Sign-off”".to_string(),
            format!("Added Alan Turing <{}> to level 2", draft.alan.email),
            format!("Added Olive Owner <{}> to level 3", draft.owner.email),
            format!("Removed Ada Lovelace <{}> from level 1", draft.ada.email),
            format!("Moved Grace Hopper <{}> from level 2 to level 1", draft.grace.email),
        ]
    );

    // Saving it again unchanged records nothing.
    edit(
        &app,
        &draft,
        json!({
            "name": "Lease renewal",
            "levels": [
                { "name": "Review", "user_ids": [draft.grace.id] },
                { "name": "Sign-off", "user_ids": [draft.alan.id] },
                { "name": "Board", "user_ids": [draft.owner.id] },
            ],
        }),
    )
    .await
    .assert_ok();
    assert_eq!(entries(draft.workflow.id, "workflow.updated").await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn placing_boxes_records_each_signatorys_boxes(app: Application) -> laravel::Result<()> {
    let draft = draft(&app).await?;
    let participant = |user: &User| {
        let user_id = user.id;
        async move {
            DocumentWorkflowParticipant::query()
                .filter(DocumentWorkflowParticipant::user_id.eq(user_id))
                .first()
                .await
                .map(|participant| participant.expect("a signatory").id)
        }
    };
    let box_for = |participant_id: Uuid| {
        json!({
            "participant_id": participant_id,
            "page": 1, "x": 0.1, "y": 0.5, "width": 0.25, "height": 0.06, "rotation": 0,
        })
    };
    let (ada, grace) = (participant(&draft.ada).await?, participant(&draft.grace).await?);
    let fields = [box_for(ada), box_for(grace), box_for(grace)];

    app.put(format!("/workflows/{}/fields", draft.workflow.id))
        .header("Host", &draft.tenant.domain)
        .acting_as(&draft.owner)
        .json(json!({ "fields": fields }))
        .await
        .assert_ok();

    let placed = entries(draft.workflow.id, "workflow.fields_placed").await?;
    assert_eq!(placed.len(), 1);
    assert_eq!(
        placed[0].details(),
        [
            format!("Ada Lovelace <{}>: 1 box (was 0)", draft.ada.email),
            format!("Grace Hopper <{}>: 2 boxes (was 0)", draft.grace.email),
        ]
    );

    Ok(())
}

#[laravel::test]
async fn the_approvals_page_history_says_what_each_change_involved(app: Application) -> laravel::Result<()> {
    let draft = draft(&app).await?;
    edit(
        &app,
        &draft,
        json!({
            "name": "Lease",
            "levels": [
                { "name": "Review", "user_ids": [draft.ada.id, draft.alan.id] },
                { "name": "Approval", "user_ids": [draft.grace.id] },
            ],
        }),
    )
    .await
    .assert_ok();

    app.get(format!("/workflows/{}/approvals", draft.workflow.id))
        .header("Host", &draft.tenant.domain)
        .acting_as(&draft.owner)
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("history", |history: Vec<Value>| {
            history.iter().any(|entry| {
                entry["action"] == "workflow.updated"
                    && entry["details"] == json!([format!("Added Alan Turing <{}> to level 1", draft.alan.email)])
            })
        });

    Ok(())
}
