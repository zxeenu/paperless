//! Organizations' plans and terms, and the limits they're held to. The design is in
//! `docs/billing-design.md`.

mod current_plan;
pub mod invoices;
pub mod notices;
mod orders;
pub mod renewals;
pub mod tax;
pub mod usage;
pub mod warnings;

pub use current_plan::CurrentPlan;
pub use orders::{
    GivenFrom, Quote, decide, fulfil, give_plan, quote_plan, request_open, request_plan, request_top_up, top_ups,
};
pub use usage::{Usage, usage};

use laravel::db::{self, sqlx::types::uuid};
use laravel::feature;
use laravel::model::create;
use laravel::time::{Dates as _, Timestamp, ToSpan};

use crate::features;
use crate::models::{
    Plan, PlanInterval, PlanWorkflow, PlanWorkflowTopUp, Subscription, SubscriptionWorkflow, WorkflowType,
};
use crate::money::Currency;

/// Terms start and end by the calendar here, wherever the organization is.
pub const TIMEZONE: &str = "Indian/Maldives";

const GIGABYTE: i64 = 1024 * 1024 * 1024;

/// A plan every server starts with: its name, price in laari, term, seats, storage in GB, how
/// many electronic-signature workflows a term allows, and its packs (workflows, price in laari).
/// Prices are before tax, picked so that the Maldives' 8% GST brings them to the round totals
/// the landing page shows (277.78 is 300.00 with GST); Business's 2,500.00 can't be reached
/// exactly, so it's 2,499.99.
struct Seed {
    name: &'static str,
    description: &'static str,
    price_minor: i64,
    interval: Option<PlanInterval>,
    seats: Option<i64>,
    storage_gb: Option<i64>,
    signatures: Option<i64>,
    packs: &'static [(i64, i64)],
}

/// Monthly and yearly paid plans, a year costing ten months and allowing twelve months'
/// workflows. Platform admins change or archive them on the Plans page.
const SEEDS: [Seed; 9] = [
    Seed {
        name: "Free",
        description: "For trying Paperless out with a small team.",
        price_minor: 0,
        interval: Some(PlanInterval::Month),
        seats: Some(3),
        storage_gb: Some(1),
        signatures: Some(10),
        packs: &[],
    },
    Seed {
        name: "Starter",
        description: "For a small office signing documents every week.",
        price_minor: 27_778,
        interval: Some(PlanInterval::Month),
        seats: Some(10),
        storage_gb: Some(10),
        signatures: Some(100),
        packs: &[(25, 9_259)],
    },
    Seed {
        name: "Starter (yearly)",
        description: "Starter paid for a year, with two months free.",
        price_minor: 277_778,
        interval: Some(PlanInterval::Year),
        seats: Some(10),
        storage_gb: Some(10),
        signatures: Some(1_200),
        packs: &[(25, 9_259)],
    },
    Seed {
        name: "Premium",
        description: "For a busy office that signs most of its paperwork in Paperless.",
        price_minor: 55_556,
        interval: Some(PlanInterval::Month),
        seats: Some(20),
        storage_gb: Some(25),
        signatures: Some(250),
        packs: &[(50, 16_204)],
    },
    Seed {
        name: "Premium (yearly)",
        description: "Premium paid for a year, with two months free.",
        price_minor: 555_556,
        interval: Some(PlanInterval::Year),
        seats: Some(20),
        storage_gb: Some(25),
        signatures: Some(3_000),
        packs: &[(50, 16_204)],
    },
    Seed {
        name: "Team",
        description: "For a growing organization with several departments.",
        price_minor: 83_333,
        interval: Some(PlanInterval::Month),
        seats: Some(30),
        storage_gb: Some(50),
        signatures: Some(500),
        packs: &[(50, 13_889), (200, 46_296)],
    },
    Seed {
        name: "Team (yearly)",
        description: "Team paid for a year, with two months free.",
        price_minor: 833_333,
        interval: Some(PlanInterval::Year),
        seats: Some(30),
        storage_gb: Some(50),
        signatures: Some(6_000),
        packs: &[(50, 13_889), (200, 46_296)],
    },
    Seed {
        name: "Business",
        description: "For a large organization: as many workflows as it needs.",
        price_minor: 231_481,
        interval: Some(PlanInterval::Month),
        seats: Some(100),
        storage_gb: Some(250),
        signatures: None,
        packs: &[],
    },
    Seed {
        name: "Business (yearly)",
        description: "Business paid for a year, with two months free.",
        price_minor: 2_314_815,
        interval: Some(PlanInterval::Year),
        seats: Some(100),
        storage_gb: Some(250),
        signatures: None,
        packs: &[],
    },
];

