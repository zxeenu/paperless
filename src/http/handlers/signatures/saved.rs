//! The signature a user has saved to sign with.

use laravel::db::sqlx::types::uuid;
use serde::Serialize;

use crate::http::handlers::signature_images;
use crate::models::UserSignatureDocument;

#[derive(Serialize, laravel_openapi::schemars::JsonSchema)]
pub struct SavedSignature {
    pub id: uuid::Uuid,
    /// The PNG, served by the app to its owner only.
    pub url: String,
    pub uploaded_at: String,
}

/// The user's current signature in the organization, if they've saved one.
pub async fn saved_signature(tenant_id: uuid::Uuid, user_id: uuid::Uuid) -> laravel::Result<Option<SavedSignature>> {
    let Some(signature) = UserSignatureDocument::scoped(tenant_id)
        .filter(UserSignatureDocument::user_id.eq(user_id) & UserSignatureDocument::deleted_at.is_null())
        .order_by(UserSignatureDocument::created_at.desc())
        .first()
        .await?
    else {
        return Ok(None);
    };

    Ok(Some(SavedSignature {
        id: signature.id,
        url: signature_images::show_action::path(&signature),
        uploaded_at: signature.created_at.to_string(),
    }))
}
