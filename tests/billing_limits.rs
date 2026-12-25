// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::billing::{self, GivenFrom};
use app::features;
use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowField, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    NotificationDelivery, NotificationType, OrderStatus, PermissionName, Plan, PlanWorkflow, Subscription,
    SubscriptionWorkflow, Tenant, UsageWarning, User,
};
use app::testing::{member_of, member_with, notify_uploaded, pdf, started_workflow};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::{mail, storage};
use serde_json::json;

const MB: i64 = 1024 * 1024;

async fn start_upload(app: &Application, tenant: &Tenant, user: &User, size_bytes: i64) -> TestResponse {
    app.post("/documents/uploads")
        .header("Host", &tenant.domain)
        .acting_as(user)
        .json(
            json!({ "original_filename": "contract.pdf", "content_type": "application/pdf", "size_bytes": size_bytes }),
        )
        .await
}

/// A finished document of `size_bytes` the organization already keeps.
async fn stored(tenant: &Tenant, size_bytes: i64) -> laravel::Result<Document> {
    Document::factory()
        .for_tenant(tenant.id)
        .state(move |document, _| document.size_bytes(Some(size_bytes)))
        .create()
        .await
}

/// A draft with one signatory and their box, ready to start.
async fn ready_draft(tenant: &Tenant, owner: &User) -> laravel::Result<DocumentWorkflow> {
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .create()
        .await?;
    let workflow = DocumentWorkflow::factory()
        .for_(DocumentWorkflow::original_document, &document)
        .state({
            let owner = owner.id;
            move |workflow, _| workflow.created_by_user_id(owner)
        })
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .create()
        .await?;
    let participant = DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, owner)
        .create()
        .await?;
    DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &participant)
        .create()
        .await?;

    Ok(workflow)
}

async fn warnings_for(tenant: &Tenant) -> laravel::Result<Vec<(String, i32)>> {
    let term = billing::current_term(tenant.id).await?;
    let mut sent: Vec<_> = UsageWarning::query()
        .filter(UsageWarning::subscription_id.eq(term.id))
        .get()
        .await?
        .into_iter()
        .map(|warning| (warning.limit_name, warning.threshold))
        .collect();
    sent.sort();

    Ok(sent)
}