/// Creates the plans every server starts with: Free (the default), monthly and yearly Starter,
/// Premium, Team and Business, and Unlimited. Run once, by the migrations.
pub async fn seed_plans() -> laravel::Result<()> {
    for seed in &SEEDS {
        let plan = create!(Plan {
            name: seed.name,
            description: Some(seed.description),
            price_minor: seed.price_minor,
            currency: Currency::Mvr,
            interval: seed.interval,
            max_seats: seed.seats,
            max_storage_bytes: seed.storage_gb.map(|gb| gb * GIGABYTE),
            is_default: seed.price_minor == 0,
            archived_at: None,
        })
        .await?;
        let signatures = create!(PlanWorkflow {
            plan_id: plan.id,
            workflow_type: WorkflowType::ElectronicSignature,
            max_per_term: seed.signatures,
        })
        .await?;

        for &(workflows, price_minor) in seed.packs {
            create!(PlanWorkflowTopUp {
                plan_workflow_id: signatures.id,
                workflows: workflows,
                price_minor: price_minor,
                currency: Currency::Mvr,
                archived_at: None,
            })
            .await?;
        }
    }

    create!(Plan {
        name: "Unlimited",
        description: Some("Everything without limits, for the platform's own organization and on-premises customers. Only platform admins give it."),
        price_minor: 0,
        currency: Currency::Mvr,
        interval: None::<PlanInterval>,
        max_seats: None::<i64>,
        max_storage_bytes: None::<i64>,
        unlimited: true,
        archived_at: None,
    })
    .await?;

    Ok(())
}

/// When a term of `interval` starting at `starts_at` ends: the same time the next month (or that
/// month's last day, if it's shorter) or year, in [`TIMEZONE`]. `None` for unlimited plans.
pub fn term_end(starts_at: Timestamp, interval: Option<PlanInterval>) -> laravel::Result<Option<Timestamp>> {
    let Some(interval) = interval else {
        return Ok(None);
    };
    let local = starts_at.in_tz(TIMEZONE)?;
    let ends = match interval {
        PlanInterval::Month => local.plus(1.month()),
        PlanInterval::Year => local.plus(1.year()),
    };

    Ok(Some(ends.timestamp()))
}

/// Starts a term of `plan` for the organization at `starts_at`, keeping the plan's price and
/// limits as they are now.
pub async fn start_term(tenant_id: uuid::Uuid, plan: &Plan, starts_at: Timestamp) -> laravel::Result<Subscription> {
    let ends_at = term_end(starts_at, plan.interval)?;
    let plan_workflows = plan.workflows().get().await?;

    db::transaction(async |_| {
        let term = create!(Subscription {
            tenant_id: tenant_id,
            plan_id: plan.id,
            starts_at: starts_at,
            ends_at: ends_at,
            price_minor: plan.price_minor,
            currency: plan.currency,
            max_seats: plan.max_seats,
            max_storage_bytes: plan.max_storage_bytes,
            next_plan_id: None::<uuid::Uuid>,
        })
        .await?;

        keep_workflow_limits(&term, &plan_workflows).await?;

        Ok(term)
    })
    .await
}

/// Whether billing is on: off (on-premises), nothing is limited and no billing pages show.
pub async fn enabled() -> laravel::Result<bool> {
    feature::active(features::billing).await
}

/// Records each workflow type's limit as `plan_workflows` have it now, for `term`.
async fn keep_workflow_limits(term: &Subscription, plan_workflows: &[PlanWorkflow]) -> laravel::Result<()> {
    for workflow in plan_workflows {
        create!(SubscriptionWorkflow {
            subscription_id: term.id,
            workflow_type: workflow.workflow_type,
            max_per_term: workflow.max_per_term,
        })
        .await?;
    }

    Ok(())
}

/// Starts a term of the free plan for the organization from now.
pub async fn start_free_term(tenant_id: uuid::Uuid) -> laravel::Result<Subscription> {
    start_term(tenant_id, &Plan::default_plan().await?, laravel::now().timestamp()).await
}

/// The organization's term in force: the latest to have started, moved on past any that ended. One with none, such
/// as one made before billing, starts a free term.
pub async fn current_term(tenant_id: uuid::Uuid) -> laravel::Result<Subscription> {
    let now = laravel::now().timestamp();
    let latest = Subscription::scoped(tenant_id)
        .filter(Subscription::starts_at.le(now))
        .order_by(Subscription::starts_at.desc())
        .first()
        .await?;
    let Some(mut term) = latest else {
        return start_free_term(tenant_id).await;
    };

    // Each ended term hands over to the next at its end. The daily job does this on time; here it
    // catches up whatever it hasn't reached yet.
    while let Some(ends_at) = term.ends_at.filter(|ends_at| *ends_at <= now) {
        term = Box::pin(renewals::hand_over(&term, ends_at)).await?;
    }

    Ok(term)
}

