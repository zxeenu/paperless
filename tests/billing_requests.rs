#![allow(clippy::disallowed_methods)]

use app::billing::{self, CurrentPlan};
use app::features;
use app::models::{
    Order, OrderKind, OrderStatus, PermissionName, Plan, PlanChange, PlanWorkflow, PlanWorkflowTopUp, Tenant, User,
    WorkflowType,
};
use app::testing::{member_of, member_with};
use laravel::db::sqlx::types::uuid;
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

async fn plan(name: &str) -> laravel::Result<Plan> {
    Plan::query().filter(Plan::name.eq(name)).first_or_fail().await
}

/// A pack on sale for `plan`'s electronic signatures.
async fn pack_of(plan: &Plan) -> laravel::Result<PlanWorkflowTopUp> {
    let workflow = PlanWorkflow::query()
        .filter(PlanWorkflow::plan_id.eq(plan.id) & PlanWorkflow::workflow_type.eq(SIGNATURE))
        .first_or_fail()
        .await?;
    PlanWorkflowTopUp::query()
        .filter(PlanWorkflowTopUp::plan_workflow_id.eq(workflow.id))
        .order_by(PlanWorkflowTopUp::workflows.asc())
        .first_or_fail()
        .await
}

/// An organization with billing on, and an admin who may manage it.
async fn organization() -> laravel::Result<(Tenant, User)> {
    laravel::feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(&tenant, &[PermissionName::ManageOrganization]).await?;

    Ok((tenant, admin))
}

async fn latest_order(tenant: &Tenant) -> laravel::Result<Order> {
    Order::unscoped()
        .filter(Order::tenant_id.eq(tenant.id))
        .order_by(Order::created_at.desc())
        .first_or_fail()
        .await
}

async fn decide(app: &Application, order: &Order, body: serde_json::Value) -> laravel::testing::TestResponse {
    let platform_admin = User::factory().admin().create().await.unwrap();
    app.post(format!("/platform/orders/{}/decision", order.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(body)
        .await
}

#[laravel::test]
async fn the_plan_page_shows_the_term_and_usage_to_organization_admins(app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(&tenant, &[PermissionName::ManageOrganization]).await?;
    let member = member_of(&tenant).await?;

    // Billing off, as on premises: there's no plan page.
    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_not_found();

    laravel::feature::activate(features::billing).await?;
    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&member)
        .await
        .assert_forbidden();

    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Organization/Plan")
        .equals("term.plan_name", "Free")
        .equals("usage.seats.used", 2_i64)
        .equals("usage.seats.limit", 3_i64)
        .equals("usage.workflows.0.workflow_type", "electronic_signature")
        .equals("usage.workflows.0.used", 0_i64)
        .equals("plans.0.name", "Starter")
        .equals("plans.0.change", "new_term")
        .equals("plans.0.amount", "300.00 MVR")
        .equals("plan_request_open", false);

    app.get("/navigation")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_json_path("can_manage_plan", true);

    Ok(())
}

#[laravel::test]
async fn an_upgrade_costs_the_difference_for_the_days_left_and_starts_when_approved(
    app: Application,
) -> laravel::Result<()> {
    let (tenant, admin) = organization().await?;
    let platform_admin = User::factory().admin().create().await?;
    let starter = plan("Starter").await?;
    let premium = plan("Premium").await?;

    app.travel_to(maldives(2027, 1, 1));
    billing::give_plan(
        tenant.id,
        &starter,
        billing::GivenFrom::Now,
        OrderStatus::Waived,
        &platform_admin,
        None,
        None,
    )
    .await?;

    // 21 of January's 31 days are left: 300.00 MVR more a month, for 21/31 of it.
    app.travel_to(maldives(2027, 1, 11));
    app.post("/organization/orders")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "kind": "plan", "plan_id": premium.id, "note": "We're growing" }))
        .await
        .assert_redirect();

    let order = latest_order(&tenant).await?;
    assert_eq!(order.status, OrderStatus::Requested);
    assert_eq!(order.plan_change, Some(PlanChange::Upgrade));
    assert_eq!(order.amount_minor, 20_323);
    assert_eq!(order.note.as_deref(), Some("We're growing"));
    assert_eq!(billing::current_term(tenant.id).await?.plan_id, starter.id);

    decide(&app, &order, json!({ "status": "active_unpaid" }))
        .await
        .assert_redirect();

    let term = billing::current_term(tenant.id).await?;
    assert_eq!(term.plan_id, premium.id);
    assert_eq!(term.max_seats, Some(20));
    assert_eq!(term.ends_at, Some(maldives(2027, 2, 1)));
    let plan = CurrentPlan::load(tenant.id).await?;
    assert_eq!(plan.limits.workflow(SIGNATURE), Some(Some(250)));
    assert_eq!(latest_order(&tenant).await?.status, OrderStatus::ActiveUnpaid);

    Ok(())
}

