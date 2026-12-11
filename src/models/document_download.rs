use laravel::db::sqlx::types::uuid;
use laravel::model::{Draft, Hooks, create, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::impersonation::current_impersonator_id;
use crate::models::{Document, User};
use crate::origin::current_origin;

/// Whether a file was shown in the browser or saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DownloadAction {
    Opened,
    Downloaded,
}

impl From<bool> for DownloadAction {
    /// `Downloaded` when the file was asked for to save, `Opened` otherwise.
    fn from(download: bool) -> Self {
        if download {
            DownloadAction::Downloaded
        } else {
            DownloadAction::Opened
        }
    }
}

impl DownloadAction {
    fn as_str(self) -> &'static str {
        match self {
            DownloadAction::Opened => "opened",
            DownloadAction::Downloaded => "downloaded",
        }
    }
}

/// One time someone opened or downloaded a document, a signed copy or their saved signature's
/// image (logged against the image itself), never changed or removed:
/// who (and who was impersonating them), from where and when. Names are kept as they were then.
#[model(hooks)]
pub struct DocumentDownload {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    /// The file that went out: the original, or a signed copy.
    pub document_id: uuid::Uuid,
    /// The original it belongs to.
    pub original_document_id: uuid::Uuid,
    /// For a signed copy, its workflow.
    pub document_workflow_id: Option<uuid::Uuid>,

    pub user_id: Option<uuid::Uuid>,
    pub impersonator_id: Option<uuid::Uuid>,
    pub user_name: Option<String>,
    pub user_email: Option<String>,
    pub impersonator_name: Option<String>,
    pub filename: String,

    /// `opened` or `downloaded`.
    pub action: String,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,

    pub created_at: Timestamp,
}

impl DocumentDownload {
    /// Records `user` getting `file`, which is `original` or one of its signed copies.
    pub async fn record(
        user: &User,
        file: &Document,
        original: &Document,
        workflow_id: Option<uuid::Uuid>,
        action: DownloadAction,
    ) -> laravel::Result<()> {
        create!(DocumentDownload {
            tenant_id: file.tenant_id,
            document_id: file.id,
            original_document_id: original.id,
            document_workflow_id: workflow_id,
            user_id: Some(user.id),
            user_name: Some(user.name.clone()),
            user_email: Some(user.email.clone()),
            filename: file.original_filename.clone(),
            action: action.as_str(),
        })
        .await
        .map(|_| ())
    }

    /// Whether it was a signed copy rather than the original.
    pub fn is_signed_copy(&self) -> bool {
        self.document_id != self.original_document_id
    }
}

impl Hooks for DocumentDownload {
    async fn creating(download: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(impersonator_id) = current_impersonator_id() {
            download.set(DocumentDownload::impersonator_id, Some(impersonator_id));
            if let Some(impersonator) = User::find(impersonator_id).await? {
                download.set(DocumentDownload::impersonator_name, Some(impersonator.name));
            }
        }

        if let Some(origin) = current_origin() {
            download.set(DocumentDownload::ip_address, Some(origin.ip_address));
            download.set(DocumentDownload::user_agent, origin.user_agent);
        }

        Ok(())
    }
}
