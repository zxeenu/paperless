use laravel::db::sqlx::types::uuid;
use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::legal::{LegalDocument, LegalDocumentKind};
use crate::models::User;

/// Someone's agreement to one version of a legal document, with where it came from: the evidence
/// that they agreed. Never changed or removed.
#[model]
pub struct LegalAcceptance {
    pub id: uuid::Uuid,
    pub kind: LegalDocumentKind,
    /// The version's date, as its file is named.
    pub version: String,
    /// Of the English text they agreed to.
    pub sha256: String,
    pub user_id: uuid::Uuid,
    /// The organization they were joining or using when they agreed.
    pub tenant_id: Option<uuid::Uuid>,
    /// As they were called then, since names and emails change.
    pub user_name: String,
    pub user_email: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    /// When they agreed.
    pub created_at: Timestamp,
}

/// Where an agreement was made from, as the request showed it.
pub struct AcceptedFrom {
    pub tenant_id: Option<uuid::Uuid>,
    pub ip_address: String,
    pub user_agent: Option<String>,
}

impl AcceptedFrom {
    pub fn request(request: &laravel::http::Request, tenant_id: Option<uuid::Uuid>) -> Self {
        Self {
            tenant_id,
            ip_address: request.ip().to_string(),
            user_agent: request.header("user-agent").map(crate::text::clean_user_agent),
        }
    }
}

impl LegalAcceptance {
    /// Records that `user` agreed to each of `documents`, skipping any they already had.
    pub async fn record(user: &User, documents: &[&LegalDocument], from: &AcceptedFrom) -> laravel::Result<()> {
        for document in documents {
            let already = Self::query()
                .filter(Self::user_id.eq(user.id) & Self::sha256.eq(&document.sha256))
                .exists()
                .await?;
            if already {
                continue;
            }
            create!(LegalAcceptance {
                kind: document.kind,
                version: document.version.clone(),
                sha256: document.sha256.clone(),
                user_id: user.id,
                tenant_id: from.tenant_id,
                user_name: user.name.clone(),
                user_email: user.email.clone(),
                ip_address: Some(from.ip_address.clone()),
                user_agent: from.user_agent.clone(),
            })
            .await?;
        }
        Ok(())
    }
}
