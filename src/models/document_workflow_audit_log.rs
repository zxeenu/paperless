use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::impersonation::current_impersonator_id;
use crate::models::{DocumentWorkflow, Tenant, TenantAlias, User, UserAlias};
use crate::origin::current_origin;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuditActorType {
    User,
    System,
}

#[tenant_owned]
#[model(hooks)]
pub struct DocumentWorkflowAuditLog {
    pub id: uuid::Uuid,
    pub tenant_id: uuid::Uuid,
    pub document_workflow_id: uuid::Uuid,

    #[default]
    pub actor_type: AuditActorType,
    pub user_id: Option<uuid::Uuid>,
    /// The real user, when `user_id` was being impersonated.
    pub impersonator_id: Option<uuid::Uuid>,

    pub action: String,

    pub subject_type: Option<String>,
    pub subject_id: Option<uuid::Uuid>,

    pub metadata: Option<serde_json::Value>,

    /// Who acted and for which organization, as they were called at the time: kept with the
    /// entry because names, emails and organizations can change later.
    pub actor_name: Option<String>,
    pub actor_email: Option<String>,
    pub impersonator_name: Option<String>,
    pub impersonator_email: Option<String>,
    pub tenant_name: Option<String>,
    pub tenant_domain: Option<String>,
    /// The same names in the other languages the organization used then, by language code
    /// (`{"dv": "…"}`); `None` when there were none.
    pub actor_aliases: Option<serde_json::Value>,
    pub impersonator_aliases: Option<serde_json::Value>,
    pub tenant_aliases: Option<serde_json::Value>,

    /// Where a person's action came from; `None` for Paperless's own entries.
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,

    pub created_at: Timestamp,

    #[belongs_to]
    pub document_workflow: BelongsTo<DocumentWorkflow>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to(foreign_key = "impersonator_id")]
    pub impersonator: BelongsTo<Option<User>>,
}

impl DocumentWorkflowAuditLog {
    /// Where a person's action came from, for showing: `From 203.0.113.4 · Mozilla/5.0 …`.
    pub fn origin(&self) -> Option<String> {
        let ip_address = self.ip_address.as_deref()?;
        Some(match self.user_agent.as_deref() {
            Some(agent) => format!("From {ip_address} · {agent}"),
            None => format!("From {ip_address}"),
        })
    }

    /// Who acted, as they were called then: `(name, email)`. `None` for Paperless itself. Needs
    /// `user` loaded for entries from before names were kept.
    pub fn actor(&self) -> Option<(String, String)> {
        if self.actor_type == AuditActorType::System {
            return None;
        }

        recorded(&self.actor_name, &self.actor_email)
            .or_else(|| self.user.as_ref().map(|user| (user.name.clone(), user.email.clone())))
    }

    /// Who was impersonating the actor, as they were called then. Needs `impersonator` loaded for
    /// entries from before names were kept.
    pub fn impersonated_by(&self) -> Option<(String, String)> {
        self.impersonator_id?;

        recorded(&self.impersonator_name, &self.impersonator_email).or_else(|| {
            self.impersonator
                .as_ref()
                .map(|user| (user.name.clone(), user.email.clone()))
        })
    }
}

impl DocumentWorkflowAuditLog {
    /// Records that `actor` did `action` to the workflow, with what it involved.
    pub async fn record(
        workflow: &DocumentWorkflow,
        actor: &User,
        action: &str,
        metadata: Option<serde_json::Value>,
    ) -> laravel::Result<Self> {
        create!(DocumentWorkflowAuditLog {
            document_workflow_id: workflow.id,
            tenant_id: workflow.tenant_id,
            actor_type: AuditActorType::User,
            user_id: Some(actor.id),
            action: action,
            subject_type: Some("document_workflow"),
            subject_id: Some(workflow.id),
            metadata: metadata,
        })
        .await
    }

