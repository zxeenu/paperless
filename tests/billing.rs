#![allow(clippy::disallowed_methods)]

use app::billing::{self, Limits};
use app::models::{
    Plan, PlanInterval, PlanWorkflow, PlanWorkflowTopUp, Subscription, SubscriptionWorkflow, Tenant, User, WorkflowType,
};
use app::money::Currency;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";
const SIGNATURE: WorkflowType = WorkflowType::ElectronicSignature;

fn maldives(year: i16, month: i8, day: i8) -> Timestamp {
    civil::date(year, month, day)
        .at(9, 0, 0, 0)
        .in_tz(billing::TIMEZONE)
        .unwrap()
        .timestamp()
}

async fn unlimited_plan() -> laravel::Result<Plan> {
    Plan::query().filter(Plan::unlimited.eq(true)).first_or_fail().await
}

async fn basic_plan() -> laravel::Result<Plan> {
    create!(Plan {
        name: "Basic",
        description: None::<String>,
        price_minor: 30_000,
        currency: Currency::Mvr,
        interval: Some(PlanInterval::Month),
        max_seats: Some(10),
        max_storage_bytes: Some(10_000),
        archived_at: None,
    })
    .await
}

#[laravel::test]
async fn every_new_organization_starts_a_month_on_the_free_plan(app: Application) -> laravel::Result<()> {
    app.travel_to(maldives(2027, 1, 31));
    let tenant = Tenant::factory().create().await?;

    let term = billing::current_term(tenant.id).await?;
    let free = Plan::default_plan().await?;
    assert_eq!(term.plan_id, free.id);
    assert_eq!(term.price_minor, 0);
    assert_eq!(term.max_seats, Some(3));
    assert_eq!(term.max_storage_bytes, Some(1024 * 1024 * 1024));
    // A month from 31 January ends on February's last day, by the Maldives calendar.
    assert_eq!(term.ends_at, Some(maldives(2027, 2, 28)));

    let workflows = term.workflows().get().await?;
    assert_eq!(workflows.len(), 1);
    assert_eq!(workflows[0].workflow_type, SIGNATURE);
    assert_eq!(workflows[0].max_per_term, Some(10));

    let (_, _, limits) = billing::limits(tenant.id).await?;
    assert_eq!(limits.seats, Some(3));
    assert_eq!(limits.workflow(SIGNATURE), Some(Some(10)));

    Ok(())
}

