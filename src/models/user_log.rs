use laravel::db::sqlx::types::uuid;
use laravel::model::{Draft, Hooks, create, model};
use laravel::time::Timestamp;
use serde_json::Value;

use crate::impersonation::current_impersonator_id;
use crate::models::{Tenant, User};

/// One change to a person's account, never changed or removed: who made it (and who was
/// impersonating them), in which organization, what changed, and when. Names are kept as they
/// were then.
#[model(hooks)]
pub struct UserLog {
    pub id: uuid::Uuid,
    /// The account it's about.
    pub user_id: uuid::Uuid,
    /// The organization it happened in; `None` for the account itself.
    pub tenant_id: Option<uuid::Uuid>,
    /// Who did it; `None` when the system did, or the account is gone.
    pub actor_id: Option<uuid::Uuid>,
    /// The real person, when `actor_id` was being impersonated.
    pub impersonator_id: Option<uuid::Uuid>,

    pub actor_name: Option<String>,
    pub actor_email: Option<String>,
    pub impersonator_name: Option<String>,
    pub impersonator_email: Option<String>,
    pub tenant_name: Option<String>,

    /// Such as `account.updated` or `role.assigned`.
    pub action: String,
    pub metadata: Option<Value>,

    pub created_at: Timestamp,
}

impl UserLog {
    /// Records a change to `user_id`'s account by `actor_id`, in `tenant_id` when it happened in
    /// an organization.
    pub async fn record(
        user_id: uuid::Uuid,
        tenant_id: Option<uuid::Uuid>,
        actor_id: Option<uuid::Uuid>,
        action: &str,
        metadata: Option<Value>,
    ) -> laravel::Result<()> {
        create!(UserLog {
            user_id: user_id,
            tenant_id: tenant_id,
            actor_id: actor_id,
            action: action,
            metadata: metadata,
        })
        .await
        .map(|_| ())
    }

    /// Records a change to `user`'s name or email, if either changed, before it's saved.
    pub async fn record_details(
        user: &User,
        name: &str,
        email: &str,
        tenant_id: Option<uuid::Uuid>,
        actor_id: uuid::Uuid,
    ) -> laravel::Result<()> {
        let mut changes = serde_json::Map::new();
        if let Some(changed) = change(&user.name.as_str(), &name) {
            changes.insert("name".to_string(), changed);
        }
        if let Some(changed) = change(&user.email.as_str(), &email) {
            changes.insert("email".to_string(), changed);
        }
        if changes.is_empty() {
            return Ok(());
        }

        Self::record(
            user.id,
            tenant_id,
            Some(actor_id),
            "account.updated",
            Some(serde_json::json!({ "changes": changes })),
        )
        .await
    }

    /// What happened, in a few words.
    pub fn summary(&self) -> String {
        let named = |key: &str| self.text(key).unwrap_or_default();
        match self.action.as_str() {
            "account.updated" => "Details changed".to_string(),
            "aliases.updated" => "Names in other languages changed".to_string(),
            "password.changed" => "Password changed".to_string(),
            "password.reset" => "Password reset".to_string(),
            "password.reset_sent" => "Password reset link emailed".to_string(),
            "password.reset_link_created" => "Password reset link created".to_string(),
            "sign_in.disabled" => "Sign-in disabled".to_string(),
            "sign_in.enabled" => "Sign-in enabled again".to_string(),
            "platform_admin.granted" => "Made a platform admin".to_string(),
            "platform_admin.removed" => "No longer a platform admin".to_string(),
            "membership.added" => "Added to the organization".to_string(),
            "membership.removed" => "Removed from the organization".to_string(),
            "membership.reactivated" => "Reactivated in the organization".to_string(),
            "telegram.connected" => "Telegram connected".to_string(),
            "telegram.disconnected" => "Telegram disconnected".to_string(),
            "two_factor.enabled" => "Two-factor sign-in turned on".to_string(),
            "two_factor.disabled" => "Two-factor sign-in turned off".to_string(),
            "two_factor.reset" => "Two-factor sign-in reset".to_string(),
            "two_factor.recovery_codes_replaced" => "New recovery codes made".to_string(),
            "two_factor.wrong_codes" => "Several wrong sign-in codes after the right password".to_string(),
            "two_factor.recovery_code_used" => "Signed in with a recovery code".to_string(),
            "role.assigned" => format!("Given the {} role", named("role")),
            "role.updated" => format!("{} role changed", named("role")),
            "role.deleted" => format!("{} role taken away", named("role")),
            "permission.granted" => format!("Granted {}", named("permission")),
            "permission.updated" => format!("{} grant changed", named("permission")),
            "permission.deleted" => format!("{} grant taken away", named("permission")),
            "upload.infected" => "Uploaded a file with malware".to_string(),
            other => other.to_string(),
        }
    }

    /// What changed, one line each: each field's old and new value, and anything else recorded.
    pub fn details(&self) -> Vec<String> {
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        let shown = |value: &Value| match value {
            Value::Null => "none".to_string(),
            Value::Bool(true) => "yes".to_string(),
            Value::Bool(false) => "no".to_string(),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let mut details = Vec::new();

        if let Some(Value::Object(changes)) = metadata.get("changes") {
            for (field, change) in changes {
                details.push(format!(
                    "{}: {} → {}",
                    label(field),
                    shown(&change["from"]),
                    shown(&change["to"])
                ));
            }
        }
        for key in ["expires_at", "username", "by", "restored", "file", "malware"] {
            if let Some(value) = metadata.get(key).filter(|value| !value.is_null()) {
                details.push(format!("{}: {}", label(key), shown(value)));
            }
        }

        details
    }

    fn text(&self, key: &str) -> Option<String> {
        Some(self.metadata.as_ref()?.get(key)?.as_str()?.to_string())
    }
}

fn label(field: &str) -> &str {
    match field {
        "name" => "Name",
        "email" => "Email",
        "expires_at" => "Expires",
        "active" => "Active",
        "username" => "Telegram",
        "by" => "By",
        "restored" => "Restored",
        "file" => "File",
        "malware" => "Found",
        other => other,
    }
}

/// A field's old and new value for `metadata.changes`, or `None` when it didn't change.
pub fn change<T: PartialEq + serde::Serialize>(from: &T, to: &T) -> Option<Value> {
    (from != to).then(|| serde_json::json!({ "from": from, "to": to }))
}

impl Hooks for UserLog {
    async fn creating(log: &mut Draft<Self>) -> laravel::Result<()> {
        if log.get(UserLog::impersonator_id).is_none()
            && let Some(impersonator_id) = current_impersonator_id()
        {
            log.set(UserLog::impersonator_id, Some(impersonator_id));
        }

        if let Some(&Some(actor_id)) = log.get(UserLog::actor_id)
            && let Some(actor) = User::find(actor_id).await?
        {
            log.set(UserLog::actor_name, Some(actor.name));
            log.set(UserLog::actor_email, Some(actor.email));
        }
        if let Some(&Some(impersonator_id)) = log.get(UserLog::impersonator_id)
            && let Some(impersonator) = User::find(impersonator_id).await?
        {
            log.set(UserLog::impersonator_name, Some(impersonator.name));
            log.set(UserLog::impersonator_email, Some(impersonator.email));
        }
        if let Some(&Some(tenant_id)) = log.get(UserLog::tenant_id)
            && let Some(tenant) = Tenant::find(tenant_id).await?
        {
            log.set(UserLog::tenant_name, Some(tenant.name));
        }

        Ok(())
    }
}
