use laravel::db::sqlx::types::uuid;
use laravel::model::{Draft, Hooks, create, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde_json::Value;

use crate::impersonation::current_impersonator_id;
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
    /// Records that `actor_id` did `action` to the folder, under the name it has now.
    pub async fn record(
        folder: &Folder,
        actor_id: uuid::Uuid,
        action: &str,
        metadata: Option<Value>,
    ) -> laravel::Result<()> {
        create!(FolderLog {
            tenant_id: folder.tenant_id,
            folder_id: folder.id,
            actor_id: Some(actor_id),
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
            "folder.created" => "Folder created".to_string(),
            "folder.renamed" => "Renamed".to_string(),
            "folder.deleted" => "Folder deleted".to_string(),
            "sharing.updated" => "Sharing changed".to_string(),
            "owner.changed" => "Owner changed".to_string(),
            "document.added" => format!("Added {}", self.text("document").unwrap_or_default()),
            "document.removed" => format!("Took out {}", self.text("document").unwrap_or_default()),
            other => other.to_string(),
        }
    }

    /// What changed, one line each.
    pub fn details(&self) -> Vec<String> {
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        let text = |value: &Value| match value {
            Value::Bool(true) => "yes".to_string(),
            Value::Bool(false) => "no".to_string(),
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

        for (key, label) in [
            ("name", "Name"),
            ("visibility", "Who can see it"),
            ("show_workflows", "Shows workflows"),
            ("owner", "Owner"),
        ] {
            if let Some(change) = metadata.get(key) {
                details.push(format!("{label}: {} → {}", text(&change["from"]), text(&change["to"])));
            }
        }
        for name in names("shared") {
            details.push(format!("Shared with {name}"));
        }
        for name in names("unshared") {
            details.push(format!("No longer shared with {name}"));
        }
        for name in names("may_add") {
            details.push(format!("{name} may add documents"));
        }
        for name in names("may_not_add") {
            details.push(format!("{name} may no longer add documents"));
        }

        details
    }

    fn text(&self, key: &str) -> Option<String> {
        Some(self.metadata.as_ref()?.get(key)?.as_str()?.to_string())
    }
}

impl Hooks for FolderLog {
    async fn creating(log: &mut Draft<Self>) -> laravel::Result<()> {
        if log.get(FolderLog::impersonator_id).is_none()
            && let Some(impersonator_id) = current_impersonator_id()
        {
            log.set(FolderLog::impersonator_id, Some(impersonator_id));
        }

        if let Some(&Some(actor_id)) = log.get(FolderLog::actor_id)
            && let Some(actor) = User::find(actor_id).await?
        {
            log.set(FolderLog::actor_name, Some(actor.name));
            log.set(FolderLog::actor_email, Some(actor.email));
        }
        if let Some(&Some(impersonator_id)) = log.get(FolderLog::impersonator_id)
            && let Some(impersonator) = User::find(impersonator_id).await?
        {
            log.set(FolderLog::impersonator_name, Some(impersonator.name));
            log.set(FolderLog::impersonator_email, Some(impersonator.email));
        }

        Ok(())
    }
}
