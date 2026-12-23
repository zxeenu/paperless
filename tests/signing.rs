// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::active_content;
use app::features;
use app::models::{
    ConfigKey, Document, DocumentDownload, DocumentKind, DocumentWorkflow, DocumentWorkflowAuditLog,
    DocumentWorkflowField, DocumentWorkflowFieldValue, DocumentWorkflowLevel, DocumentWorkflowParticipant,
    DocumentWorkflowSigningAttempt, DynamicTenantConfig, IdentityConfirmation, NotificationDelivery, NotificationType,
    PermissionName, SigningSource, Tenant, TenantAlias, TenantUser, User, UserAlias, UserSignatureDocument,
    WorkflowFieldType, WorkflowStatus,
};
use app::signing::{self, Trigger, fonts};
use app::testing::{grant, pdf, pdf_with_active_content};
use laravel::feature::HasFeatures as _;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;
use sha2::{Digest, Sha256};

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A small, half-transparent PNG.
fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 4, 2);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[0, 0, 0, 255, 0, 0, 0, 0].repeat(4)).unwrap();
    writer.finish().unwrap();
    bytes
}

struct Approved {
    tenant: Tenant,
    owner: User,
    workflow: DocumentWorkflow,
    original: Document,
    original_bytes: Vec<u8>,
    signatory: User,
    signature: Document,
}

async fn member_of(tenant: &Tenant) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    TenantUser::factory()
        .for_tenant(tenant.id)
        .for_user(user.id)
        .create()
        .await?;

    Ok(user)
}

/// An approved workflow whose one signatory signed a signature box and a date box.
/// The text of the signed copy's page `page` as a reader copies it, each line ending in `\n`.
fn trail_text(pdf: &lopdf::Document, page: u32) -> String {
    pdf.extract_text(&[page]).unwrap().replace(" \n", "\n")
}

async fn approved_workflow() -> laravel::Result<Approved> {
    approved_workflow_of(pdf()).await
}

/// [`approved_workflow`], of a document that's `original_bytes`.
async fn approved_workflow_of(original_bytes: Vec<u8>) -> laravel::Result<Approved> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let signatory = member_of(&tenant).await?;

    let original_sha256 = sha256(&original_bytes);
    let original = Document::factory()
        .for_tenant(tenant.id)
        .uploaded_by(owner.id)
        .state({
            let sha256 = original_sha256.clone();
            move |document, _| document.original_filename("contract.pdf").sha256(Some(sha256.clone()))
        })
        .create()
        .await?;
    storage::put(&original.storage_key, original_bytes.clone()).await?;

    let image = png();
    let image_sha256 = sha256(&image);
    let signature = Document::factory()
        .for_tenant(tenant.id)
        .state({
            let sha256 = image_sha256.clone();
            move |document, _| document.kind(DocumentKind::Signature).sha256(Some(sha256.clone()))
        })
        .create()
        .await?;
    storage::put(&signature.storage_key, image).await?;
    let saved = UserSignatureDocument::factory()
        .for_(UserSignatureDocument::document, &signature)
        .for_(UserSignatureDocument::user, &signatory)
        .create()
        .await?;

    let workflow = DocumentWorkflow::factory()
        .started()
        .for_(DocumentWorkflow::original_document, &original)
        .for_(DocumentWorkflow::created_by_user, &owner.clone())
        .state(move |workflow, _| {
            workflow
                .status(WorkflowStatus::Approved)
                .original_document_sha256(Some(original_sha256.clone()))
        })
        .create()
        .await?;
    let level = DocumentWorkflowLevel::factory()
        .for_(DocumentWorkflowLevel::document_workflow, &workflow)
        .create()
        .await?;
    let participant = DocumentWorkflowParticipant::factory()
        .for_(DocumentWorkflowParticipant::document_workflow_level, &level)
        .for_(DocumentWorkflowParticipant::user, &signatory)
        .approved()
        .state(move |participant, _| {
            participant
                .user_signature_document_id(Some(saved.id))
                .user_signature_sha256(Some(image_sha256.clone()))
                .identity_confirmed_with(Some(IdentityConfirmation::TwoFactor))
        })
        .create()
        .await?;
    for kind in [WorkflowFieldType::Signature, WorkflowFieldType::Date] {
        DocumentWorkflowField::factory()
            .for_(DocumentWorkflowField::document_workflow_participant, &participant)
            .state(move |field, _| field.r#type(kind))
            .create()
            .await?;
    }

    Ok(Approved {
        tenant,
        owner,
        workflow,
        original,
        original_bytes,
        signatory,
        signature,
    })
}

