#![allow(clippy::disallowed_methods)]

use app::billing::{self, GivenFrom};
use app::features;
use app::jobs::RenewTerms;
use app::models::{Order, OrderStatus, PermissionName, Plan, RenewalPayment, Tenant, User};
use app::testing::member_with;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";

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

/// An organization with billing on, on Premium from 1 January 2027 with the payment waived.
async fn on_premium(app: &Application) -> laravel::Result<(Tenant, User, User)> {
    laravel::feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(&tenant, &[PermissionName::ManageOrganization]).await?;
    let platform_admin = User::factory().admin().create().await?;

    app.travel_to(maldives(2027, 1, 1));
    billing::give_plan(
        tenant.id,
        &plan("Premium").await?,
        GivenFrom::Now,
        OrderStatus::Waived,
        &platform_admin,
        None,
        None,
    )
    .await?;

    Ok((tenant, admin, platform_admin))
}

async fn set_renewal(
    app: &Application,
    tenant: &Tenant,
    platform_admin: &User,
    body: serde_json::Value,
) -> laravel::testing::TestResponse {
    app.put(format!("/platform/tenants/{}/renewal", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(platform_admin)
        .json(body)
        .await
}

async fn latest_order(tenant: &Tenant) -> laravel::Result<Order> {
    Order::unscoped()
        .filter(Order::tenant_id.eq(tenant.id))
        .order_by(Order::created_at.desc())
        .first_or_fail()
        .await
}

#[laravel::test]
async fn an_automatic_renewal_is_billed_monthly_or_waived_at_the_price_agreed(app: Application) -> laravel::Result<()> {
    let (tenant, admin, platform_admin) = on_premium(&app).await?;
    let premium = plan("Premium").await?;

    set_renewal(
        &app,
        &tenant,
        &platform_admin,
        json!({ "automatic": true, "payment": "bill_monthly", "price": "450" }),
    )
    .await
    .assert_redirect();
    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("term.next_term.plan_name", "Premium")
        .equals("term.next_term.renews", "bill_monthly")
        .equals("term.next_term.price", "450.00 MVR");

    app.travel_to(maldives(2027, 2, 2));
    app.job(RenewTerms).await.assert_succeeded();
    let term = billing::current_term(tenant.id).await?;
    assert_eq!((term.plan_id, term.starts_at), (premium.id, maldives(2027, 2, 1)));
    assert!(term.renews_automatically);
    assert_eq!(term.renewal_price_minor, Some(45_000));
    let order = latest_order(&tenant).await?;
    assert_eq!(
        (order.status, order.amount().to_string(), order.subscription_id),
        (OrderStatus::ActiveUnpaid, "450.00 MVR".to_string(), Some(term.id))
    );

    set_renewal(
        &app,
        &tenant,
        &platform_admin,
        json!({ "automatic": true, "payment": "waived" }),
    )
    .await
    .assert_redirect();
    app.travel_to(maldives(2027, 3, 2));
    app.job(RenewTerms).await.assert_succeeded();
    let order = latest_order(&tenant).await?;
    assert_eq!((order.status, order.amount().minor), (OrderStatus::Waived, 0));
    assert_eq!(billing::current_term(tenant.id).await?.plan_id, premium.id);

    Ok(())
}

#[laravel::test]
async fn paying_ahead_renews_once_paid_and_drops_to_free_when_not(app: Application) -> laravel::Result<()> {
    let (tenant, _, platform_admin) = on_premium(&app).await?;
    let premium = plan("Premium").await?;
    set_renewal(
        &app,
        &tenant,
        &platform_admin,
        json!({ "automatic": true, "payment": "pay_ahead" }),
    )
    .await
    .assert_redirect();

    // More than 7 days before the end, nothing is asked yet.
    app.travel_to(maldives(2027, 1, 20));
    app.job(RenewTerms).await.assert_succeeded();
    assert_eq!(latest_order(&tenant).await?.status, OrderStatus::Waived);

    app.travel_to(maldives(2027, 1, 26));
    app.job(RenewTerms).await.assert_succeeded();
    app.job(RenewTerms).await.assert_succeeded();
    let renewal = latest_order(&tenant).await?;
    assert_eq!(
        (renewal.status, renewal.amount().to_string()),
        (OrderStatus::AwaitingPayment, "600.00 MVR".to_string())
    );
    assert_eq!(
        Order::unscoped()
            .filter(Order::tenant_id.eq(tenant.id) & Order::status.eq(OrderStatus::AwaitingPayment))
            .count()
            .await?,
        1
    );

    app.post(format!("/platform/orders/{}/decision", renewal.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "status": "paid" }))
        .await
        .assert_redirect();
    app.travel_to(maldives(2027, 2, 2));
    let term = billing::current_term(tenant.id).await?;
    assert_eq!((term.plan_id, term.starts_at), (premium.id, maldives(2027, 2, 1)));
    assert!(term.renews_automatically);

    // The next renewal goes unpaid: it's cancelled and the organization drops to free.
    app.travel_to(maldives(2027, 2, 26));
    app.job(RenewTerms).await.assert_succeeded();
    let unpaid = latest_order(&tenant).await?;
    assert_eq!(unpaid.status, OrderStatus::AwaitingPayment);
    app.travel_to(maldives(2027, 3, 2));
    app.job(RenewTerms).await.assert_succeeded();
    let term = billing::current_term(tenant.id).await?;
    assert_eq!(term.plan_id, Plan::default_plan().await?.id);
    assert!(!term.renews_automatically);
    let unpaid = Order::unscoped().find_or_fail(unpaid.id).await?;
    assert_eq!(unpaid.status, OrderStatus::Cancelled);
    assert!(unpaid.reason.is_some());

    Ok(())
}

#[laravel::test]
async fn choosing_free_needs_no_decision_and_stops_renewing(app: Application) -> laravel::Result<()> {
    let (tenant, admin, platform_admin) = on_premium(&app).await?;
    let free = Plan::default_plan().await?;
    set_renewal(
        &app,
        &tenant,
        &platform_admin,
        json!({ "automatic": true, "payment": "pay_ahead" }),
    )
    .await
    .assert_redirect();
    app.travel_to(maldives(2027, 1, 26));
    app.job(RenewTerms).await.assert_succeeded();
    let renewal = latest_order(&tenant).await?;

    app.post("/organization/orders")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "kind": "plan", "plan_id": free.id }))
        .await
        .assert_redirect();

    assert_eq!(
        Order::unscoped().find_or_fail(renewal.id).await?.status,
        OrderStatus::Cancelled
    );
    let chosen = Order::unscoped()
        .filter(Order::tenant_id.eq(tenant.id) & Order::plan_id.eq(free.id))
        .first_or_fail()
        .await?;
    assert_eq!((chosen.status, chosen.plan_id), (OrderStatus::Waived, Some(free.id)));
    let term = billing::current_term(tenant.id).await?;
    assert_eq!(term.next_plan_id, Some(free.id));
    assert!(!term.renews_automatically);

    app.travel_to(maldives(2027, 2, 2));
    assert_eq!(billing::current_term(tenant.id).await?.plan_id, free.id);

    Ok(())
}

