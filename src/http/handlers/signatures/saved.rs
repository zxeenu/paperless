//! The signature a user has saved to sign with.

use laravel::db::sqlx::types::uuid;
use laravel::storage;
use laravel::time::ToSpan;
use serde::Serialize;

use crate::models::{Document, UserSignatureDocument};

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct SavedSignature {
    pub id: uuid::Uuid,
    /// A short-lived link to the PNG, for showing it.
    pub url: String,
    pub uploaded_at: String,
}

/// The user's current signature in the organization, if they've saved one.
pub async fn saved_signature(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<Option<SavedSignature>> {
    let Some(signature) = UserSignatureDocument::query()
        .filter(
            UserSignatureDocument::tenant_id.eq(tenant_id)
                & UserSignatureDocument::user_id.eq(user_id)
                & UserSignatureDocument::deleted_at.is_null(),
        )
        .order_by(UserSignatureDocument::created_at.desc())
        .first()
        .await?
    else {
        return Ok(None);
    };

    let document = Document::find_or_fail(signature.document_id).await?;

    Ok(Some(SavedSignature {
        id: signature.id,
        url: storage::temporary_url(&document.storage_key, 10.minutes()).await?,
        uploaded_at: signature.created_at.to_string(),
    }))
}