#[laravel::test]
async fn the_signed_copy_carries_no_active_content(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    // Stored before uploads were cleaned, say.
    let approved = approved_workflow_of(pdf_with_active_content()).await?;

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let signed_pdf = lopdf::Document::load_mem(&storage::get(&signed.storage_key).await?).expect("it opens");
    assert!(active_content::find(&signed_pdf).is_empty());
    assert_eq!(signed_pdf.get_pages().len(), 2, "the page and the audit trail");

    Ok(())
}

#[laravel::test]
async fn approved_workflows_get_a_signed_copy(_app: Application) -> laravel::Result<()> {
    let disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let support = User::factory()
        .state(|user, _| user.name("Grace Hopper").email("grace@example.com"))
        .create()
        .await?;
    DocumentWorkflowAuditLog::factory()
        .for_(DocumentWorkflowAuditLog::document_workflow, &approved.workflow)
        .for_(DocumentWorkflowAuditLog::user, &approved.signatory)
        .state(move |log, _| log.action("participant.approved").impersonator_id(Some(support.id)))
        .create()
        .await?;

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let signed_bytes = storage::get(&signed.storage_key).await?;

    assert_eq!(signed.kind, DocumentKind::Signed);
    assert_eq!(signed.tenant_id, approved.tenant.id);
    assert_eq!(signed.original_filename, "contract-signed.pdf");
    assert_eq!(signed.content_type, "application/pdf");
    assert_eq!(signed.sha256.as_deref(), Some(sha256(&signed_bytes).as_str()));
    assert_eq!(workflow.signed_document_sha256, signed.sha256);

    // The signature is drawn on the page, and the date beside it.
    let pdf = lopdf::Document::load_mem(&signed_bytes).unwrap();
    let page = pdf.get_pages()[&1];
    assert_eq!(pdf.get_page_images(page).unwrap().len(), 1);
    let today = laravel::now().to_string().chars().take(10).collect::<String>();
    // The organization is on UTC, so its date box says so.
    assert!(fonts::page_text(&pdf, page).contains(&format!("{today} UTC\n")));

    // An audit trail follows the document's own page.
    let pages = pdf.get_pages();
    assert_eq!(pages.len(), 2);
    let trail = trail_text(&pdf, 2);
    for expected in [
        "Audit trail\n".to_string(),
        format!("{}\n", workflow.id),
        format!("{}\n", approved.original.id),
        format!("{}\n", approved.original.sha256.clone().unwrap()),
        format!("{} <{}>\n", approved.signatory.name, approved.signatory.email),
        format!("{} approved and signed\n", approved.signatory.name),
        "Done by Grace Hopper <grace@example.com>, impersonating them\n".to_string(),
        format!("{} ({})\n", approved.tenant.name, approved.tenant.domain),
        "1 / 1\n".to_string(),
    ] {
        assert!(trail.contains(&expected), "{expected} is missing from the trail");
    }

    // The original is untouched.
    assert_eq!(
        storage::get(&approved.original.storage_key).await?.to_vec(),
        approved.original_bytes
    );
    disk.assert_exists(&signed.storage_key).await;

    let logged = DocumentWorkflowAuditLog::query()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(workflow.id)
                & DocumentWorkflowAuditLog::action.eq("workflow.signed_document_created"),
        )
        .exists()
        .await?;
    assert!(logged);

    // The workflow's creator hears that it's ready.
    let told = NotificationDelivery::inbox(approved.tenant.id, approved.owner.id)
        .filter(NotificationDelivery::r#type.eq(NotificationType::SignedCopyReady))
        .count()
        .await?;
    assert_eq!(told, 1);

    // Running again keeps the first copy, and doesn't tell them again.
    signing::sign(workflow.id).await?;
    assert_eq!(
        DocumentWorkflow::find_or_fail(workflow.id).await?.signed_document_id,
        Some(signed.id)
    );
    assert_eq!(
        NotificationDelivery::inbox(approved.tenant.id, approved.owner.id)
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn a_changed_signature_image_is_not_stamped(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    storage::put(&approved.signature.storage_key, png().repeat(2)).await?;

    assert!(signing::sign(approved.workflow.id).await.is_err());
    assert_eq!(
        DocumentWorkflow::find_or_fail(approved.workflow.id)
            .await?
            .signed_document_id,
        None
    );

    Ok(())
}

#[laravel::test]
async fn a_changed_original_is_not_signed(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    storage::put(&approved.original.storage_key, pdf().repeat(2)).await?;

    assert!(signing::sign(approved.workflow.id).await.is_err());

    Ok(())
}

#[laravel::test]
async fn a_file_outside_its_organizations_folder_is_not_signed(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let other = Tenant::factory().create().await?;
    let key = Document::storage_key_for(other.id, "contract.pdf")?;
    storage::put(&key, approved.original_bytes.clone()).await?;
    approved.original.versioned_update().storage_key(key).await?;

    let error = signing::sign(approved.workflow.id)
        .await
        .expect_err("another organization's file");
    assert!(error.to_string().contains("outside its organization's folder"));
    assert!(
        DocumentWorkflow::find_or_fail(approved.workflow.id)
            .await?
            .signed_document_id
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn the_trail_says_how_each_signatory_confirmed_it_was_them(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let pdf = lopdf::Document::load_mem(&storage::get(&signed.storage_key).await?).unwrap();
    let trail = trail_text(&pdf, 2);

    assert!(trail.contains("Identity confirmed\n"));
    assert!(trail.contains("With a two-factor code\n"));

    Ok(())
}

#[laravel::test]
async fn the_trail_names_the_organization_as_the_history_recorded_it(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let mut tenant = approved.tenant.clone();
    tenant.update().name("Acme Ltd").domain("acme.test").await?;
    DocumentWorkflowAuditLog::factory()
        .for_(DocumentWorkflowAuditLog::document_workflow, &approved.workflow)
        .for_(DocumentWorkflowAuditLog::user, &approved.signatory)
        .state(|log, _| log.action("participant.approved"))
        .create()
        .await?;
    tenant.update().name("Acme Group").domain("acme-group.test").await?;

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let pdf = lopdf::Document::load_mem(&storage::get(&signed.storage_key).await?).unwrap();
    let trail = trail_text(&pdf, 2);

    assert!(trail.contains("Acme Ltd (acme.test)\n"));
    assert!(!trail.contains("Acme Group"));

    Ok(())
}

#[laravel::test]
async fn the_trail_shows_times_in_utc_and_the_organizations_timezone(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let mut tenant = approved.tenant.clone();
    tenant.update().timezone("Indian/Maldives").await?;
    let log = DocumentWorkflowAuditLog::factory()
        .for_(DocumentWorkflowAuditLog::document_workflow, &approved.workflow)
        .for_(DocumentWorkflowAuditLog::user, &approved.signatory)
        .state(|log, _| log.action("participant.approved"))
        .create()
        .await?;

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let pdf = lopdf::Document::load_mem(&storage::get(&signed.storage_key).await?).unwrap();
    let trail = trail_text(&pdf, 2);

    let utc = |at: &laravel::time::Timestamp| at.strftime("%Y-%m-%d %H:%M:%S UTC").to_string();
    let maldives = |at: &laravel::time::Timestamp| at.in_tz("Indian/Maldives").unwrap();
    assert!(
        trail.contains("Times are UTC, with the organization's time (Indian/Maldives) beside them."),
        "{trail}"
    );
    // Maldives is five hours ahead of UTC all year.
    assert!(trail.contains(&format!(
        "{} · {} Indian/Maldives\n",
        utc(&workflow.created_at),
        maldives(&workflow.created_at).strftime("%Y-%m-%d %H:%M:%S")
    )));
    assert!(trail.contains(&format!("{}\n", utc(&log.created_at))));
    assert!(trail.contains(&format!(
        "{}\n",
        maldives(&log.created_at).strftime("%Y-%m-%d %H:%M:%S +05:00")
    )));

    Ok(())
}

#[laravel::test]
async fn text_boxes_print_what_was_typed(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let participant = DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::user_id.eq(approved.signatory.id))
        .first_or_fail()
        .await?;
    let reference = DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &participant)
        .state(|field, _| field.r#type(WorkflowFieldType::Text))
        .create()
        .await?;
    // An optional box left empty stays empty.
    DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &participant)
        .optional()
        .state(|field, _| field.r#type(WorkflowFieldType::Text))
        .create()
        .await?;
    create!(DocumentWorkflowFieldValue {
        document_workflow_field_id: reference.id,
        value: "PO-2291 ޢަލީ",
    })
    .await?;

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let pdf = lopdf::Document::load_mem(&storage::get(&signed.storage_key).await?).unwrap();
    let page = fonts::page_text(&pdf, pdf.get_pages()[&1]);

    // Thaana reads back in the order it's drawn, right to left.
    let thaana: String = "ޢަލީ".chars().rev().collect();
    assert!(page.contains("PO-2291"), "{page}");
    assert!(page.contains(&thaana), "{page}");

    Ok(())
}

#[laravel::test]
async fn date_boxes_print_the_day_in_the_organizations_timezone_or_in_utc(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let mut tenant = approved.tenant.clone();
    tenant.update().timezone("Indian/Maldives").await?;
    let participant = DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::user_id.eq(approved.signatory.id))
        .first_or_fail()
        .await?;
    // 22:00 UTC on the 12th is 03:00 on the 13th in the Maldives.
    DocumentWorkflowParticipant::query()
        .filter(DocumentWorkflowParticipant::id.eq(participant.id))
        .update()
        .decision_at(Some(
            "2026-12-12T22:00:00Z".parse::<laravel::time::Timestamp>().unwrap(),
        ))
        .await?;
    DocumentWorkflowField::factory()
        .for_(DocumentWorkflowField::document_workflow_participant, &participant)
        .state(|field, _| field.r#type(WorkflowFieldType::DateUtc))
        .create()
        .await?;

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let pdf = lopdf::Document::load_mem(&storage::get(&signed.storage_key).await?).unwrap();
    let page = fonts::page_text(&pdf, pdf.get_pages()[&1]);

    assert!(page.contains("2026-12-13 +05\n"), "{page}");
    assert!(page.contains("2026-12-12 UTC\n"), "{page}");

    Ok(())
}

#[laravel::test]
async fn workflows_that_arent_approved_are_left_alone(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    approved
        .workflow
        .versioned_update()
        .status(WorkflowStatus::Rejected)
        .await?;

    signing::sign(approved.workflow.id).await?;

    assert_eq!(
        DocumentWorkflow::find_or_fail(approved.workflow.id)
            .await?
            .signed_document_id,
        None
    );

    Ok(())
}

#[laravel::test]
async fn people_who_may_download_the_original_download_the_signed_copy(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let outsider = member_of(&approved.tenant).await?;
    let link = |user: &User| {
        app.get(format!("/workflows/{}/signed-document/file", approved.workflow.id))
            .header("Host", &approved.tenant.domain)
            .acting_as(user)
    };

    // Not made yet.
    link(&approved.signatory).await.assert_not_found();

    signing::sign(approved.workflow.id).await?;
    let signed_id = DocumentWorkflow::find_or_fail(approved.workflow.id)
        .await?
        .signed_document_id
        .expect("the signed copy was made");
    let signed = Document::find_or_fail(signed_id).await?;

    link(&approved.signatory)
        .await
        .assert_ok()
        .assert_header("content-type", "application/pdf")
        .assert_header_contains("content-disposition", &signed.original_filename);
    link(&outsider).await.assert_forbidden();

    // Logged against the original, as its signed copy.
    let logged = DocumentDownload::query()
        .filter(DocumentDownload::original_document_id.eq(approved.workflow.original_document_id))
        .get()
        .await?;
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].document_id, signed.id);
    assert_eq!(logged[0].document_workflow_id, Some(approved.workflow.id));
    assert!(logged[0].is_signed_copy());
    assert_eq!(logged[0].filename, signed.original_filename);

    // The workflows list offers the signed copy.
    app.get("/workflows")
        .header("Host", &approved.tenant.domain)
        .acting_as(&approved.signatory)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("workflows.0.id", approved.workflow.id.to_string())
        .equals("workflows.0.signed", true)
        .equals("workflows.0.can.download", true);

    app.get(format!("/workflows/{}/approvals", approved.workflow.id))
        .header("Host", &approved.tenant.domain)
        .acting_as(&approved.signatory)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("workflow.signed_document.original_filename", "contract-signed.pdf")
        .equals("workflow.signed_document.sha256", signed.sha256.clone())
        .equals("workflow.document.id", approved.original.id.to_string())
        .equals("workflow.document.sha256", approved.original.sha256.clone())
        .equals("workflow.can.download", true)
        .equals("workflow.can.update", false);

    Ok(())
}

#[laravel::test]
async fn the_creator_or_a_permitted_member_retries_the_signed_copy(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let retrier = member_of(&approved.tenant).await?;
    grant(approved.tenant.id, &retrier, PermissionName::RetrySigning).await?;
    grant(approved.tenant.id, &retrier, PermissionName::ViewAnyWorkflow).await?;
    let retry = |user: &User| {
        app.post(format!("/workflows/{}/signed-document", approved.workflow.id))
            .header("Host", &approved.tenant.domain)
            .acting_as(user)
    };
    let approvals = |user: &User| {
        app.get(format!("/workflows/{}/approvals", approved.workflow.id))
            .header("Host", &approved.tenant.domain)
            .acting_as(user)
    };

    approvals(&approved.owner)
        .await
        .assert_inertia()
        .equals("workflow.can.retry_signing", true);
    approvals(&retrier)
        .await
        .assert_inertia()
        .equals("workflow.can.retry_signing", true);
    approvals(&approved.signatory)
        .await
        .assert_inertia()
        .equals("workflow.can.retry_signing", false);

    retry(&approved.signatory).await.assert_forbidden();
    assert_eq!(
        DocumentWorkflow::find_or_fail(approved.workflow.id)
            .await?
            .signed_document_id,
        None
    );

    retry(&retrier).await.assert_redirect();
    assert!(
        DocumentWorkflow::find_or_fail(approved.workflow.id)
            .await?
            .signed_document_id
            .is_some()
    );

    // Already made.
    retry(&approved.owner).await.assert_status(409);

    Ok(())
}

#[laravel::test]
async fn only_approved_workflows_are_retried(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    approved
        .workflow
        .versioned_update()
        .status(WorkflowStatus::Rejected)
        .await?;

    app.post(format!("/workflows/{}/signed-document", approved.workflow.id))
        .header("Host", &approved.tenant.domain)
        .acting_as(&approved.owner)
        .await
        .assert_status(409);

    Ok(())
}

fn queue_try(attempt: u32) -> Trigger {
    Trigger {
        source: SigningSource::Queue,
        attempt,
        will_retry: attempt < 3,
        requested_by: None,
    }
}

#[laravel::test]
async fn failed_tries_are_kept_and_the_last_one_gives_up(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    storage::put(&approved.original.storage_key, pdf().repeat(2)).await?;
    let failed_at = || async {
        app.get(format!("/workflows/{}/approvals", approved.workflow.id))
            .header("Host", &approved.tenant.domain)
            .acting_as(&approved.owner)
            .await
    };

    assert!(signing::attempt(approved.workflow.id, queue_try(1)).await.is_err());
    // The queue tries again, so it's still being made.
    failed_at()
        .await
        .assert_inertia()
        .equals("workflow.signing_failed_at", serde_json::Value::Null);

    assert!(signing::attempt(approved.workflow.id, queue_try(3)).await.is_err());
    let attempts = DocumentWorkflowSigningAttempt::query()
        .filter(DocumentWorkflowSigningAttempt::document_workflow_id.eq(approved.workflow.id))
        .get()
        .await?;
    assert_eq!(attempts.len(), 2);
    assert!(attempts.iter().all(|attempt| !attempt.succeeded && !attempt.will_retry));
    assert!(attempts.iter().all(|attempt| {
        attempt
            .error
            .as_deref()
            .unwrap_or_default()
            .contains("no longer matches")
    }));
    let page = failed_at().await;
    let inertia = page.assert_inertia();
    assert!(
        inertia
            .prop("workflow.signing_failed_at")
            .is_some_and(serde_json::Value::is_string)
    );

    let logged = DocumentWorkflowAuditLog::query()
        .filter(
            DocumentWorkflowAuditLog::document_workflow_id.eq(approved.workflow.id)
                & DocumentWorkflowAuditLog::action.eq("workflow.signed_document_failed"),
        )
        .first()
        .await?
        .expect("the history says it failed");
    assert!(
        logged.metadata.unwrap()["error"]
            .as_str()
            .unwrap()
            .contains("no longer matches")
    );

    Ok(())
}

#[laravel::test]
async fn a_successful_retry_ends_the_failure(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    storage::put(&approved.original.storage_key, pdf().repeat(2)).await?;
    assert!(signing::attempt(approved.workflow.id, queue_try(3)).await.is_err());

    storage::put(&approved.original.storage_key, approved.original_bytes.clone()).await?;
    app.post(format!("/workflows/{}/signed-document", approved.workflow.id))
        .header("Host", &approved.tenant.domain)
        .acting_as(&approved.owner)
        .await
        .assert_redirect();

    let latest = DocumentWorkflowSigningAttempt::query()
        .filter(DocumentWorkflowSigningAttempt::document_workflow_id.eq(approved.workflow.id))
        .order_by(DocumentWorkflowSigningAttempt::created_at.desc())
        .first()
        .await?
        .expect("the retry was kept");
    assert!(latest.succeeded);
    assert_eq!(latest.source, SigningSource::Retry);
    assert_eq!(latest.requested_by_user_id, Some(approved.owner.id));

    // The failure stays in the history but not in the signed copy's audit trail.
    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("made")).await?;
    let pdf = lopdf::Document::load_mem(&storage::get(&signed.storage_key).await?).unwrap();
    let trail: String = pdf.get_pages().keys().map(|&page| trail_text(&pdf, page)).collect();
    assert!(trail.contains("Audit trail\n"));
    assert!(!trail.contains("signed_document_failed"));

    app.get(format!("/workflows/{}/approvals", approved.workflow.id))
        .header("Host", &approved.tenant.domain)
        .acting_as(&approved.owner)
        .await
        .assert_inertia()
        .equals("workflow.signing_failed_at", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn the_daily_check_finds_approved_workflows_without_a_signed_copy(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    approved
        .workflow
        .versioned_update()
        .completed_at(Some(laravel::now()))
        .await?;

    // Approved moments ago: the queue may still be making it.
    app.command("signing:check").await.assert_successful();

    app.travel(20.minutes());
    app.command("signing:check")
        .await
        .assert_failed()
        .assert_error_output_contains("No signed copy of")
        .assert_error_output_contains("not attempted or still trying");

    app.command("signing:check --retry").await.assert_successful();
    assert!(
        DocumentWorkflow::find_or_fail(approved.workflow.id)
            .await?
            .signed_document_id
            .is_some()
    );
    let attempt = DocumentWorkflowSigningAttempt::query()
        .filter(DocumentWorkflowSigningAttempt::document_workflow_id.eq(approved.workflow.id))
        .first()
        .await?
        .expect("the retry was kept");
    assert_eq!(attempt.source, SigningSource::Check);

    app.command("signing:check").await.assert_successful();

    Ok(())
}

#[laravel::test]
async fn with_the_typeset_trail_the_copy_carries_one_trail_per_chosen_language(
    _app: Application,
) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let tenant = &approved.tenant;
    tenant.features().activate(features::typst_audit_trail).await?;
    for (key, value) in [
        (ConfigKey::ExtraLanguages, serde_json::json!(["dv"])),
        (ConfigKey::AuditTrailMode, serde_json::json!("both")),
        (ConfigKey::AuditTrailLanguage, serde_json::json!("dv")),
    ] {
        DynamicTenantConfig::set(tenant.id, key, value, approved.owner.id).await?;
    }
    // As if created under that setting.
    approved
        .workflow
        .versioned_update()
        .audit_trail_languages(laravel::db::Json(vec!["en".to_string(), "dv".to_string()]))
        .await?;
    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    // The organization dropping Dhivehi since: the workflow still keeps names in and writes the
    // trail in the languages it was saved with.
    DynamicTenantConfig::set(
        tenant.id,
        ConfigKey::AuditTrailMode,
        serde_json::json!("english"),
        approved.owner.id,
    )
    .await?;
    DynamicTenantConfig::set(
        tenant.id,
        ConfigKey::ExtraLanguages,
        serde_json::json!([]),
        approved.owner.id,
    )
    .await?;

    TenantAlias::set(tenant.id, "dv", Some("އެކްމީ")).await?;
    UserAlias::set(approved.signatory.id, "dv", Some("އޭޑާ")).await?;
    DocumentWorkflowAuditLog::factory()
        .for_(DocumentWorkflowAuditLog::document_workflow, &approved.workflow)
        .for_(DocumentWorkflowAuditLog::user, &approved.signatory)
        .state(|log, _| log.action("participant.approved"))
        .create()
        .await?;
    // Renamed since: the trail keeps the names from when it happened.
    UserAlias::set(approved.signatory.id, "dv", Some("އެލިސް")).await?;
    let pages = signing::trail_pages(&workflow, tenant, &approved.original, approved.original.sha256.as_ref()).await?;
    let signing::TrailPages::Typeset(trails) = &pages else {
        panic!("the typeset trail");
    };
    // Values in a right-to-left trail are set apart with direction isolates.
    let dhivehi = serde_json::to_string(&trails[1])?.replace(['\u{2068}', '\u{2069}'], "");
    assert_eq!(
        trails
            .iter()
            .map(|trail| (trail.language.as_str(), trail.rtl))
            .collect::<Vec<_>>(),
        [("en", false), ("dv", true)]
    );
    assert_eq!(trails[1].title, "އޮޑިޓް ޓްރެއިލް");
    assert!(dhivehi.contains("އޭޑާ ތާއީދުކޮށް ސޮއިކުރި"), "{dhivehi}");
    assert!(dhivehi.contains("އެކްމީ ("), "{dhivehi}");
    assert!(!dhivehi.contains("އެލިސް"), "{dhivehi}");
    assert!(serde_json::to_string(&trails[0])?.contains(&format!("{} approved and signed", approved.signatory.name)));

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let pdf = lopdf::Document::load_mem(&storage::get(&signed.storage_key).await?).unwrap();
    active_content::ensure_none(&pdf)?;
    // The document's page, then one page of each trail.
    assert_eq!(pdf.get_pages().len(), 3);
    let english = pdf.extract_text(&[2]).unwrap();
    assert!(english.starts_with("Audit trail"), "{english}");
    assert!(
        pdf.extract_text(&[3])
            .unwrap()
            .contains(&approved.workflow.id.to_string())
    );

    Ok(())
}

#[laravel::test]
async fn without_the_typeset_trail_the_copy_keeps_the_drawn_english_one(_app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    // On by default, so a platform admin turned it off.
    approved
        .tenant
        .features()
        .deactivate(features::typst_audit_trail)
        .await?;
    for (key, value) in [
        (ConfigKey::ExtraLanguages, serde_json::json!(["dv"])),
        (ConfigKey::AuditTrailMode, serde_json::json!("language")),
        (ConfigKey::AuditTrailLanguage, serde_json::json!("dv")),
    ] {
        DynamicTenantConfig::set(approved.tenant.id, key, value, approved.owner.id).await?;
    }

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let pdf = lopdf::Document::load_mem(&storage::get(&signed.storage_key).await?).unwrap();
    let trail = fonts::page_text(&pdf, pdf.get_pages()[&2]);

    assert!(trail.starts_with("Audit trail\n"), "{trail}");

    Ok(())
}

#[laravel::test]
async fn anyone_can_check_a_signed_copy_by_its_hash_and_the_trail_says_where(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let approved = approved_workflow().await?;
    let mut tenant = approved.tenant.clone();
    tenant.update().domain("acme.test").await?;

    signing::sign(approved.workflow.id).await?;

    let workflow = DocumentWorkflow::find_or_fail(approved.workflow.id).await?;
    let signed = Document::find_or_fail(workflow.signed_document_id.expect("the signed copy was made")).await?;
    let bytes = storage::get(&signed.storage_key).await?;
    let pdf = lopdf::Document::load_mem(&bytes).unwrap();
    let trail = trail_text(&pdf, 2);
    assert!(trail.contains("acme.test/verify"), "{trail}");

    // Without signing in, on any domain: a match, and nothing more than when it was approved.
    app.get(format!("/verify/{}", sha256(&bytes)))
        .await
        .assert_ok()
        .assert_json_path_where("signed_copy", |found: serde_json::Value| found.is_object());
    // The original isn't something Paperless issued.
    app.get(format!("/verify/{}", sha256(&approved.original_bytes)))
        .await
        .assert_ok()
        .assert_json_path_where("signed_copy", |found: serde_json::Value| found.is_null());

    Ok(())
}
