use app::models::{
    Document, DocumentKind, DocumentWorkflow, DocumentWorkflowAuditLog, DocumentWorkflowField, DocumentWorkflowLevel,
    DocumentWorkflowParticipant, PermissionName, Tenant, TenantUser, User, UserSignatureDocument, WorkflowFieldType,
    WorkflowStatus,
};
use app::signing;
use app::testing::grant;
use laravel::storage;
use laravel::testing::prelude::*;
use lopdf::{Dictionary, Object, Stream, dictionary};
use sha2::{Digest, Sha256};

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A one-page, A4 PDF.
fn pdf() -> Vec<u8> {
    let mut document = lopdf::Document::with_version("1.5");
    let pages_id = document.new_object_id();
    let content = document.add_object(Stream::new(Dictionary::new(), b"BT ET".to_vec()));
    let page_id = document.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content,
        "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
    });
    document.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1 }),
    );
    let catalog = document.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    document.trailer.set("Root", catalog);

    let mut bytes = Vec::new();
    document.save_to(&mut bytes).unwrap();
    bytes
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
async fn approved_workflow() -> laravel::Result<Approved> {
    let tenant = Tenant::factory().create().await?;
    let owner = member_of(&tenant).await?;
    let signatory = member_of(&tenant).await?;

    let original_bytes = pdf();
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
    assert!(String::from_utf8_lossy(&pdf.get_page_content(page)).contains(&format!("({today}) Tj")));

    // An audit trail follows the document's own page.
    let pages = pdf.get_pages();
    assert_eq!(pages.len(), 2);
    let trail = String::from_utf8_lossy(&pdf.get_page_content(pages[&2])).into_owned();
    for expected in [
        "(Audit trail) Tj".to_string(),
        format!("({}) Tj", workflow.id),
        format!("({}) Tj", approved.original.id),
        format!("({}) Tj", approved.original.sha256.clone().unwrap()),
        format!("({} <{}>) Tj", approved.signatory.name, approved.signatory.email),
        format!("({} approved and signed) Tj", approved.signatory.name),
        "(Done by Grace Hopper <grace@example.com>, impersonating them) Tj".to_string(),
        "(Page 1 of 1) Tj".to_string(),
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

    // Running again keeps the first copy.
    signing::sign(workflow.id).await?;
    assert_eq!(
        DocumentWorkflow::find_or_fail(workflow.id).await?.signed_document_id,
        Some(signed.id)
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
        app.get(format!(
            "/workflows/{}/signed-document/download-link",
            approved.workflow.id
        ))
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
        .assert_json_path_where("url", |url: String| url.contains(&signed.storage_key));
    link(&outsider).await.assert_forbidden();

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