#[laravel::test]
async fn a_downgrade_waits_for_the_next_term(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = organization().await?;
    let platform_admin = User::factory().admin().create().await?;
    let starter = plan("Starter").await?;
    let premium = plan("Premium").await?;

    app.travel_to(maldives(2027, 1, 1));
    billing::give_plan(
        tenant.id,
        &premium,
        billing::GivenFrom::Now,
        OrderStatus::Waived,
        &platform_admin,
        None,
        None,
    )
    .await?;

    app.post("/organization/orders")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "kind": "plan", "plan_id": starter.id }))
        .await
        .assert_redirect();
    let order = latest_order(&tenant).await?;
    // The next term, on Starter, is what's paid for.
    assert_eq!(order.plan_change, Some(PlanChange::Downgrade));
    assert_eq!(order.amount().to_string(), "300.00 MVR");

    decide(&app, &order, json!({ "status": "waived" }))
        .await
        .assert_redirect();
    let term = billing::current_term(tenant.id).await?;
    assert_eq!((term.plan_id, term.next_plan_id), (premium.id, Some(starter.id)));

    app.travel_to(maldives(2027, 2, 2));
    let next = billing::current_term(tenant.id).await?;
    assert_eq!(next.plan_id, starter.id);
    assert_eq!(next.starts_at, maldives(2027, 2, 1));

    Ok(())
}

#[laravel::test]
async fn one_plan_request_may_be_open_and_it_can_be_withdrawn(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = organization().await?;
    let starter = plan("Starter").await?;
    let ask = || {
        app.post("/organization/orders")
            .header("Host", &tenant.domain)
            .acting_as(&admin)
            .json(json!({ "kind": "plan", "plan_id": starter.id }))
    };

    ask().await.assert_redirect();
    ask().await.assert_status(409);

    let order = latest_order(&tenant).await?;
    let withdraw = || {
        app.delete(format!("/organization/orders/{}", order.id))
            .header("Host", &tenant.domain)
            .acting_as(&admin)
    };
    withdraw().await.assert_redirect();
    assert_eq!(latest_order(&tenant).await?.status, OrderStatus::Cancelled);
    withdraw().await.assert_status(409);

    // Another organization's request isn't found.
    let (other, other_admin) = organization().await?;
    app.delete(format!("/organization/orders/{}", order.id))
        .header("Host", &other.domain)
        .acting_as(&other_admin)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn requests_are_checked(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = organization().await?;
    let free = Plan::default_plan().await?;
    let unlimited = Plan::query().filter(Plan::unlimited.eq(true)).first_or_fail().await?;
    let premium_pack = pack_of(&plan("Premium").await?).await?;
    let post = |body: serde_json::Value| {
        app.post("/organization/orders")
            .header("Host", &tenant.domain)
            .acting_as(&admin)
            .json(body)
    };

    post(json!({ "kind": "plan" })).await.assert_invalid(&["plan_id"]);
    post(json!({ "kind": "plan", "plan_id": unlimited.id }))
        .await
        .assert_invalid(&["plan_id"]);
    post(json!({ "kind": "plan", "plan_id": free.id }))
        .await
        .assert_invalid(&["plan_id"]);
    post(json!({ "kind": "plan", "plan_id": uuid::Uuid::max() }))
        .await
        .assert_invalid(&["plan_id"]);
    post(json!({ "kind": "top_up", "packs": [] }))
        .await
        .assert_invalid(&["packs"]);
    // The free plan sells no packs, so Premium's isn't on offer.
    post(json!({ "kind": "top_up", "packs": [{ "top_up_id": premium_pack.id, "quantity": 1 }] }))
        .await
        .assert_invalid(&["packs.0.top_up_id"]);
    assert_eq!(
        Order::unscoped().filter(Order::tenant_id.eq(tenant.id)).count().await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn approved_packs_add_workflows_to_the_term(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = organization().await?;
    let platform_admin = User::factory().admin().create().await?;
    let starter = plan("Starter").await?;
    billing::give_plan(
        tenant.id,
        &starter,
        billing::GivenFrom::Now,
        OrderStatus::Waived,
        &platform_admin,
        None,
        None,
    )
    .await?;
    let pack = pack_of(&starter).await?;

    app.post("/organization/orders")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "kind": "top_up", "packs": [{ "top_up_id": pack.id, "quantity": 2 }] }))
        .await
        .assert_redirect();
    let order = latest_order(&tenant).await?;
    assert_eq!(order.kind, OrderKind::TopUp);
    assert_eq!(order.amount_minor, 2 * pack.price_minor);

    // Asking for payment holds it; marking it paid, at an adjusted amount, puts it in effect.
    decide(&app, &order, json!({ "status": "awaiting_payment" }))
        .await
        .assert_redirect();
    assert_eq!(
        CurrentPlan::load(tenant.id).await?.limits.workflow(SIGNATURE),
        Some(Some(100))
    );

    decide(&app, &order, json!({ "status": "paid", "amount": "150" }))
        .await
        .assert_redirect();
    let order = latest_order(&tenant).await?;
    assert_eq!(
        (order.status, order.adjusted_amount_minor),
        (OrderStatus::Paid, Some(15_000))
    );
    assert_eq!(
        CurrentPlan::load(tenant.id).await?.limits.workflow(SIGNATURE),
        Some(Some(100 + 2 * pack.workflows))
    );

    decide(&app, &order, json!({ "status": "waived" }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn declining_needs_a_reason_the_organization_sees(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = organization().await?;
    let starter = plan("Starter").await?;
    app.post("/organization/orders")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "kind": "plan", "plan_id": starter.id }))
        .await
        .assert_redirect();
    let order = latest_order(&tenant).await?;

    let platform_admin = User::factory().admin().create().await?;
    app.get("/platform/billing")
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_ok()
        .assert_inertia()
        .component("Platform/Billing/Index")
        .has_count("open", 1)
        .equals("open.0.tenant_name", tenant.name.as_str())
        .equals("open.0.status", "requested");

    decide(&app, &order, json!({ "status": "declined" }))
        .await
        .assert_invalid(&["reason"]);
    decide(
        &app,
        &order,
        json!({ "status": "declined", "reason": "Talk to us first" }),
    )
    .await
    .assert_redirect();

    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("orders.0.status", "declined")
        .equals("orders.0.reason", "Talk to us first")
        .equals("term.plan_name", "Free");

    Ok(())
}

