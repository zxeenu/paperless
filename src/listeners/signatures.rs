use laravel::db;
use laravel::event::{Event, listener};
use laravel::model::create;

use crate::events::signatures::{SignatureProcessed, SignatureUploaded};
use crate::messages::Message;
use crate::models::{Document, DocumentKind, UserSignatureDocument};
use crate::sandbox::Kind;
use crate::uploads;

pub const MAX_SIGNATURE_BYTES: i64 = 1024 * 1024;

/// Makes an uploaded signature the user's own, once it's shown to really be a small PNG.
///
/// The browser uploads straight to storage, so this is the first time the app sees the file.
#[listener(queued, tries = 3)]
pub async fn link_uploaded_signature(event: Event<SignatureUploaded>) -> laravel::Result<()> {
    // The event carries only the document's id; its file is checked to be in its organization's folder.
    let Some(document) = Document::unscoped().find(event.document_id).await? else {
        return Ok(());
    };

    let Some(user_id) = document.created_by_user_id else {
        return Ok(());
    };

    // A retry after the link was made has nothing left to do.
    let already_linked = UserSignatureDocument::scoped(document.tenant_id)
        .filter(UserSignatureDocument::document_id.eq(document.id))
        .exists()
        .await?;

    if document.kind != DocumentKind::Signature || document.deleted_at.is_some() || already_linked {
        return Ok(());
    }

    // Read from storage by its key, which must be in its organization's folder.
    document.ensure_stored_in_its_folder()?;

    if let Some(reason) = refusal(&document).await? {
        let title = crate::tr!("signatures.signatureNotSaved");
        return uploads::refuse_image(&document, user_id, "signature", title, reason).await;
    }

    db::transaction(async |_| {
        // The old signature is kept for workflows that were already signed with it.
        UserSignatureDocument::scoped(document.tenant_id)
            .filter(UserSignatureDocument::user_id.eq(user_id) & UserSignatureDocument::deleted_at.is_null())
            .update()
            .deleted_at(Some(laravel::now()))
            .await?;

        create!(UserSignatureDocument {
            tenant_id: document.tenant_id,
            user_id: user_id,
            document_id: document.id,
        })
        .await?;

        Message::info(crate::tr!("signatures.yourSignatureIsSaved"))
            .send_to(user_id)
            .await?;

        SignatureProcessed {
            user_id,
            saved: true,
            reason: None,
        }
        .dispatch()
        .await
    })
    .await
}

/// Why the uploaded file can't be a signature, if it can't: it must be a PNG of 1 MB or less,
/// starting with its `IHDR` header chunk, and decode, within the size limits, in the upload sandbox.
async fn refusal(document: &Document) -> laravel::Result<Option<String>> {
    uploads::image_refusal(
        document,
        MAX_SIGNATURE_BYTES,
        Kind::Signature,
        |bytes| uploads::image_type(bytes) == Some("image/png") && bytes.get(12..16) == Some(b"IHDR".as_slice()),
        || crate::tr!("signatures.signaturesMustBeSmallPngs"),
        |reason| crate::tr!("signatures.theSignatureWasRefused", reason = reason),
    )
    .await
}
