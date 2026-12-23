use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::{BelongsTo, Draft, Faker, Hooks, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use model_macros::tenant_owned;
use serde::{Deserialize, Serialize};

use crate::impersonation::impersonator;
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

    /// Records that `actor` did `action` to the workflow, with what it involved.
    pub async fn record(
        workflow: &DocumentWorkflow,
        actor: &User,
        action: &str,
        metadata: Option<serde_json::Value>,
    ) -> laravel::Result<Self> {
        Self::record_about(workflow, actor, action, "document_workflow", workflow.id, metadata).await
    }

    /// Records that `actor` did `action` in the workflow to its `subject_type` row `subject_id`,
    /// such as a level or a signatory.
    pub async fn record_about(
        workflow: &DocumentWorkflow,
        actor: &User,
        action: &str,
        subject_type: &str,
        subject_id: uuid::Uuid,
        metadata: Option<serde_json::Value>,
    ) -> laravel::Result<Self> {
        let languages = workflow.name_languages().await?;
        let tenant = Tenant::find(workflow.tenant_id).await?;
        let tenant_aliases = match &tenant {
            Some(tenant) => TenantAlias::recorded(tenant.id, &languages).await?,
            None => None,
        };

        create!(DocumentWorkflowAuditLog {
            document_workflow_id: workflow.id,
            tenant_id: workflow.tenant_id,
            actor_type: AuditActorType::User,
            user_id: Some(actor.id),
            action: action,
            subject_type: Some(subject_type),
            subject_id: Some(subject_id),
            metadata: metadata,
            actor_name: Some(actor.name.as_str()),
            actor_email: Some(actor.email.as_str()),
            actor_aliases: UserAlias::recorded(actor.id, &languages).await?,
            tenant_name: tenant.as_ref().map(|tenant| tenant.name.as_str()),
            tenant_domain: tenant.as_ref().map(|tenant| tenant.domain.as_str()),
            tenant_aliases: tenant_aliases,
        })
        .await
    }

    /// Records that Paperless itself did `action` in the workflow, to the `(subject_type,
    /// subject_id)` row if it was about one. The hook names the organization.
    pub async fn record_by_system(
        workflow: &DocumentWorkflow,
        action: &str,
        subject: Option<(&str, uuid::Uuid)>,
        metadata: serde_json::Value,
    ) -> laravel::Result<Self> {
        create!(DocumentWorkflowAuditLog {
            document_workflow_id: workflow.id,
            tenant_id: workflow.tenant_id,
            actor_type: AuditActorType::System,
            action: action,
            subject_type: subject.map(|(subject_type, _)| subject_type),
            subject_id: subject.map(|(_, subject_id)| subject_id),
            metadata: Some(metadata),
        })
        .await
    }

    /// What the entry's metadata says, one line each, for the signed copy's audit trail and the
    /// approvals page: the level, a reason, how identity was confirmed, and what a draft edit or
    /// box placement changed.
    pub fn details(&self) -> Vec<String> {
        self.details_in(&|english| english.to_string(), &crate::signing::wording::fill)
    }

    /// [`Self::details`], with each phrase written by `say` and `fill` from its English, `fill`
    /// putting the values in place of `{0}`, `{1}`…; for the signed copy's audit trail in another
    /// language.
    pub fn details_in(
        &self,
        say: &dyn Fn(&'static str) -> String,
        fill: &dyn Fn(&'static str, &[&str]) -> String,
    ) -> Vec<String> {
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
        let sla = |days: &serde_json::Value| match days.as_i64() {
            Some(1) => fill("{0} day", &["1"]),
            Some(days) => fill("{0} days", &[&days.to_string()]),
            None => say("no limit"),
        };
        let mut details = Vec::new();

        if let Some(name) = metadata.get("name") {
            match name {
                serde_json::Value::String(name) => details.push(fill("Named “{0}”", &[name])),
                changed => details.push(fill(
                    "Renamed from “{0}” to “{1}”",
                    &[&text(&changed["from"]), &text(&changed["to"])],
                )),
            }
        }
        if let Some(signatory) = metadata.get("signatory") {
            details.push(fill("{0}", &[&person(signatory)]));
        }
        if let Some(level) = metadata.get("level").and_then(serde_json::Value::as_i64) {
            details.push(fill("Level {0}", &[&level.to_string()]));
        }
        if let Some(deadline) = metadata
            .get("deadline_at")
            .and_then(serde_json::Value::as_str)
            .and_then(|deadline| deadline.parse::<Timestamp>().ok())
        {
            details.push(fill(
                "Deadline {0}",
                &[&deadline.strftime("%Y-%m-%d %H:%M UTC").to_string()],
            ));
        }
        if let Some(reason) = metadata.get("reason").and_then(serde_json::Value::as_str) {
            details.push(fill("Reason: {0}", &[reason]));
        }
        match metadata
            .get("identity_confirmed_with")
            .and_then(serde_json::Value::as_str)
        {
            Some("two_factor") => details.push(say("Identity confirmed with a two-factor code")),
            Some("password") => details.push(say("Identity confirmed with their password")),
            _ => {}
        }
        for entry in list("typed") {
            details.push(fill(
                "Typed “{0}” on page {1}",
                &[&text(&entry["value"]), &entry["page"].to_string()],
            ));
        }
        for level in list("level_signatories") {
            let names: Vec<String> = level["signatories"]
                .as_array()
                .into_iter()
                .flatten()
                .map(person)
                .collect();
            details.push(fill("{0}: {1}", &[&text(&level["name"]), &names.join(", ")]));
            if level.get("sla_days").is_some_and(|days| !days.is_null()) {
                details.push(fill(
                    "{0}: {1} to sign",
                    &[&text(&level["name"]), &sla(&level["sla_days"])],
                ));
            }
        }
        if let Some(levels) = metadata.get("levels") {
            details.push(fill(
                "Levels: {0} → {1}",
                &[&levels["from"].to_string(), &levels["to"].to_string()],
            ));
        }
        for level in list("renamed_levels") {
            details.push(fill(
                "Level {0} renamed from “{1}” to “{2}”",
                &[&level["level"].to_string(), &text(&level["from"]), &text(&level["to"])],
            ));
        }
        for level in list("level_slas") {
            details.push(fill(
                "Level {0}: time to sign changed from {1} to {2}",
                &[&level["level"].to_string(), &sla(&level["from"]), &sla(&level["to"])],
            ));
        }
        for entry in list("added") {
            details.push(fill(
                "Added {0} to level {1}",
                &[&person(&entry), &entry["level"].to_string()],
            ));
        }
        for entry in list("removed") {
            details.push(fill(
                "Removed {0} from level {1}",
                &[&person(&entry), &entry["level"].to_string()],
            ));
        }
        for entry in list("moved") {
            details.push(fill(
                "Moved {0} from level {1} to level {2}",
                &[&person(&entry), &entry["from"].to_string(), &entry["to"].to_string()],
            ));
        }
        for entry in list("boxes") {
            let phrase = if entry["to"] == 1 {
                "{0}: {1} box (was {2})"
            } else {
                "{0}: {1} boxes (was {2})"
            };
            details.push(fill(
                phrase,
                &[&person(&entry), &entry["to"].to_string(), &entry["from"].to_string()],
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
        if log.get(DocumentWorkflowAuditLog::actor_type) != Some(&AuditActorType::System)
            && log.get(DocumentWorkflowAuditLog::ip_address).is_none()
            && let Some(origin) = current_origin()
        {
            log.set(DocumentWorkflowAuditLog::ip_address, Some(origin.ip_address));
            log.set(DocumentWorkflowAuditLog::user_agent, origin.user_agent);
        }

        // `record_about` brings the actor's and organization's names, from what it was given.
        let named = log.get(DocumentWorkflowAuditLog::tenant_name).is_some();
        let impersonator = impersonator(log.get(DocumentWorkflowAuditLog::impersonator_id).copied()).await?;
        if named && impersonator.is_none() {
            return Ok(());
        }

        // An entry takes its organization from its workflow, and keeps names in the languages
        // the workflow's audit trail needs.
        let workflow = match log.get(DocumentWorkflowAuditLog::document_workflow_id) {
            Some(&parent_id) => Some(DocumentWorkflow::unscoped().find_or_fail(parent_id).await?),
            None => None,
        };
        if log.get(DocumentWorkflowAuditLog::tenant_id).is_none()
            && let Some(workflow) = &workflow
        {
            log.set(DocumentWorkflowAuditLog::tenant_id, workflow.tenant_id);
        }
        let languages = match &workflow {
            Some(workflow) => workflow.name_languages().await?,
            None => Vec::new(),
        };

        if let Some((impersonator_id, impersonator)) = impersonator {
            log.set(DocumentWorkflowAuditLog::impersonator_id, Some(impersonator_id));
            if let Some(impersonator) = impersonator {
                log.set(
                    DocumentWorkflowAuditLog::impersonator_aliases,
                    UserAlias::recorded(impersonator.id, &languages).await?,
                );
                log.set(DocumentWorkflowAuditLog::impersonator_name, Some(impersonator.name));
                log.set(DocumentWorkflowAuditLog::impersonator_email, Some(impersonator.email));
            }
        }
        if named {
            return Ok(());
        }
        if let Some(&Some(user_id)) = log.get(DocumentWorkflowAuditLog::user_id)
            && let Some(user) = User::find(user_id).await?
        {
            log.set(
                DocumentWorkflowAuditLog::actor_aliases,
                UserAlias::recorded(user.id, &languages).await?,
            );
            log.set(DocumentWorkflowAuditLog::actor_name, Some(user.name));
            log.set(DocumentWorkflowAuditLog::actor_email, Some(user.email));
        }
        if let Some(&tenant_id) = log.get(DocumentWorkflowAuditLog::tenant_id)
            && let Some(tenant) = Tenant::find(tenant_id).await?
        {
            log.set(
                DocumentWorkflowAuditLog::tenant_aliases,
                TenantAlias::recorded(tenant.id, &languages).await?,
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
