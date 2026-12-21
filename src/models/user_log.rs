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
            "account.updated" => crate::tr!("users.log.detailsChanged"),
            "aliases.updated" => crate::tr!("users.log.namesChanged"),
            "password.changed" => crate::tr!("users.log.passwordChanged"),
            "password.reset" => crate::tr!("users.log.passwordReset"),
            "password.reset_sent" => crate::tr!("users.log.resetSent"),
            "password.reset_link_created" => crate::tr!("users.log.resetLinkCreated"),
            "sign_in.disabled" => crate::tr!("users.log.signInDisabled"),
            "sign_in.enabled" => crate::tr!("users.log.signInEnabled"),
            "platform_admin.granted" => crate::tr!("users.log.madePlatformAdmin"),
            "platform_admin.removed" => crate::tr!("users.log.noLongerPlatformAdmin"),
            "membership.added" => crate::tr!("users.log.addedToOrganization"),
            "membership.removed" => crate::tr!("users.log.removedFromOrganization"),
            "membership.reactivated" => crate::tr!("users.log.reactivated"),
            "telegram.connected" => crate::tr!("users.log.telegramConnected"),
            "telegram.disconnected" => crate::tr!("users.log.telegramDisconnected"),
            "two_factor.enabled" => crate::tr!("users.log.twoFactorOn"),
            "two_factor.disabled" => crate::tr!("users.log.twoFactorOff"),
            "two_factor.reset" => crate::tr!("users.log.twoFactorReset"),
            "two_factor.recovery_codes_replaced" => crate::tr!("users.log.recoveryCodesReplaced"),
            "two_factor.wrong_codes" => crate::tr!("users.log.wrongCodes"),
            "two_factor.recovery_code_used" => crate::tr!("users.log.recoveryCodeUsed"),
            "role.assigned" => crate::tr!("users.log.roleAssigned", role = named("role")),
            "role.updated" => crate::tr!("users.log.roleUpdated", role = named("role")),
            "role.deleted" => crate::tr!("users.log.roleDeleted", role = named("role")),
            "permission.granted" => crate::tr!("users.log.permissionGranted", permission = named("permission")),
            "permission.updated" => crate::tr!("users.log.permissionUpdated", permission = named("permission")),
            "permission.deleted" => crate::tr!("users.log.permissionDeleted", permission = named("permission")),
            "upload.infected" => crate::tr!("users.log.uploadInfected"),
            other => other.to_string(),
        }
    }

    /// What changed, one line each: each field's old and new value, and anything else recorded.
    pub fn details(&self) -> Vec<String> {
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        let shown = |value: &Value| match value {
            Value::Null => crate::tr!("users.log.none"),
            Value::Bool(true) => crate::tr!("users.log.yes"),
            Value::Bool(false) => crate::tr!("users.log.no"),
            Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        let mut details = Vec::new();

        if let Some(Value::Object(changes)) = metadata.get("changes") {
            for (field, change) in changes {
                details.push(crate::tr!(
                    "users.log.change",
                    field = label(field),
                    from = shown(&change["from"]),
                    to = shown(&change["to"]),
                ));
            }
        }
        for key in ["expires_at", "username", "by", "restored", "file", "malware"] {
            if let Some(value) = metadata.get(key).filter(|value| !value.is_null()) {
                details.push(crate::tr!("users.log.value", field = label(key), value = shown(value)));
            }
        }

        details
    }

    fn text(&self, key: &str) -> Option<String> {
        Some(self.metadata.as_ref()?.get(key)?.as_str()?.to_string())
    }
}

fn label(field: &str) -> String {
    match field {
        "name" => crate::tr!("users.log.name"),
        "email" => crate::tr!("users.log.email"),
        "expires_at" => crate::tr!("users.log.expires"),
        "active" => crate::tr!("users.log.active"),
        "username" => "Telegram".to_string(),
        "by" => crate::tr!("users.log.by"),
        "restored" => crate::tr!("users.log.restored"),
        "file" => crate::tr!("users.log.file"),
        "malware" => crate::tr!("users.log.found"),
        other => other.to_string(),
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
