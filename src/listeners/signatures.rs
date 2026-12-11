use laravel::db;
use laravel::event::{Event, listener};
use laravel::model::create;
use laravel::storage;

use crate::events::signatures::{SignatureProcessed, SignatureUploaded};
use crate::messages::Message;
use crate::models::{Document, DocumentKind, UserSignatureDocument};

pub const MAX_SIGNATURE_BYTES: i64 = 1024 * 1024;

/// Every PNG starts with these eight bytes, then its `IHDR` header chunk.
const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Makes an uploaded signature the user's own, once it's shown to really be a small PNG.
///
/// The browser uploads straight to storage, so this is the first time the app sees the file.
#[listener(queued, tries = 3)]
pub async fn link_uploaded_signature(event: Event<SignatureUploaded>) -> laravel::Result<()> {
    let Some(document) = Document::find(event.document_id).await? else {
        return Ok(());
    };

    let Some(user_id) = document.created_by_user_id else {
        return Ok(());
    };

    // A retry after the link was made has nothing left to do.
    let already_linked = UserSignatureDocument::query()
        .filter(UserSignatureDocument::document_id.eq(document.id))
        .exists()
        .await?;

    if document.kind != DocumentKind::Signature || document.deleted_at.is_some() || already_linked {
        return Ok(());
    }

    if !is_small_png(&document).await? {
        // Changed since it was loaded: fail, so the retry looks at it again.
        if document.versioned_update().deleted_at(Some(laravel::now())).await? == 0 {
            return Err(laravel::Error::msg("The signature changed while it was being checked."));
        }

        storage::delete(&document.storage_key).await?;

        let reason = "Signatures must be PNG images of 1 MB or less.";
        Message::error(reason)
            .title("Signature not saved")
            .send_to(user_id)
            .await?;

        return SignatureProcessed {
            user_id,
            saved: false,
            reason: Some(reason.to_string()),
        }
        .dispatch()
        .await;
    }

    db::transaction(async |_| {
        // The old signature is kept for workflows that were already signed with it.
        UserSignatureDocument::query()
            .filter(
                UserSignatureDocument::tenant_id.eq(document.tenant_id)
                    & UserSignatureDocument::user_id.eq(user_id)
                    & UserSignatureDocument::deleted_at.is_null(),
            )
            .update()
            .deleted_at(Some(laravel::now()))
            .await?;

        create!(UserSignatureDocument {
            tenant_id: document.tenant_id,
            user_id: user_id,
            document_id: document.id,
        })
        .await?;

        Message::info("Your signature is saved.").send_to(user_id).await?;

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

async fn is_small_png(document: &Document) -> laravel::Result<bool> {
    if document.size_bytes.is_none_or(|size| size > MAX_SIGNATURE_BYTES) {
        return Ok(false);
    }

    let bytes = storage::get(&document.storage_key).await?;

    Ok(bytes.len() as i64 <= MAX_SIGNATURE_BYTES
        && bytes.starts_with(&PNG_MAGIC)
        && bytes.get(12..16) == Some(b"IHDR".as_slice()))
}
