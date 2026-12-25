//! Telling an organization's admins when it nears or reaches a limit of its plan: at 80% and
//! 100% of seats, storage and each workflow type, once each a term. See `docs/billing-design.md`
//! §6.

use laravel::db::sqlx::types::uuid::Uuid;
use laravel::model::create;

use super::{enabled, limits, usage};
use crate::http::handlers::organization::plan_page;
use crate::models::{NotificationType, PermissionName, UsageWarning, User, WorkflowType};
use crate::notifications::{Notification, notify};

/// The shares of a limit, in percent, that are worth a warning, highest first.
const THRESHOLDS: [i64; 2] = [100, 80];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Watched {
    Seats,
    Storage,
    Workflows(WorkflowType),
}

impl Watched {
    fn name(self) -> &'static str {
        match self {
            Watched::Seats => "seats",
            Watched::Storage => "storage",
            Watched::Workflows(WorkflowType::ElectronicSignature) => "electronic_signature",
        }
    }

    fn amount(self, value: i64) -> String {
        match self {
            Watched::Storage => usage::readable_bytes(value),
            _ => value.to_string(),
        }
    }

    fn notification(self, threshold: i64, used: i64, limit: i64) -> Notification {
        let (used, limit) = (self.amount(used), self.amount(limit));
        let full = threshold >= 100;
        let title = match (self, full) {
            (Watched::Seats, false) => crate::text!("notifications.seatsNearlyFull"),
            (Watched::Seats, true) => crate::text!("notifications.seatsFull"),
            (Watched::Storage, false) => crate::text!("notifications.storageNearlyFull"),
            (Watched::Storage, true) => crate::text!("notifications.storageFull"),
            (Watched::Workflows(_), false) => crate::text!("notifications.workflowsNearlyUsed"),
            (Watched::Workflows(_), true) => crate::text!("notifications.workflowsUsed"),
        };

        Notification {
            r#type: NotificationType::UsageWarning,
            title,
            body: crate::text!("notifications.usageOfLimit", used = used, limit = limit),
            path: Some(plan_page::path()),
        }
    }
}

/// Checks the organization's usage after something raised it, and warns its admins of each limit
/// newly past 80% or 100% this term. Never fails what raised it: a failure is only logged.
pub async fn check(tenant_id: Uuid) {
    if let Err(error) = Box::pin(warn(tenant_id)).await {
        tracing::warn!(%tenant_id, %error, "Couldn't check an organization's usage against its plan");
    }
}

async fn warn(tenant_id: Uuid) -> laravel::Result<()> {
    if !enabled().await? {
        return Ok(());
    }
    let (term, _, limits) = limits(tenant_id).await?;
    if limits.unlimited {
        return Ok(());
    }
    let used = usage(tenant_id, &term).await?;

    let mut watched = vec![
        (Watched::Seats, used.seats, limits.seats),
        (Watched::Storage, used.storage_bytes, limits.storage_bytes),
    ];
    for (kind, started) in used.workflows {
        if let Some(limit) = limits.workflow(kind) {
            watched.push((Watched::Workflows(kind), started, limit));
        }
    }

    for (what, used, limit) in watched {
        let Some(limit) = limit.filter(|limit| *limit > 0) else {
            continue;
        };
        let Some(threshold) = THRESHOLDS.into_iter().find(|threshold| used * 100 >= limit * threshold) else {
            continue;
        };
        let sent = UsageWarning::query()
            .filter(
                UsageWarning::subscription_id.eq(term.id)
                    & UsageWarning::limit_name.eq(what.name())
                    & UsageWarning::threshold.ge(threshold as i32),
            )
            .exists()
            .await?;
        if sent {
            continue;
        }

        create!(UsageWarning {
            subscription_id: term.id,
            limit_name: what.name(),
            threshold: threshold as i32,
        })
        .await?;
        let admins: Vec<_> = User::holding(tenant_id, PermissionName::ManageOrganization)
            .await?
            .into_iter()
            .map(|admin| admin.id)
            .collect();
        notify(tenant_id, &admins, what.notification(threshold, used, limit)).await?;
    }

    Ok(())
}
