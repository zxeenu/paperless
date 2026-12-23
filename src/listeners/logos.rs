use laravel::event::{Event, listener};

use crate::events::logos::{LogoProcessed, LogoUploaded};
use crate::messages::Message;
use crate::models::{Document, DocumentKind, Tenant};
use crate::sandbox::Kind;
use crate::uploads;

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
        let title = crate::tr!("organization.logoNotSaved");
        return uploads::refuse_image(&document, user_id, "logo", title, reason).await;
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
    uploads::image_refusal(
        document,
        MAX_LOGO_BYTES,
        Kind::Logo,
        |bytes| uploads::image_type(bytes) == Some(document.content_type.as_str()),
        || crate::tr!("organization.logosMustBeSmallImages"),
        |reason| crate::tr!("organization.theLogoWasRefused", reason = reason),
    )
    .await
}