#[laravel::test]
async fn a_plan_given_from_the_end_of_the_term_takes_the_next_one(app: Application) -> laravel::Result<()> {
    let (tenant, _, platform_admin) = on_premium(&app).await?;
    let (premium, starter) = (plan("Premium").await?, plan("Starter").await?);
    set_renewal(
        &app,
        &tenant,
        &platform_admin,
        json!({ "automatic": true, "payment": "bill_monthly", "price": "450" }),
    )
    .await
    .assert_redirect();

    app.put(format!("/platform/tenants/{}/plan", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "plan_id": starter.id, "status": "active_unpaid", "starts": "term_end" }))
        .await
        .assert_redirect();
    let term = billing::current_term(tenant.id).await?;
    assert_eq!((term.plan_id, term.next_plan_id), (premium.id, Some(starter.id)));

    // The queued plan comes before renewing; the price agreed for Premium doesn't carry over.
    app.travel_to(maldives(2027, 2, 2));
    let next = billing::current_term(tenant.id).await?;
    assert_eq!((next.plan_id, next.starts_at), (starter.id, maldives(2027, 2, 1)));
    assert!(next.renews_automatically);
    assert_eq!(next.renewal_payment, RenewalPayment::BillMonthly);
    assert_eq!(next.renewal_price_minor, None);

    // Unlimited never ends, so nothing can follow it.
    let unlimited = Plan::query().filter(Plan::unlimited.eq(true)).first_or_fail().await?;
    billing::give_plan(
        tenant.id,
        &unlimited,
        GivenFrom::Now,
        OrderStatus::Waived,
        &platform_admin,
        None,
        None,
    )
    .await?;
    app.put(format!("/platform/tenants/{}/plan", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "plan_id": starter.id, "status": "waived", "starts": "term_end" }))
        .await
        .assert_invalid(&["starts"]);
    set_renewal(
        &app,
        &tenant,
        &platform_admin,
        json!({ "automatic": true, "payment": "waived" }),
    )
    .await
    .assert_invalid(&["automatic"]);

    Ok(())
}

#[laravel::test]
async fn private_plans_renew_and_archived_ones_dont(app: Application) -> laravel::Result<()> {
    let (tenant, _, platform_admin) = on_premium(&app).await?;
    let premium = plan("Premium").await?;
    set_renewal(
        &app,
        &tenant,
        &platform_admin,
        json!({ "automatic": true, "payment": "waived" }),
    )
    .await
    .assert_redirect();

    // Private and offered to no one, it still renews for the organization on it.
    premium.clone().update().private(true).await?;
    app.travel_to(maldives(2027, 2, 2));
    assert_eq!(billing::current_term(tenant.id).await?.plan_id, premium.id);

    premium.clone().update().archived_at(Some(maldives(2027, 2, 2))).await?;
    app.travel_to(maldives(2027, 3, 2));
    assert_eq!(
        billing::current_term(tenant.id).await?.plan_id,
        Plan::default_plan().await?.id
    );

    Ok(())
}

#[laravel::test]
async fn a_term_can_be_ended_early_to_try_renewals(app: Application) -> laravel::Result<()> {
    let (tenant, _, platform_admin) = on_premium(&app).await?;
    let premium = plan("Premium").await?;
    set_renewal(
        &app,
        &tenant,
        &platform_admin,
        json!({ "automatic": true, "payment": "pay_ahead" }),
    )
    .await
    .assert_redirect();
    let end_term = |in_days: i64| {
        app.post(format!("/platform/tenants/{}/term-end", tenant.id))
            .header("Host", PLATFORM)
            .acting_as(&platform_admin)
            .json(json!({ "in_days": in_days }))
    };

    // In 3 days: inside the week before the end, so the renewal is asked for.
    end_term(3).await.assert_redirect();
    let renewal = latest_order(&tenant).await?;
    assert_eq!(renewal.status, OrderStatus::AwaitingPayment);

    // Now, unpaid: it drops to free.
    end_term(0).await.assert_redirect();
    let term = billing::current_term(tenant.id).await?;
    assert_eq!(term.plan_id, Plan::default_plan().await?.id);
    assert_ne!(term.plan_id, premium.id);

    Ok(())
}