#[laravel::test]
async fn a_plan_given_with_the_payment_waived_falls_back_to_free(app: Application) -> laravel::Result<()> {
    let (tenant, _) = organization().await?;
    let platform_admin = User::factory().admin().create().await?;
    let premium = plan("Premium").await?;

    app.travel_to(maldives(2027, 3, 5));
    app.put(format!("/platform/tenants/{}/plan", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "plan_id": premium.id, "status": "waived", "reason": "Pilot" }))
        .await
        .assert_redirect();

    let order = latest_order(&tenant).await?;
    assert_eq!(
        (order.status, order.reason.as_deref()),
        (OrderStatus::Waived, Some("Pilot"))
    );
    // It doesn't renew: the page says Free takes over when it ends, and what that leaves.
    let admin = member_with(&tenant, &[PermissionName::ManageOrganization]).await?;
    for _ in 0..3 {
        member_of(&tenant).await?;
    }
    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("term.next_term.plan_name", "Free")
        .equals("term.next_term.scheduled", false)
        .equals("term.next_term.starts_at", maldives(2027, 4, 5).to_string())
        .equals("term.next_term.max_seats", 3_i64)
        .equals("term.next_term.over_seats", true);
    let term = billing::current_term(tenant.id).await?;
    assert_eq!(term.plan_id, premium.id);

    app.travel_to(maldives(2027, 4, 6));
    let after = billing::current_term(tenant.id).await?;
    assert_eq!(after.plan_id, Plan::default_plan().await?.id);
    assert_eq!(after.starts_at, maldives(2027, 4, 5));

    Ok(())
}

#[laravel::test]
async fn with_billing_off_nothing_is_limited(_app: Application) -> laravel::Result<()> {
    let tenant = Tenant::factory().create().await?;

    let plan = CurrentPlan::load(tenant.id).await?;
    assert!(!plan.billing);
    assert!(plan.limits.unlimited);
    assert_eq!(plan.limits.seats, None);
    assert_eq!(plan.term_limits.seats, Some(3));
    assert!(plan.ensure_billing().is_err());

    Ok(())
}

