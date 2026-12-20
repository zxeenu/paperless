// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::models::{
    Document, DocumentWorkflow, DocumentWorkflowAuditLog, PermissionName, Tenant, TenantUser, User, WorkflowStatus,
};
use app::testing::grant;
use laravel::testing::prelude::*;
use serde_json::Value;

const SIGNED: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";
const ORIGINAL: &str = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;
    Ok(user)
}

/// An approved workflow in `tenant` whose original and signed copy have the hashes above.
async fn approved(tenant: &Tenant, owner: &User, status: WorkflowStatus) -> laravel::Result<DocumentWorkflow> {
    let document = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .state(|document, _| document.original_filename("contract.pdf"))
        .create()
        .await?;
    DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &document)
        .for_(DocumentWorkflow::created_by_user, owner)
        .state(move |workflow, _| {
            workflow
                .name("Q3 contract")
                .status(status)
                .original_document_sha256(Some(ORIGINAL.to_string()))
                .signed_document_sha256((status == WorkflowStatus::Approved).then(|| SIGNED.to_string()))
                .completed_at((status == WorkflowStatus::Approved).then(laravel::now))
        })
        .create()
        .await
}

#[laravel::test]
async fn anyone_learns_only_that_a_file_is_a_signed_copy_and_when(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    approved(&tenant, &owner, WorkflowStatus::Approved).await?;

    // On the platform's domain it opens over the landing page; an organization's has its own page.
    app.get("/verify")
        .header("Host", "platform.paperless.test")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Landing")
        .equals("verifying", true);
    app.get("/")
        .header("Host", "platform.paperless.test")
        .await
        .assert_inertia()
        .equals("verifying", false);
    app.get("/verify")
        .header("Host", &tenant.domain)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Verify");

    let answer: Value = app
        .get(format!("/verify/{}", SIGNED.to_uppercase()))
        .await
        .assert_ok()
        .json();
    assert!(answer["signed_copy"]["approved_at"].is_string());
    assert_eq!(
        answer.as_object().unwrap().len(),
        1,
        "nothing about the workflow: {answer}"
    );
    let text = answer.to_string();
    assert!(!text.contains("Q3 contract") && !text.contains("contract.pdf"));

    // An original, or a file Paperless never saw, isn't confirmed.
    for sha256 in [ORIGINAL, &"9".repeat(64)] {
        app.get(format!("/verify/{sha256}"))
            .await
            .assert_ok()
            .assert_json_path_where("signed_copy", |found: Value| found.is_null());
    }
    app.get("/verify/not-a-hash").await.assert_status(422);

    Ok(())
}

#[laravel::test]
async fn a_member_sees_which_workflow_a_file_belongs_to_when_they_may_see_it(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let workflow = approved(&tenant, &owner, WorkflowStatus::Approved).await?;
    let check = |user: &User, sha256: &str| {
        app.get(format!("/verifications/{sha256}"))
            .header("Host", &tenant.domain)
            .acting_as(user)
    };

    app.get("/verifications")
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Verifications/Index")
        // The header's version comes from the server, as built.
        .equals("app_version", env!("CARGO_PKG_VERSION"));

    let answer: Value = check(&owner, SIGNED).await.assert_ok().json();
    assert!(answer["signed_copy"].is_object());
    assert_eq!(answer["workflows"][0]["id"], workflow.id.to_string());
    assert_eq!(answer["workflows"][0]["matched"], "signed_copy");
    assert_eq!(answer["workflows"][0]["document_name"], "contract.pdf");

    let answer: Value = check(&owner, ORIGINAL).await.assert_ok().json();
    assert!(answer["signed_copy"].is_null());
    assert_eq!(answer["workflows"][0]["matched"], "original");

    // A member who can't see the workflow learns only what anyone would.
    let outsider = member_of(&tenant).await?;
    let answer: Value = check(&outsider, SIGNED).await.assert_ok().json();
    assert!(answer["signed_copy"].is_object());
    assert_eq!(answer["workflows"], Value::Array(vec![]));
    let answer: Value = check(&outsider, ORIGINAL).await.assert_ok().json();
    assert!(answer["signed_copy"].is_null() && answer["workflows"] == Value::Array(vec![]));

    // Allowed to see every workflow, they do.
    grant(tenant.id, &outsider, PermissionName::ViewAnyWorkflow).await?;
    let answer: Value = check(&outsider, ORIGINAL).await.assert_ok().json();
    assert_eq!(answer["workflows"][0]["id"], workflow.id.to_string());

    Ok(())
}

#[laravel::test]
async fn another_organizations_workflows_stay_out_of_sight(app: Application) -> laravel::Result<()> {
    let theirs = Tenant::factory().create().await?;
    let their_owner = member_of(&theirs).await?;
    approved(&theirs, &their_owner, WorkflowStatus::Approved).await?;

    let ours = Tenant::factory().create().await?;
    let admin = member_of(&ours).await?;
    grant(ours.id, &admin, PermissionName::ViewAnyWorkflow).await?;

    let answer: Value = app
        .get(format!("/verifications/{SIGNED}"))
        .header("Host", &ours.domain)
        .acting_as(&admin)
        .await
        .assert_ok()
        .json();
    // Still a signed copy Paperless issued, but whose isn't said.
    assert!(answer["signed_copy"].is_object());
    assert_eq!(answer["workflows"], Value::Array(vec![]));

    Ok(())
}

#[laravel::test]
async fn a_workflow_that_wasnt_approved_has_no_signed_copy_to_confirm(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let workflow = approved(&tenant, &owner, WorkflowStatus::Approved).await?;
    workflow.versioned_update().status(WorkflowStatus::Recalled).await?;

    app.get(format!("/verify/{SIGNED}"))
        .await
        .assert_ok()
        .assert_json_path_where("signed_copy", |found: Value| found.is_null());

    Ok(())
}

#[laravel::test]
async fn a_sealed_copys_answer_says_whose_seal_it_carries(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let workflow = approved(&tenant, &owner, WorkflowStatus::Approved).await?;

    // Made before copies were sealed.
    let answer: Value = app.get(format!("/verify/{SIGNED}")).await.assert_ok().json();
    assert!(answer["signed_copy"]["seal"].is_null());

    let seal = serde_json::json!({ "signer": "Paperless", "certificate_sha256": "c".repeat(64) });
    let metadata = serde_json::json!({ "sha256": SIGNED, "seal": seal });
    DocumentWorkflowAuditLog::factory()
        .for_(DocumentWorkflowAuditLog::document_workflow, &workflow)
        .state(move |log, _| {
            log.action("workflow.signed_document_created")
                .metadata(Some(metadata.clone()))
        })
        .create()
        .await?;

    let answer: Value = app.get(format!("/verify/{SIGNED}")).await.assert_ok().json();
    assert_eq!(answer["signed_copy"]["seal"], seal);
    let answer: Value = app
        .get(format!("/verifications/{SIGNED}"))
        .header("Host", &tenant.domain)
        .acting_as(&owner)
        .await
        .assert_ok()
        .json();
    assert_eq!(answer["signed_copy"]["seal"], seal);

    Ok(())
}
