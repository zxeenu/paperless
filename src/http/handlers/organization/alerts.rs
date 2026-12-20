//! Organization alerts: problems an organization's admins must fix. Each is worked out from the
//! current state every time rather than stored, so it clears itself once fixed, and each is shown
//! only to those holding the permission its fix needs.

use std::collections::BTreeMap;

use laravel::db::sqlx::types::uuid;
use serde::Serialize;

use laravel::prelude::*;

use crate::http::handlers::users::{log_page, users_page};
use crate::http::handlers::workflows::approvals_page;
use crate::models::{Document, DocumentWorkflowParticipant, PermissionName, User};

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationAlert {
    /// Which problem it is, such as `stranded_workflows`.
    pub key: String,
    pub title: String,
    pub description: String,
    /// Where to fix it, one for each thing affected.
    pub links: Vec<OrganizationAlertLink>,
}

#[derive(Serialize, schemars::JsonSchema)]
pub struct OrganizationAlertLink {
    pub label: String,
    pub detail: String,
    pub href: String,
}

/// The organization's alerts that `viewer` may fix.
pub async fn organization_alerts(tenant_id: uuid::Uuid, viewer: &User) -> laravel::Result<Vec<OrganizationAlert>> {
    let mut alerts = Vec::new();

    if viewer
        .has_permission(tenant_id, PermissionName::ChangeOngoingSignatories)
        .await?
        && let Some(alert) = stranded_workflows(tenant_id).await?
    {
        alerts.push(alert);
    }

    if viewer.has_permission(tenant_id, PermissionName::ManageUsers).await?
        && let Some(alert) = recent_malware(tenant_id).await?
    {
        alerts.push(alert);
    }

    Ok(alerts)
}

/// How long a malware find stays among the alerts.
const MALWARE_ALERT_DAYS: i64 = 7;

/// Uploads quarantined for malware this past week, linked to each uploader's log: their computer
/// or account may be compromised.
async fn recent_malware(tenant_id: uuid::Uuid) -> laravel::Result<Option<OrganizationAlert>> {
    let found = Document::scoped(tenant_id)
        .filter(Document::quarantined_at.ge(laravel::now().minus(MALWARE_ALERT_DAYS.days())))
        .with(Document::created_by_user)
        .order_by(Document::quarantined_at.desc())
        .get()
        .await?;
    if found.is_empty() {
        return Ok(None);
    }

    let links: Vec<OrganizationAlertLink> = found
        .iter()
        .map(|document| {
            let uploader = document.created_by_user.as_ref();
            OrganizationAlertLink {
                label: document.original_filename.clone(),
                detail: match uploader {
                    Some(user) => crate::tr!(
                        "organization.alerts.malwareFoundBy",
                        malware = document.scan_result.as_deref().unwrap_or("Malware"),
                        name = user.name
                    ),
                    None => crate::tr!(
                        "organization.alerts.malwareFoundByFormerMember",
                        malware = document.scan_result.as_deref().unwrap_or("Malware")
                    ),
                },
                href: uploader.map_or_else(users_page::path, log_page::path),
            }
        })
        .collect();

    let count = links.len();
    Ok(Some(OrganizationAlert {
        key: "malware_found".to_string(),
        title: if count == 1 {
            crate::tr!("organization.alerts.oneMalwareFile")
        } else {
            crate::tr!("organization.alerts.malwareFiles", count = count)
        },
        description: crate::tr!("organization.alerts.malwareDescription"),
        links,
    }))
}

/// Running workflows whose active level waits on someone who can't sign any more.
async fn stranded_workflows(tenant_id: uuid::Uuid) -> laravel::Result<Option<OrganizationAlert>> {
    let mut workflows: BTreeMap<uuid::Uuid, (String, String, String, Vec<String>)> = BTreeMap::new();
    for (participant, reason) in DocumentWorkflowParticipant::stranded(tenant_id).await? {
        let level = &*participant.document_workflow_level;
        let workflow = &*level.document_workflow;
        workflows
            .entry(workflow.id)
            .or_insert_with(|| {
                (
                    approvals_page::path(workflow),
                    workflow.name.clone(),
                    level.display_name(),
                    Vec::new(),
                )
            })
            .3
            .push(format!(
                "{} ({})",
                participant.user.name,
                crate::i18n::translate(crate::i18n::current(), reason.describe(), &[])
            ));
    }
    if workflows.is_empty() {
        return Ok(None);
    }

    let mut links: Vec<OrganizationAlertLink> = workflows
        .into_values()
        .map(|(href, name, level, people)| OrganizationAlertLink {
            label: name,
            detail: format!("{level}: {}", people.join(", ")),
            href,
        })
        .collect();
    links.sort_by(|a, b| a.label.cmp(&b.label));

    let count = links.len();
    Ok(Some(OrganizationAlert {
        key: "stranded_workflows".to_string(),
        title: if count == 1 {
            crate::tr!("organization.alerts.oneStrandedWorkflow")
        } else {
            crate::tr!("organization.alerts.strandedWorkflows", count = count)
        },
        description: crate::tr!("organization.alerts.strandedDescription"),
        links,
    }))
}