async fn give(app: &Application, tenant: &Tenant, body: serde_json::Value) -> laravel::testing::TestResponse {
    let platform_admin = User::factory().admin().create().await.unwrap();
    app.put(format!("/platform/tenants/{}/plan", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(body)
        .await
}

#[laravel::test]
async fn a_given_plan_can_be_charged_for(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = organization().await?;
    let free = Plan::default_plan().await?;
    let premium = plan("Premium").await?;
    let unlimited = Plan::query().filter(Plan::unlimited.eq(true)).first_or_fail().await?;

    give(&app, &tenant, json!({ "plan_id": unlimited.id, "status": "paid" }))
        .await
        .assert_invalid(&["status"]);
    give(&app, &tenant, json!({ "plan_id": premium.id, "status": "declined" }))
        .await
        .assert_invalid(&["status"]);

    // Asking for payment, at a price agreed: nothing changes until it's paid.
    give(
        &app,
        &tenant,
        json!({ "plan_id": premium.id, "status": "awaiting_payment", "amount": "450" }),
    )
    .await
    .assert_redirect();
    let order = latest_order(&tenant).await?;
    assert_eq!(order.status, OrderStatus::AwaitingPayment);
    assert_eq!(order.amount().to_string(), "450.00 MVR");
    assert_eq!(billing::current_term(tenant.id).await?.plan_id, free.id);
    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("orders.0.status", "awaiting_payment")
        .equals("orders.0.amount", "450.00 MVR");

    // While it's open, nothing else is given.
    give(&app, &tenant, json!({ "plan_id": premium.id, "status": "waived" }))
        .await
        .assert_invalid(&["plan_id"]);

    decide(&app, &order, json!({ "status": "paid" }))
        .await
        .assert_redirect();
    assert_eq!(billing::current_term(tenant.id).await?.plan_id, premium.id);

    // Billed monthly: in effect at once, owed at the plan's price.
    let starter = plan("Starter").await?;
    give(
        &app,
        &tenant,
        json!({ "plan_id": starter.id, "status": "active_unpaid" }),
    )
    .await
    .assert_redirect();
    let order = latest_order(&tenant).await?;
    assert_eq!(
        (order.status, order.amount().to_string()),
        (OrderStatus::ActiveUnpaid, "300.00 MVR".to_string())
    );
    assert_eq!(billing::current_term(tenant.id).await?.plan_id, starter.id);

    Ok(())
}

#[laravel::test]
async fn a_private_plan_is_offered_only_to_the_organizations_chosen(app: Application) -> laravel::Result<()> {
    let (chosen, admin) = organization().await?;
    let (other, other_admin) = organization().await?;
    let platform_admin = User::factory().admin().create().await?;

    app.post("/platform/plans")
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({
            "name": "Ministry deal",
            "price": "999",
            "currency": "MVR",
            "interval": "year",
            "private": true,
            "tenant_ids": [chosen.id],
        }))
        .await
        .assert_redirect();
    let deal = plan("Ministry deal").await?;
    assert!(deal.private);

    let offered = |page: laravel::testing::TestResponse| {
        let plans = page.assert_inertia().prop("plans").cloned().unwrap_or_default();
        plans
            .as_array()
            .unwrap()
            .iter()
            .any(|plan| plan["name"] == "Ministry deal")
    };
    let page = app
        .get("/organization/plan")
        .header("Host", &chosen.domain)
        .acting_as(&admin)
        .await;
    assert!(offered(page));
    let page = app
        .get("/organization/plan")
        .header("Host", &other.domain)
        .acting_as(&other_admin)
        .await;
    assert!(!offered(page));
    assert!(!offered(app.get("/").header("Host", PLATFORM).await));

    app.post("/organization/orders")
        .header("Host", &other.domain)
        .acting_as(&other_admin)
        .json(json!({ "kind": "plan", "plan_id": deal.id }))
        .await
        .assert_invalid(&["plan_id"]);
    app.post("/organization/orders")
        .header("Host", &chosen.domain)
        .acting_as(&admin)
        .json(json!({ "kind": "plan", "plan_id": deal.id }))
        .await
        .assert_redirect();

    // The plan everyone starts on can't be private.
    let free = Plan::default_plan().await?;
    app.patch(format!("/platform/plans/{}", free.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({
            "name": free.name,
            "price": "0",
            "currency": "MVR",
            "interval": "month",
            "private": true,
        }))
        .await
        .assert_invalid(&["private"]);

    Ok(())
}

#[laravel::test]
async fn renewing_pays_for_the_next_term_even_after_a_plan_given_free(app: Application) -> laravel::Result<()> {
    let (tenant, admin) = organization().await?;
    let platform_admin = User::factory().admin().create().await?;
    let premium = plan("Premium").await?;

    app.travel_to(maldives(2027, 1, 1));
    billing::give_plan(
        tenant.id,
        &premium,
        billing::GivenFrom::Now,
        OrderStatus::Waived,
        &platform_admin,
        None,
        None,
    )
    .await?;

    app.travel_to(maldives(2027, 1, 20));
    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("plans", |plans: Vec<serde_json::Value>| {
            plans
                .iter()
                .any(|plan| plan["name"] == "Premium" && plan["current"] == true && plan["amount"] == "600.00 MVR")
        });
    app.post("/organization/orders")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "kind": "plan", "plan_id": premium.id }))
        .await
        .assert_redirect();
    let order = latest_order(&tenant).await?;
    assert_eq!(order.amount().to_string(), "600.00 MVR");

    decide(&app, &order, json!({ "status": "active_unpaid" }))
        .await
        .assert_redirect();
    app.travel_to(maldives(2027, 2, 2));
    let next = billing::current_term(tenant.id).await?;
    assert_eq!((next.plan_id, next.starts_at), (premium.id, maldives(2027, 2, 1)));

    Ok(())
}
