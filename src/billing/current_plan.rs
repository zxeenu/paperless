//! The organization's plan as a handler argument.

use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use laravel::http::StatusCode;
use laravel::validation::InvalidInput;

use super::{Limits, enabled, limits, usage};
use crate::models::{Plan, Subscription, WorkflowType};
use crate::tenancy::CurrentTenant;

/// The current organization's term, its plan and what it allows now (packs bought for the term
/// included), loaded once per request: `plan: CurrentPlan`. With billing off, `limits` limits
/// nothing, so code that enforces them needs no check of its own; pages that exist only with
/// billing on call [`CurrentPlan::ensure_billing`]. Outside an organization it's `404`.
#[derive(Clone, Debug)]
pub struct CurrentPlan {
    pub term: Subscription,
    pub plan: Plan,
    /// What the term allows, or nothing limited while billing is off.
    pub limits: Limits,
    /// What the term allows whether or not billing is on, for showing it.
    pub term_limits: Limits,
    pub billing: bool,
}

impl CurrentPlan {
    pub async fn load(tenant_id: laravel::db::sqlx::types::uuid::Uuid) -> laravel::Result<Self> {
        let billing = enabled().await?;
        let (term, plan, term_limits) = limits(tenant_id).await?;

        Ok(Self {
            limits: if billing {
                term_limits.clone()
            } else {
                Limits::unlimited()
            },
            term,
            plan,
            term_limits,
            billing,
        })
    }

    /// Why a new invitation can't be sent, if members and open invitations fill the plan's seats.
    pub async fn seats_full(&self) -> laravel::Result<Option<String>> {
        let Some(limit) = self.limits.seats else {
            return Ok(None);
        };
        let used = usage::seats(self.term.tenant_id).await?;

        Ok((used >= limit).then(|| crate::tr!("billing.seatsFull", used = used, limit = limit)))
    }

    /// Refuses (`422` on `field`) a new invitation when members and open invitations fill the
    /// plan's seats.
    pub async fn ensure_seat_free(&self, field: &str) -> laravel::Result<()> {
        match self.seats_full().await? {
            Some(message) => Err(invalid(field, message)),
            None => Ok(()),
        }
    }

    /// Refuses (`422` on `field`) someone joining when members alone fill the plan's seats, as
    /// after a plan with fewer took over from the one the invitation was sent on.
    pub async fn ensure_member_fits(&self, field: &str) -> laravel::Result<()> {
        let Some(limit) = self.limits.seats else {
            return Ok(());
        };
        if usage::members(self.term.tenant_id).await? >= limit {
            return Err(invalid(field, crate::tr!("billing.noSeatToJoin")));
        }

        Ok(())
    }

    /// Why a new upload of `size_bytes` won't fit in the plan's storage, if it won't: what's
    /// stored, what uploads in progress hold, and it must fit together.
    pub async fn storage_full(&self, size_bytes: i64) -> laravel::Result<Option<String>> {
        let Some(limit) = self.limits.storage_bytes else {
            return Ok(None);
        };
        let tenant_id = self.term.tenant_id;
        let stored = usage::storage_bytes(tenant_id).await?;
        let held = usage::held_bytes(tenant_id).await?;

        Ok((stored + held + size_bytes > limit).then(|| {
            crate::tr!(
                "billing.storageFull",
                used = usage::readable_bytes(stored),
                limit = usage::readable_bytes(limit)
            )
        }))
    }

    /// Refuses (`409`) a new upload of `size_bytes` that won't fit in the plan's storage.
    pub async fn ensure_room(&self, size_bytes: i64) -> laravel::Result<()> {
        match self.storage_full(size_bytes).await? {
            Some(message) => laravel::abort!(StatusCode::CONFLICT, message),
            None => Ok(()),
        }
    }

    /// Whether a finished upload of `size_bytes` fits beside what's stored: checked again once
    /// it's measured, as the start trusted the declared size.
    pub async fn fits_once_measured(&self, size_bytes: i64) -> laravel::Result<bool> {
        let Some(limit) = self.limits.storage_bytes else {
            return Ok(true);
        };

        Ok(usage::storage_bytes(self.term.tenant_id).await? + size_bytes <= limit)
    }

    /// Why a workflow of `kind` can't be started now, if it can't: the plan doesn't include its
    /// type, or this term's starts are used up, packs included.
    pub async fn start_blocked(&self, kind: WorkflowType) -> laravel::Result<Option<String>> {
        let limit = match self.limits.workflow(kind) {
            None => return Ok(Some(crate::tr!("billing.workflowTypeUnavailable"))),
            Some(None) => return Ok(None),
            Some(Some(limit)) => limit,
        };
        let started = usage::workflows_started(self.term.tenant_id, &self.term, kind).await?;

        Ok((started >= limit).then(|| crate::tr!("billing.workflowsUsedUp", limit = limit)))
    }

    /// Refuses (`409`) a workflow of a type the plan doesn't include.
    pub fn ensure_workflow_type(&self, kind: WorkflowType) -> laravel::Result<()> {
        if self.limits.workflow(kind).is_none() {
            laravel::abort!(StatusCode::CONFLICT, crate::tr!("billing.workflowTypeUnavailable"));
        }

        Ok(())
    }

    /// Refuses (`409`) starting a workflow of `kind` once this term's starts are used up. Call it
    /// in the start's transaction: it locks the term, so concurrent starts take turns and can't
    /// both take the last one.
    pub async fn ensure_start_allowed(&self, kind: WorkflowType) -> laravel::Result<()> {
        Subscription::scoped(self.term.tenant_id)
            .filter(Subscription::id.eq(self.term.id))
            .lock_for_update()
            .first()
            .await?;
        if let Some(reason) = self.start_blocked(kind).await? {
            laravel::abort!(StatusCode::CONFLICT, reason);
        }

        Ok(())
    }

    /// Refuses (`404`) while billing is off, for the pages and actions that only exist with it.
    pub fn ensure_billing(&self) -> laravel::Result<()> {
        laravel::abort_if(!self.billing, StatusCode::NOT_FOUND)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for CurrentPlan {
    type Rejection = laravel::Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> laravel::Result<Self> {
        if let Some(loaded) = parts.extensions.get::<Self>() {
            return Ok(loaded.clone());
        }
        let CurrentTenant(tenant) = parts
            .extensions
            .get::<CurrentTenant>()
            .cloned()
            .ok_or_else(|| laravel::abort(StatusCode::NOT_FOUND))?;
        let loaded = Self::load(tenant.id).await?;
        parts.extensions.insert(loaded.clone());

        Ok(loaded)
    }
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}