    /// What the entry's metadata says, one line each, for the signed copy's audit trail and the
    /// approvals page: the level, a reason, how identity was confirmed, and what a draft edit or
    /// box placement changed.
    pub fn details(&self) -> Vec<String> {
        let Some(metadata) = &self.metadata else {
            return Vec::new();
        };
        let text = |value: &serde_json::Value| value.as_str().unwrap_or_default().to_string();
        let list = |key: &str| {
            metadata
                .get(key)
                .and_then(serde_json::Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let person = |entry: &serde_json::Value| format!("{} <{}>", text(&entry["name"]), text(&entry["email"]));
        let mut details = Vec::new();

        if let Some(name) = metadata.get("name") {
            match name {
                serde_json::Value::String(name) => details.push(format!("Named “{name}”")),
                changed => details.push(format!(
                    "Renamed from “{}” to “{}”",
                    text(&changed["from"]),
                    text(&changed["to"])
                )),
            }
        }
        if let Some(signatory) = metadata.get("signatory") {
            details.push(person(signatory));
        }
        if let Some(level) = metadata.get("level").and_then(serde_json::Value::as_i64) {
            details.push(format!("Level {level}"));
        }
        if let Some(reason) = metadata.get("reason").and_then(serde_json::Value::as_str) {
            details.push(format!("Reason: {reason}"));
        }
        match metadata
            .get("identity_confirmed_with")
            .and_then(serde_json::Value::as_str)
        {
            Some("two_factor") => details.push("Identity confirmed with a two-factor code".into()),
            Some("password") => details.push("Identity confirmed with their password".into()),
            _ => {}
        }
        for entry in list("typed") {
            details.push(format!("Typed “{}” on page {}", text(&entry["value"]), entry["page"]));
        }
        for level in list("level_signatories") {
            let names: Vec<String> = level["signatories"]
                .as_array()
                .into_iter()
                .flatten()
                .map(person)
                .collect();
            details.push(format!("{}: {}", text(&level["name"]), names.join(", ")));
        }
        if let Some(levels) = metadata.get("levels") {
            details.push(format!("Levels: {} → {}", levels["from"], levels["to"]));
        }
        for level in list("renamed_levels") {
            details.push(format!(
                "Level {} renamed from “{}” to “{}”",
                level["level"],
                text(&level["from"]),
                text(&level["to"])
            ));
        }
        for entry in list("added") {
            details.push(format!("Added {} to level {}", person(&entry), entry["level"]));
        }
        for entry in list("removed") {
            details.push(format!("Removed {} from level {}", person(&entry), entry["level"]));
        }
        for entry in list("moved") {
            details.push(format!(
                "Moved {} from level {} to level {}",
                person(&entry),
                entry["from"],
                entry["to"]
            ));
        }
        for entry in list("boxes") {
            details.push(format!(
                "{}: {} {} (was {})",
                person(&entry),
                entry["to"],
                if entry["to"] == 1 { "box" } else { "boxes" },
                entry["from"]
            ));
        }

        details
    }
}

fn recorded(name: &Option<String>, email: &Option<String>) -> Option<(String, String)> {
    Some((name.clone()?, email.clone()?))
}

impl Hooks for DocumentWorkflowAuditLog {
    async fn creating(log: &mut Draft<Self>) -> laravel::Result<()> {
        if log.get(DocumentWorkflowAuditLog::tenant_id).is_none()
            && let Some(&parent_id) = log.get(DocumentWorkflowAuditLog::document_workflow_id)
        {
            // An entry takes its organization from its workflow, so this is how it learns it.
            let tenant_id = DocumentWorkflow::unscoped().find_or_fail(parent_id).await?.tenant_id;
            log.set(DocumentWorkflowAuditLog::tenant_id, tenant_id);
        }

        if log.get(DocumentWorkflowAuditLog::actor_type) != Some(&AuditActorType::System)
            && log.get(DocumentWorkflowAuditLog::ip_address).is_none()
            && let Some(origin) = current_origin()
        {
            log.set(DocumentWorkflowAuditLog::ip_address, Some(origin.ip_address));
            log.set(DocumentWorkflowAuditLog::user_agent, origin.user_agent);
        }

        if log.get(DocumentWorkflowAuditLog::impersonator_id).is_none()
            && let Some(impersonator_id) = current_impersonator_id()
        {
            log.set(DocumentWorkflowAuditLog::impersonator_id, Some(impersonator_id));
        }

        if let Some(&Some(user_id)) = log.get(DocumentWorkflowAuditLog::user_id)
            && let Some(user) = User::find(user_id).await?
        {
            if let Some(&tenant_id) = log.get(DocumentWorkflowAuditLog::tenant_id) {
                log.set(
                    DocumentWorkflowAuditLog::actor_aliases,
                    UserAlias::recorded(user.id, tenant_id).await?,
                );
            }
            log.set(DocumentWorkflowAuditLog::actor_name, Some(user.name));
            log.set(DocumentWorkflowAuditLog::actor_email, Some(user.email));
        }
        if let Some(&Some(impersonator_id)) = log.get(DocumentWorkflowAuditLog::impersonator_id)
            && let Some(impersonator) = User::find(impersonator_id).await?
        {
            if let Some(&tenant_id) = log.get(DocumentWorkflowAuditLog::tenant_id) {
                log.set(
                    DocumentWorkflowAuditLog::impersonator_aliases,
                    UserAlias::recorded(impersonator.id, tenant_id).await?,
                );
            }
            log.set(DocumentWorkflowAuditLog::impersonator_name, Some(impersonator.name));
            log.set(DocumentWorkflowAuditLog::impersonator_email, Some(impersonator.email));
        }
        if let Some(&tenant_id) = log.get(DocumentWorkflowAuditLog::tenant_id)
            && let Some(tenant) = Tenant::find(tenant_id).await?
        {
            log.set(
                DocumentWorkflowAuditLog::tenant_aliases,
                TenantAlias::recorded(tenant.id).await?,
            );
            log.set(DocumentWorkflowAuditLog::tenant_name, Some(tenant.name));
            log.set(DocumentWorkflowAuditLog::tenant_domain, Some(tenant.domain));
        }

        Ok(())
    }
}

#[factory(DocumentWorkflowAuditLog)]
pub struct DocumentWorkflowAuditLogFactory;

impl DocumentWorkflowAuditLogFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<DocumentWorkflowAuditLog> {
        create!(DocumentWorkflowAuditLog {
            document_workflow: DocumentWorkflow::factory(),
            user: User::factory(),
            action: "workflow.created",
        })
    }

    pub fn system(self) -> Self {
        self.state(|log, _| log.actor_type(AuditActorType::System).user_id(None::<uuid::Uuid>))
    }
}
