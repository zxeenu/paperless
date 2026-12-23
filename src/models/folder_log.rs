use laravel::db::sqlx::types::uuid;
use laravel::model::{Draft, Hooks, create, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde_json::Value;

use crate::impersonation::impersonator;
use crate::models::{Folder, User};

/// One change to a folder, never changed or removed: who made it (and who was impersonating
/// them), what changed, and when. Names are kept as they were then.
#[tenant_owned]
#[model(hooks)]
pub struct FolderLog {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub folder_id: uuid::Uuid,
    /// Who did it; `None` when the system did.
    pub actor_id: Option<uuid::Uuid>,
    /// The real person, when `actor_id` was being impersonated.
    pub impersonator_id: Option<uuid::Uuid>,

    pub actor_name: Option<String>,
    pub actor_email: Option<String>,
    pub impersonator_name: Option<String>,
    pub impersonator_email: Option<String>,
    pub folder_name: String,

    /// Such as `folder.renamed` or `document.added`.
    pub action: String,
    pub metadata: Option<Value>,

    pub created_at: Timestamp,
}

impl FolderLog {
    /// Records that `actor` did `action` to the folder, under the name it has now.
    pub async fn record(folder: &Folder, actor: &User, action: &str, metadata: Option<Value>) -> laravel::Result<()> {
        create!(FolderLog {
            tenant_id: folder.tenant_id,
            folder_id: folder.id,
            actor_id: Some(actor.id),
            actor_name: Some(actor.name.as_str()),
            actor_email: Some(actor.email.as_str()),
            folder_name: folder.name.as_str(),
            action: action,
            metadata: metadata,
        })
        .await
        .map(|_| ())
    }

    /// What happened, in a few words.
    pub fn summary(&self) -> String {
        match self.action.as_str() {
            "folder.created" => crate::tr!("folders.history.created"),
            "folder.renamed" => crate::tr!("folders.history.renamed"),
            "folder.deleted" => crate::tr!("folders.history.deleted"),
            "sharing.updated" => crate::tr!("folders.history.sharingChanged"),
            "owner.changed" => crate::tr!("folders.history.ownerChanged"),
            "document.added" => crate::tr!(
                "folders.history.added",
                document = self.text("document").unwrap_or_default()
            ),
            "document.removed" => crate::tr!(
                "folders.history.tookOut",
                document = self.text("document").unwrap_or_default()
            ),
            other => other.to_string(),
        }
    }

    /// What changed, one line each.
    pub fn details(&self) -> Vec<String> {
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        let text = |value: &Value| match value {
            Value::Bool(true) => crate::tr!("folders.history.yes"),
            Value::Bool(false) => crate::tr!("folders.history.no"),
            Value::String(text) if text == "private" => crate::tr!("folders.history.private"),
            Value::String(text) if text == "organization" => crate::tr!("folders.history.organization"),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let names = |key: &str| -> Vec<String> {
            metadata
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(text)
                .collect()
        };
        let mut details = Vec::new();

        for (key, field) in [
            ("name", crate::tr!("folders.history.name")),
            ("visibility", crate::tr!("folders.history.visibility")),
            ("show_workflows", crate::tr!("folders.history.showWorkflows")),
            ("owner", crate::tr!("folders.history.owner")),
        ] {
            if let Some(change) = metadata.get(key) {
                details.push(crate::tr!(
                    "folders.history.change",
                    field = field,
                    from = text(&change["from"]),
                    to = text(&change["to"]),
                ));
            }
        }
        for name in names("shared") {
            details.push(crate::tr!("folders.history.sharedWith", name = name));
        }
        for name in names("unshared") {
            details.push(crate::tr!("folders.history.noLongerSharedWith", name = name));
        }
        for name in names("may_add") {
            details.push(crate::tr!("folders.history.mayAdd", name = name));
        }
        for name in names("may_not_add") {
            details.push(crate::tr!("folders.history.mayNoLongerAdd", name = name));
        }

        details
    }

    fn text(&self, key: &str) -> Option<String> {
        Some(self.metadata.as_ref()?.get(key)?.as_str()?.to_string())
    }
}

impl Hooks for FolderLog {
    async fn creating(log: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some((impersonator_id, impersonator)) =
            impersonator(log.get(FolderLog::impersonator_id).copied()).await?
        {
            log.set(FolderLog::impersonator_id, Some(impersonator_id));
            if let Some(impersonator) = impersonator {
                log.set(FolderLog::impersonator_name, Some(impersonator.name));
                log.set(FolderLog::impersonator_email, Some(impersonator.email));
            }
        }

        Ok(())
    }
}
