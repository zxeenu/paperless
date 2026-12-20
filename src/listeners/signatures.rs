use laravel::db;
use laravel::event::{Event, listener};
use laravel::model::create;
use laravel::storage;

use crate::events::signatures::{SignatureProcessed, SignatureUploaded};
use crate::messages::Message;
use crate::models::{Document, DocumentKind, UserSignatureDocument};
use crate::sandbox::{Inspector, Kind};

pub const MAX_SIGNATURE_BYTES: i64 = 1024 * 1024;

/// Every PNG starts with these eight bytes, then its `IHDR` header chunk.
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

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
        // Changed since it was loaded: fail, so the retry looks at it again.
        if document.versioned_update().deleted_at(Some(laravel::now())).await? == 0 {
            return Err(laravel::Error::msg("The signature changed while it was being checked."));
        }

        storage::delete(&document.storage_key).await?;

        Message::error(&reason)
            .title(crate::tr!("signatures.signatureNotSaved"))
            .send_to(user_id)
            .await?;

        return SignatureProcessed {
            user_id,
            saved: false,
            reason: Some(reason),
        }
        .dispatch()
        .await;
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
/// and decode, within the size limits, in the upload sandbox.
async fn refusal(document: &Document) -> laravel::Result<Option<String>> {
    let not_a_small_png = || crate::tr!("signatures.signaturesMustBeSmallPngs");
    if document.size_bytes.is_none_or(|size| size > MAX_SIGNATURE_BYTES) {
        return Ok(Some(not_a_small_png()));
    }

    let bytes = storage::get(&document.storage_key).await?;
    if bytes.len() as i64 > MAX_SIGNATURE_BYTES
        || !bytes.starts_with(&PNG_MAGIC)
        || bytes.get(12..16) != Some(b"IHDR".as_slice())
    {
        return Ok(Some(not_a_small_png()));
    }

    let inspector = laravel::resolve::<Inspector>().await?;
    Ok(inspector.inspect(Kind::Signature, &bytes).await?.map(|reason| {
        crate::tr!(
            "signatures.theSignatureWasRefused",
            reason = crate::i18n::refusal(crate::i18n::current(), &reason)
        )
    }))
}