/// How much of something an organization may have or start. `None` means no limit.
pub type Limit = Option<i64>;

/// What an organization's term allows now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    pub unlimited: bool,
    pub seats: Limit,
    pub storage_bytes: Limit,
    /// The workflow types available, each with how many may be started this term. A type left
    /// out isn't available.
    pub workflows: Vec<(WorkflowType, Limit)>,
}

impl Limits {
    pub fn unlimited() -> Self {
        Self {
            unlimited: true,
            seats: None,
            storage_bytes: None,
            workflows: WorkflowType::ALL.iter().map(|&kind| (kind, None)).collect(),
        }
    }

    /// How many workflows of `kind` may be started this term, or `None` if the type isn't
    /// available at all.
    pub fn workflow(&self, kind: WorkflowType) -> Option<Limit> {
        self.workflows
            .iter()
            .find(|(available, _)| *available == kind)
            .map(|(_, limit)| *limit)
    }

    /// Adds `extra` workflows of `kind` bought for the term, unless the type has no limit or
    /// isn't available.
    fn add_workflows(&mut self, kind: WorkflowType, extra: i64) {
        if let Some((_, Some(limit))) = self.workflows.iter_mut().find(|(available, _)| *available == kind) {
            *limit += extra;
        }
    }

    /// Each limit is the higher of the plan's now and the term's from its start, so raising a
    /// plan's limits helps everyone on it at once while cutting them waits for the next term. A
    /// workflow type is available if either includes it.
    pub fn of(
        plan: &Plan,
        plan_workflows: &[PlanWorkflow],
        term: &Subscription,
        term_workflows: &[SubscriptionWorkflow],
    ) -> Self {
        if plan.unlimited {
            return Self::unlimited();
        }

        let workflows = WorkflowType::ALL
            .iter()
            .filter_map(|&kind| {
                let now = plan_workflows
                    .iter()
                    .find(|row| row.workflow_type == kind)
                    .map(|row| row.max_per_term);
                let then = term_workflows
                    .iter()
                    .find(|row| row.workflow_type == kind)
                    .map(|row| row.max_per_term);

                match (now, then) {
                    (Some(now), Some(then)) => Some((kind, higher(now, then))),
                    (Some(only), None) | (None, Some(only)) => Some((kind, only)),
                    (None, None) => None,
                }
            })
            .collect();

        Self {
            unlimited: false,
            seats: higher(plan.max_seats, term.max_seats),
            storage_bytes: higher(plan.max_storage_bytes, term.max_storage_bytes),
            workflows,
        }
    }
}

fn higher(one: Limit, other: Limit) -> Limit {
    Some(one?.max(other?))
}

/// The organization's current term with what it allows now, packs bought for it included.
pub async fn limits(tenant_id: uuid::Uuid) -> laravel::Result<(Subscription, Plan, Limits)> {
    let term = current_term(tenant_id).await?;
    let plan = Plan::find_or_fail(term.plan_id).await?;
    let plan_workflows = plan.workflows().get().await?;
    let term_workflows = term.workflows().get().await?;
    let mut limits = Limits::of(&plan, &plan_workflows, &term, &term_workflows);

    if !limits.unlimited {
        for (kind, extra) in top_ups(&term).await? {
            limits.add_workflows(kind, extra);
        }
    }

    Ok((term, plan, limits))
}

#[cfg(test)]
mod tests {
    use super::SEEDS;
    use crate::models::tax_rate::tax_on;
    use crate::money::{Currency, Money};

    fn with_gst(minor: i64) -> i64 {
        minor + tax_on(Money::new(minor, Currency::Mvr), 800).minor
    }

    #[test]
    fn seeded_prices_come_to_round_totals_with_gst() {
        let totals: Vec<i64> = SEEDS.iter().map(|seed| with_gst(seed.price_minor)).collect();
        assert_eq!(
            totals,
            [0, 30_000, 300_000, 60_000, 600_000, 90_000, 900_000, 249_999, 2_500_000]
        );

        let packs: Vec<i64> = SEEDS
            .iter()
            .flat_map(|seed| seed.packs.iter().map(|&(_, price)| with_gst(price)))
            .collect();
        assert_eq!(packs, [10_000, 10_000, 17_500, 17_500, 15_000, 50_000, 15_000, 50_000]);
    }
}