#[laravel::test]
async fn an_organization_without_a_term_starts_a_free_one_when_asked(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    Subscription::scoped(tenant.id).delete().await?;

    let term = billing::current_term(tenant.id).await?;

    assert_eq!(term.plan_id, Plan::default_plan().await?.id);
    assert_eq!(Subscription::scoped(tenant.id).count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn terms_last_a_month_or_a_year_and_unlimited_ones_never_end(_app: Application) -> laravel::Result<()> {
    let start = maldives(2028, 2, 29);

    assert_eq!(
        billing::term_end(start, Some(PlanInterval::Month))?,
        Some(maldives(2028, 3, 29))
    );
    assert_eq!(
        billing::term_end(start, Some(PlanInterval::Year))?,
        Some(maldives(2029, 2, 28))
    );
    assert_eq!(billing::term_end(start, None)?, None);

    let tenant = Tenant::factory().create().await?;
    let term = billing::start_term(tenant.id, &unlimited_plan().await?, start).await?;
    assert_eq!(term.ends_at, None);

    Ok(())
}

#[laravel::test]
async fn raised_limits_apply_at_once_and_cuts_wait_for_the_next_term(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let mut plan = basic_plan().await?;
    let mut signatures = create!(PlanWorkflow {
        plan_id: plan.id,
        workflow_type: SIGNATURE,
        max_per_term: Some(20),
    })
    .await?;
    billing::start_term(tenant.id, &plan, laravel::now().timestamp()).await?;

    plan.update().max_seats(Some(5)).max_storage_bytes(Some(50_000)).await?;
    signatures.update().max_per_term(Some(15)).await?;

    let (_, _, limits) = billing::limits(tenant.id).await?;
    assert_eq!(limits.seats, Some(10), "the cut waits");
    assert_eq!(limits.storage_bytes, Some(50_000), "the raise applies");
    assert_eq!(limits.workflow(SIGNATURE), Some(Some(20)));

    signatures.update().max_per_term(None::<i64>).await?;
    let (_, _, limits) = billing::limits(tenant.id).await?;
    assert_eq!(limits.workflow(SIGNATURE), Some(None), "no limit is the highest");

    signatures.delete().await?;
    let (_, _, limits) = billing::limits(tenant.id).await?;
    assert_eq!(
        limits.workflow(SIGNATURE),
        Some(Some(20)),
        "a removed type stays for the term"
    );

    Ok(())
}

#[laravel::test]
async fn a_type_a_plan_doesnt_include_isnt_available_and_unlimited_plans_have_all(
    _app: Application,
) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    billing::start_term(tenant.id, &basic_plan().await?, laravel::now().timestamp()).await?;

    let (_, _, limits) = billing::limits(tenant.id).await?;
    assert_eq!(limits.workflow(SIGNATURE), None);
    assert_eq!(limits.seats, Some(10));
    assert!(!limits.unlimited);

    billing::start_term(tenant.id, &unlimited_plan().await?, laravel::now().timestamp()).await?;

    let (_, _, limits) = billing::limits(tenant.id).await?;
    assert_eq!(
        limits,
        Limits {
            unlimited: true,
            seats: None,
            storage_bytes: None,
            workflows: vec![(SIGNATURE, None)],
        }
    );

    Ok(())
}

#[laravel::test]
async fn servers_start_with_monthly_and_yearly_plans(_app: Application) -> laravel::Result<()> {
    let plans = Plan::query().order_by(Plan::name.asc()).get().await?;
    let names: Vec<&str> = plans.iter().map(|plan| plan.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Business",
            "Business (yearly)",
            "Free",
            "Premium",
            "Premium (yearly)",
            "Starter",
            "Starter (yearly)",
            "Team",
            "Team (yearly)",
            "Unlimited"
        ]
    );
    assert_eq!(plans.iter().filter(|plan| plan.is_default).count(), 1);

    let team = plans.iter().find(|plan| plan.name == "Team (yearly)").unwrap();
    assert_eq!((team.price_minor, team.interval), (833_333, Some(PlanInterval::Year)));
    let signatures = team.workflows().first_or_fail().await?;
    assert_eq!(signatures.max_per_term, Some(6_000));
    assert_eq!(signatures.top_ups().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn platform_admins_see_the_plans_and_who_is_on_them(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let member = User::factory().create().await?;
    Tenant::factory().create().await?;

    app.get("/platform/plans")
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Plans/Index")
        .equals("plans.0.name", "Free")
        .equals("plans.0.is_default", true)
        .equals("plans.0.price_label", "0.00 MVR")
        .equals("plans.0.organizations", 1)
        .equals("plans.0.workflows.0.workflow_type", "electronic_signature")
        .equals("plans.0.workflows.0.max_per_term", 10)
        .equals("plans.1.name", "Business")
        .equals("plans.1.price_label", "2,314.81 MVR")
        .equals("plans.1.workflows.0.max_per_term", serde_json::Value::Null)
        .equals("plans.9.name", "Unlimited")
        .equals("plans.9.unlimited", true);

    app.get("/platform/plans")
        .header("Host", PLATFORM)
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn platform_admins_add_plans_priced_exactly(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let add = |price: &str| {
        app.post("/platform/plans")
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({
                "name": " Pro ",
                "price": price,
                "currency": "MVR",
                "interval": "year",
                "max_seats": 25,
                "max_storage_bytes": null,
            }))
    };

    add("1,250.50").await.assert_redirect();
    let pro = Plan::query().filter(Plan::name.eq("Pro")).first_or_fail().await?;
    assert_eq!(pro.price_minor, 125_050);
    assert_eq!(pro.interval, Some(PlanInterval::Year));
    assert_eq!(pro.max_seats, Some(25));
    assert_eq!(pro.max_storage_bytes, None);
    assert!(!pro.is_default && !pro.unlimited);

    for price in ["12.345", "-5", "ten"] {
        add(price).await.assert_unprocessable().assert_invalid(&["price"]);
    }

    Ok(())
}

#[laravel::test]
async fn the_default_plan_stays_free_and_a_currency_never_changes(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let free = Plan::default_plan().await?;
    let save = |plan: &Plan, price: &str, currency: &str| {
        app.patch(format!("/platform/plans/{}", plan.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({
                "name": "Starter",
                "price": price,
                "currency": currency,
                "interval": "month",
                "max_seats": 5,
                "max_storage_bytes": 2048,
            }))
    };

    save(&free, "10", "MVR")
        .await
        .assert_unprocessable()
        .assert_invalid(&["price"]);
    save(&free, "0", "USD")
        .await
        .assert_unprocessable()
        .assert_invalid(&["currency"]);
    save(&free, "0", "MVR").await.assert_redirect();

    let free = Plan::find_or_fail(free.id).await?;
    assert_eq!(free.name, "Starter");
    assert_eq!(free.max_seats, Some(5));

    let unlimited = unlimited_plan().await?;
    save(&unlimited, "99", "MVR").await.assert_redirect();
    let unlimited = Plan::find_or_fail(unlimited.id).await?;
    assert_eq!(unlimited.name, "Starter");
    assert_eq!(
        (unlimited.price_minor, unlimited.max_seats, unlimited.interval),
        (0, None, None)
    );

    Ok(())
}

#[laravel::test]
async fn plans_are_archived_and_brought_back_but_never_the_default(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let basic = basic_plan().await?;
    let archive = |plan: &Plan| {
        app.post(format!("/platform/plans/{}/archive", plan.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
    };

    archive(&Plan::default_plan().await?).await.assert_status(409);

    archive(&basic).await.assert_redirect();
    assert!(Plan::find_or_fail(basic.id).await?.archived_at.is_some());

    app.delete(format!("/platform/plans/{}/archive", basic.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(Plan::find_or_fail(basic.id).await?.archived_at.is_none());

    Ok(())
}

#[laravel::test]
async fn platform_admins_choose_a_plans_workflow_types_and_packs(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let basic = basic_plan().await?;
    let add_type = |plan: &Plan| {
        app.post(format!("/platform/plans/{}/workflows", plan.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({ "workflow_type": "electronic_signature", "max_per_term": 50 }))
    };

    add_type(&basic).await.assert_redirect();
    add_type(&basic)
        .await
        .assert_unprocessable()
        .assert_invalid(&["workflow_type"]);
    add_type(&unlimited_plan().await?).await.assert_status(409);

    let signatures = PlanWorkflow::query()
        .filter(PlanWorkflow::plan_id.eq(basic.id))
        .first_or_fail()
        .await?;
    assert_eq!(signatures.max_per_term, Some(50));

    app.patch(format!("/platform/plan-workflows/{}", signatures.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .json(json!({ "max_per_term": null }))
        .await
        .assert_redirect();
    assert_eq!(PlanWorkflow::find_or_fail(signatures.id).await?.max_per_term, None);

    let add_pack = |price: &str| {
        app.post(format!("/platform/plan-workflows/{}/top-ups", signatures.id))
            .header("Host", PLATFORM)
            .acting_as(&admin)
            .json(json!({ "workflows": 10, "price": price }))
    };
    add_pack("120").await.assert_redirect();
    add_pack("0").await.assert_unprocessable().assert_invalid(&["price"]);

    let pack = PlanWorkflowTopUp::query()
        .filter(PlanWorkflowTopUp::plan_workflow_id.eq(signatures.id))
        .first_or_fail()
        .await?;
    assert_eq!(
        (pack.workflows, pack.price_minor, pack.currency),
        (10, 12_000, Currency::Mvr)
    );

    app.delete(format!("/platform/plan-workflow-top-ups/{}", pack.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(PlanWorkflowTopUp::find_or_fail(pack.id).await?.archived_at.is_some());

    app.delete(format!("/platform/plan-workflows/{}", signatures.id))
        .header("Host", PLATFORM)
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(
        PlanWorkflow::query()
            .filter(PlanWorkflow::plan_id.eq(basic.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn a_term_keeps_its_plans_workflow_limits(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let term = billing::start_term(tenant.id, &basic_plan().await?, laravel::now().timestamp()).await?;

    assert_eq!(term.price_minor, 30_000);
    assert_eq!(
        SubscriptionWorkflow::query()
            .filter(SubscriptionWorkflow::subscription_id.eq(term.id))
            .count()
            .await?,
        0,
        "Basic includes no workflow types yet"
    );

    Ok(())
}

#[laravel::test]
async fn the_console_puts_an_organization_on_a_plan(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    app.command(&format!("organization:plan {} Unlimited", tenant.slug))
        .await
        .assert_successful();
    let (_, plan, limits) = billing::limits(tenant.id).await?;
    assert!(plan.unlimited && limits.unlimited);

    app.command(&format!("organization:plan {} Platinum", tenant.slug))
        .await
        .assert_failed();
    app.command("organization:plan nobody Unlimited").await.assert_failed();

    Ok(())
}
