//! The levels and signatories of a draft workflow, as the builder sends them, and as its audit
//! entries record them.

use std::collections::{HashMap, HashSet};

use laravel::db::sqlx::types::uuid;
use laravel::validation::{InvalidInput, Validate};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::models::dynamic_tenant_config::MAX_SLA_DAYS;
use crate::models::{DocumentWorkflowLevel, DocumentWorkflowParticipant, DynamicTenantConfig, TenantUser};

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
#[validate(authenticated)]
pub struct SaveWorkflowRequest {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, max_items(20))]
    pub levels: Vec<SaveWorkflowLevel>,
}

#[derive(Deserialize, Validate, laravel_openapi::schemars::JsonSchema)]
pub struct SaveWorkflowLevel {
    #[validate(required, max_length(255))]
    pub name: String,
    #[validate(required, max_items(50), distinct)]
    pub user_ids: Vec<uuid::Uuid>,
    /// Days its signatories have to decide once it's active, up to the organization's
    /// `workflows.max_sla_days`; left out or `null` for no limit.
    #[serde(default)]
    pub sla_days: Option<i16>,
}

/// Each level's SLA must be at least a day and within the organization's limit (`422` on the
/// level's `sla_days`).
pub async fn ensure_slas_fit(tenant_id: uuid::Uuid, levels: &[SaveWorkflowLevel]) -> laravel::Result<()> {
    let max = DynamicTenantConfig::max_sla_days(tenant_id)
        .await?
        .unwrap_or(MAX_SLA_DAYS);
    let mut errors = InvalidInput::new();

    for (index, level) in levels.iter().enumerate() {
        let field = format!("levels.{index}.sla_days");
        match level.sla_days {
            Some(days) if days < 1 => {
                errors.add(field, crate::tr!("workflows.giveAtLeast1"));
            }
            Some(days) if days > max => {
                errors.add(
                    field,
                    if max == 1 {
                        crate::tr!("workflows.giveAtMostOneDay")
                    } else {
                        crate::tr!("workflows.giveAtMostDays", max = max)
                    },
                );
            }
            _ => {}
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(())
}

/// Signatories must belong to the tenant and appear only once in the workflow.
pub async fn ensure_signatories_are_members(
    tenant_id: uuid::Uuid,
    levels: &[SaveWorkflowLevel],
) -> laravel::Result<()> {
    let user_ids: Vec<uuid::Uuid> = levels.iter().flat_map(|level| level.user_ids.iter().copied()).collect();

    let members: HashSet<uuid::Uuid> = TenantUser::query()
        .filter(TenantUser::tenant_id.eq(tenant_id) & TenantUser::user_id.is_in(&user_ids))
        .pluck(TenantUser::user_id)
        .await?
        .into_iter()
        .collect();

    let mut errors = InvalidInput::new();
    let mut seen = HashSet::new();

    for (level_index, level) in levels.iter().enumerate() {
        for (user_index, user_id) in level.user_ids.iter().enumerate() {
            let field = format!("levels.{level_index}.user_ids.{user_index}");

            if !members.contains(user_id) {
                errors.add(field, crate::tr!("workflows.thisSignatoryIsNot"));
            } else if !seen.insert(*user_id) {
                errors.add(field, crate::tr!("workflows.thisSignatoryIsAlready"));
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(())
}

/// A signatory as the audit log keeps them: as they were called at the time.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SignatorySnapshot {
    pub id: uuid::Uuid,
    pub name: String,
    pub email: String,
}

/// A level and its signatories, in order.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LevelSnapshot {
    pub level: i16,
    pub name: String,
    pub sla_days: Option<i16>,
    pub signatories: Vec<SignatorySnapshot>,
}

/// The draft's levels and signatories as they stand, for its audit entries.
pub async fn snapshot(tenant_id: uuid::Uuid, workflow_id: uuid::Uuid) -> laravel::Result<Vec<LevelSnapshot>> {
    let levels = DocumentWorkflowLevel::scoped(tenant_id)
        .filter(
            DocumentWorkflowLevel::document_workflow_id.eq(workflow_id) & DocumentWorkflowLevel::deleted_at.is_null(),
        )
        .order_by(DocumentWorkflowLevel::level.asc())
        .get()
        .await?;
    let level_ids: Vec<uuid::Uuid> = levels.iter().map(|level| level.id).collect();
    let participants = DocumentWorkflowParticipant::scoped(tenant_id)
        .filter(
            DocumentWorkflowParticipant::document_workflow_level_id.is_in(&level_ids)
                & DocumentWorkflowParticipant::deleted_at.is_null(),
        )
        .with(DocumentWorkflowParticipant::user)
        .order_by(DocumentWorkflowParticipant::created_at.asc())
        .get()
        .await?;

    Ok(levels
        .iter()
        .map(|level| LevelSnapshot {
            level: level.level,
            name: level.name.clone().unwrap_or_else(|| format!("Level {}", level.level)),
            sla_days: level.sla_days,
            signatories: participants
                .iter()
                .filter(|participant| participant.document_workflow_level_id == level.id)
                .map(|participant| SignatorySnapshot {
                    id: participant.user_id,
                    name: participant.user.name.clone(),
                    email: participant.user.email.clone(),
                })
                .collect(),
        })
        .collect())
}

/// What a draft edit changed, for its `workflow.updated` entry: the name, how many levels, level
/// names and SLAs, and who was added, removed or moved. `None` when nothing did.
pub fn changes(
    name_before: &str,
    name_after: &str,
    before: &[LevelSnapshot],
    after: &[LevelSnapshot],
) -> Option<serde_json::Value> {
    let placed = |levels: &[LevelSnapshot]| -> HashMap<uuid::Uuid, (SignatorySnapshot, i16)> {
        levels
            .iter()
            .flat_map(|level| {
                level
                    .signatories
                    .iter()
                    .map(move |signatory| (signatory.id, (signatory.clone(), level.level)))
            })
            .collect()
    };
    let (was, now) = (placed(before), placed(after));
    let entry = |signatory: &SignatorySnapshot, level: i16| json!({ "name": signatory.name, "email": signatory.email, "level": level });

    let mut added: Vec<_> = now
        .values()
        .filter(|(signatory, _)| !was.contains_key(&signatory.id))
        .map(|(signatory, level)| (*level, entry(signatory, *level)))
        .collect();
    let mut removed: Vec<_> = was
        .values()
        .filter(|(signatory, _)| !now.contains_key(&signatory.id))
        .map(|(signatory, level)| (*level, entry(signatory, *level)))
        .collect();
    let mut moved: Vec<_> = now
        .values()
        .filter_map(|(signatory, level)| {
            let (_, from) = was.get(&signatory.id)?;
            (from != level).then(|| {
                (
                    *level,
                    json!({ "name": signatory.name, "email": signatory.email, "from": from, "to": level }),
                )
            })
        })
        .collect();
    for list in [&mut added, &mut removed, &mut moved] {
        list.sort_by(|(a, x), (b, y)| a.cmp(b).then_with(|| x["name"].as_str().cmp(&y["name"].as_str())));
    }

    let renamed_levels: Vec<_> = before
        .iter()
        .zip(after)
        .filter(|(was, now)| was.name != now.name)
        .map(|(was, now)| json!({ "level": now.level, "from": was.name, "to": now.name }))
        .collect();

    let changed_slas: Vec<_> = before
        .iter()
        .zip(after)
        .filter(|(was, now)| was.sla_days != now.sla_days)
        .map(|(was, now)| json!({ "level": now.level, "from": was.sla_days, "to": now.sla_days }))
        .collect();

    let mut changes = serde_json::Map::new();
    if name_before != name_after {
        changes.insert("name".into(), json!({ "from": name_before, "to": name_after }));
    }
    if before.len() != after.len() {
        changes.insert("levels".into(), json!({ "from": before.len(), "to": after.len() }));
    }
    for (key, list) in [("added", added), ("removed", removed), ("moved", moved)] {
        if !list.is_empty() {
            changes.insert(key.into(), list.into_iter().map(|(_, entry)| entry).collect());
        }
    }
    if !renamed_levels.is_empty() {
        changes.insert("renamed_levels".into(), renamed_levels.into());
    }
    if !changed_slas.is_empty() {
        changes.insert("level_slas".into(), changed_slas.into());
    }

    (!changes.is_empty()).then(|| changes.into())
}