#[laravel::test]
async fn uploads_must_fit_in_the_plans_storage_with_uploads_in_progress(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let kept = stored(&tenant, 1000 * MB).await?;

    // Billing off: nothing is limited.
    start_upload(&app, &tenant, &user, 20 * MB).await.assert_created();
    Document::query()
        .filter(Document::tenant_id.eq(tenant.id) & Document::upload_ended.is_null())
        .delete()
        .await?;

    // The free plan's 1 GB.
    laravel::feature::activate(features::billing).await?;
    start_upload(&app, &tenant, &user, 20 * MB).await.assert_created();
    // The upload still on its way holds its room.
    start_upload(&app, &tenant, &user, 20 * MB)
        .await
        .assert_status(409)
        .assert_json_path_where("message", |message: String| message.contains("1 GB"));

    // Deleting frees room at once.
    kept.versioned_update()
        .deleted_at(Some(laravel::now().timestamp()))
        .await?;
    start_upload(&app, &tenant, &user, 20 * MB).await.assert_created();
    assert_eq!(billing::usage::storage_bytes(tenant.id).await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_upload_that_no_longer_fits_once_it_arrives_is_turned_away(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    laravel::feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let user = member_of(&tenant).await?;
    let bytes = pdf();

    let response = start_upload(&app, &tenant, &user, bytes.len() as i64).await;
    response.assert_created();
    let key = response.json()["key"].as_str().expect("a storage key").to_string();

    // Another upload finished first and took the room.
    stored(&tenant, 1024 * MB - 10).await?;
    storage::put(&key, bytes).await?;
    notify_uploaded(&app, &key).await;

    let upload = Document::query()
        .filter(Document::tenant_id.eq(tenant.id) & Document::created_by_user_id.eq(Some(user.id)))
        .first_or_fail()
        .await?;
    assert!(upload.deleted_at.is_some());
    assert!(upload.upload_ended.is_none());

    Ok(())
}

#[laravel::test]
async fn workflows_start_only_within_the_terms_allowance(app: Application) -> laravel::Result<()> {
    laravel::feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let owner = member_with(&tenant, &[PermissionName::ManageOrganization]).await?;
    for _ in 0..10 {
        started_workflow(&tenant, &owner, &[&owner]).await?;
    }
    let draft = ready_draft(&tenant, &owner).await?;

    app.get(format!("/workflows/{}/signature-placement", draft.id))
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .satisfies("start_blocked", |reason: Option<String>| {
            reason.is_some_and(|reason| reason.contains("(10)"))
        });
    app.post(format!("/workflows/{}/start", draft.id))
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .await
        .assert_status(409);
    // A bigger plan's allowance lets it start, and the warning follows the start.
    let platform_admin = User::factory().admin().create().await?;
    let premium = Plan::query().filter(Plan::name.eq("Premium")).first_or_fail().await?;
    billing::give_plan(
        tenant.id,
        &premium,
        GivenFrom::Now,
        OrderStatus::Waived,
        &platform_admin,
        None,
        None,
    )
    .await?;
    app.post(format!("/workflows/{}/start", draft.id))
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_workflow_type_the_plan_leaves_out_cant_be_drafted(app: Application) -> laravel::Result<()> {
    laravel::feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let term = billing::current_term(tenant.id).await?;
    PlanWorkflow::query()
        .filter(PlanWorkflow::plan_id.eq(term.plan_id))
        .delete()
        .await?;
    SubscriptionWorkflow::query()
        .filter(SubscriptionWorkflow::subscription_id.eq(term.id))
        .delete()
        .await?;
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .create()
        .await?;

    app.post(format!("/documents/{}/workflows", document.id))
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .json(json!({ "name": "Contract", "levels": [{ "name": "Approval", "user_ids": [owner.id] }] }))
        .await
        .assert_status(409);
    assert_eq!(
        Subscription::query()
            .filter(Subscription::id.eq(term.id))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn admins_are_warned_once_a_term_as_limits_near_and_fill(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    laravel::feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(
        &tenant,
        &[PermissionName::ManageUsers, PermissionName::ManageOrganization],
    )
    .await?;
    member_of(&tenant).await?;
    let invite = |email: &'static str| {
        app.post("/users")
            .header("Host", &tenant.domain)
            .acting_as(&admin)
            .json(json!({ "email": email }))
    };

    // Two of three seats is under 80%; the invitation fills the third.
    invite("third@example.test").await.assert_redirect();
    assert_eq!(warnings_for(&tenant).await?, vec![("seats".to_string(), 100)]);
    invite("fourth@example.test").await.assert_invalid(&["email"]);
    assert_eq!(warnings_for(&tenant).await?.len(), 1);

    // Eight of ten workflows is 80%: the start that reaches it warns.
    for _ in 0..7 {
        started_workflow(&tenant, &admin, &[&admin]).await?;
    }
    let draft = ready_draft(&tenant, &admin).await?;
    app.post(format!("/workflows/{}/start", draft.id))
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_ok();
    assert_eq!(
        warnings_for(&tenant).await?,
        vec![("electronic_signature".to_string(), 80), ("seats".to_string(), 100)]
    );

    let told = NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(admin.id)
                & NotificationDelivery::r#type.eq(NotificationType::UsageWarning),
        )
        .get()
        .await?;
    assert!(
        told.iter()
            .any(|delivery| delivery.title == "Your plan's seats are all taken")
    );
    assert!(
        told.iter()
            .any(|delivery| delivery.title == "Your plan's workflows this term are nearly used up")
    );

    Ok(())
}
