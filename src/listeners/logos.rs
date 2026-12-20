use laravel::event::{Event, listener};
use laravel::storage;

use crate::events::logos::{LogoProcessed, LogoUploaded};
use crate::messages::Message;
use crate::models::{Document, DocumentKind, Tenant};
use crate::sandbox::{Inspector, Kind};

pub const MAX_LOGO_BYTES: i64 = 1024 * 1024;

/// The image types a logo may be, by their content type. SVG isn't one: it can carry scripts.
pub const LOGO_TYPES: [&str; 5] = ["image/png", "image/jpeg", "image/gif", "image/webp", "image/bmp"];

/// Makes an uploaded logo the organization's, once it's shown to really be a small image of the
/// type it was declared as.
///
/// The browser uploads straight to storage, so this is the first time the app sees the file.
#[listener(queued, tries = 3)]
pub async fn use_uploaded_logo(event: Event<LogoUploaded>) -> laravel::Result<()> {
    // The event carries only the document's id; its file is checked to be in its organization's folder.
    let Some(document) = Document::unscoped().find(event.document_id).await? else {
        return Ok(());
    };

    let Some(user_id) = document.created_by_user_id else {
        return Ok(());
    };

    let tenant = Tenant::find_or_fail(document.tenant_id).await?;

    // A retry after the logo was set has nothing left to do.
    if document.kind != DocumentKind::Logo
        || document.deleted_at.is_some()
        || tenant.logo_document_id == Some(document.id)
    {
        return Ok(());
    }

    // Read from storage by its key, which must be in its organization's folder.
    document.ensure_stored_in_its_folder()?;

    if let Some(reason) = refusal(&document).await? {
        // Changed since it was loaded: fail, so the retry looks at it again.
        if document.versioned_update().deleted_at(Some(laravel::now())).await? == 0 {
            return Err(laravel::Error::msg("The logo changed while it was being checked."));
        }

        storage::delete(&document.storage_key).await?;

        Message::error(&reason)
            .title(crate::tr!("organization.logoNotSaved"))
            .send_to(user_id)
            .await?;

        return LogoProcessed {
            user_id,
            saved: false,
            reason: Some(reason),
        }
        .dispatch()
        .await;
    }

    tenant.use_logo(document.id, user_id).await?;

    Message::info(crate::tr!("organization.sLogoIsUpdated", tenant = tenant.name))
        .send_to(user_id)
        .await?;

    LogoProcessed {
        user_id,
        saved: true,
        reason: None,
    }
    .dispatch()
    .await
}

/// Why the uploaded file can't be the logo, if it can't: it must be a small image of the type
/// it was declared as, and decode, within the size limits, in the upload sandbox.
async fn refusal(document: &Document) -> laravel::Result<Option<String>> {
    let not_a_small_image = || crate::tr!("organization.logosMustBeSmallImages");
    if document.size_bytes.is_none_or(|size| size > MAX_LOGO_BYTES) {
        return Ok(Some(not_a_small_image()));
    }

    let bytes = storage::get(&document.storage_key).await?;
    if bytes.len() as i64 > MAX_LOGO_BYTES || image_type(&bytes) != Some(document.content_type.as_str()) {
        return Ok(Some(not_a_small_image()));
    }

    let inspector = laravel::resolve::<Inspector>().await?;
    Ok(inspector.inspect(Kind::Logo, &bytes).await?.map(|reason| {
        crate::tr!(
            "organization.theLogoWasRefused",
            reason = crate::i18n::refusal(crate::i18n::current(), &reason)
        )
    }))
}

/// The image type `bytes` start like, from the signature every file of that type begins with.
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
        Some("image/webp")
    } else if bytes.starts_with(b"BM") {
        Some("image/bmp")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::image_type;

    #[test]
    fn images_are_told_apart_by_their_first_bytes() {
        assert_eq!(image_type(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(image_type(b"\xFF\xD8\xFF\xE0"), Some("image/jpeg"));
        assert_eq!(image_type(b"GIF89a"), Some("image/gif"));
        assert_eq!(image_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_type(b"BM...."), Some("image/bmp"));
        assert_eq!(image_type(br#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#), None);
        assert_eq!(image_type(b"%PDF-1.7"), None);
    }
}
