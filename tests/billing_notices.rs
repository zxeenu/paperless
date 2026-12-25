// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::billing::{self, GivenFrom};
use app::features;
use app::jobs::RenewTerms;
use app::models::{
    Invoice, NotificationChannel, NotificationDelivery, NotificationType, Order, OrderStatus, Payment, PermissionName,
    Plan, RenewalPayment, Tenant, User,
};
use app::testing::{member_with, notify_uploaded};
use laravel::db::sqlx::types::uuid;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use laravel::{feature, mail, storage};
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";
const PDF: &[u8] = b"%PDF-1.7\n% a transfer slip\n";

fn with_ops_group() -> Application {
    app::testing::configure()
        .with_envs([
            ("TELEGRAM_BOT_TOKEN", "test-token"),
            ("TELEGRAM_OPS_CHAT_ID", "-1001234"),
            ("TELEGRAM_BILLING_TOPIC_ID", "9"),
            ("CI", ""),
        ])
        .create()
}

fn maldives(year: i16, month: i8, day: i8) -> Timestamp {
    civil::date(year, month, day)
        .at(10, 0, 0, 0)
        .in_tz(billing::TIMEZONE)
        .unwrap()
        .timestamp()
}

async fn plan(name: &str) -> laravel::Result<Plan> {
    Plan::query().filter(Plan::name.eq(name)).first_or_fail().await
}

/// An organization with billing on and an admin who manages it.
async fn organization() -> laravel::Result<(Tenant, User, User)> {
    feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(&tenant, &[PermissionName::ManageOrganization]).await?;
    let platform_admin = User::factory().admin().create().await?;

    Ok((tenant, admin, platform_admin))
}

/// What `user`'s inbox got of `kind`, oldest first, as (title, body).
async fn inbox(user: &User, kind: NotificationType) -> laravel::Result<Vec<(String, String)>> {
    Ok(NotificationDelivery::query()
        .filter(
            NotificationDelivery::user_id.eq(user.id)
                & NotificationDelivery::r#type.eq(kind)
                & NotificationDelivery::channel.eq(NotificationChannel::InApp),
        )
        .order_by(NotificationDelivery::created_at.asc())
        .get()
        .await?
        .into_iter()
        .map(|delivery| (delivery.title, delivery.body))
        .collect())
}

fn billing_post(http: &client::HttpFake, headline: &str, tenant: &Tenant) {
    http.assert_sent(|request| {
        let message = request.data();
        let text = message["text"].as_str().unwrap_or_default();

        request.url() == "https://api.telegram.org/bottest-token/sendMessage"
            && message["message_thread_id"] == 9
            && text.contains(headline)
            && text.contains(&tenant.name)
            && text.contains("/platform/billing")
    });
}

#[laravel::test(app = with_ops_group)]
async fn requests_and_slips_reach_the_ops_group_and_decisions_reach_the_organization(
    app: Application,
) -> laravel::Result<()> {
    let _mail = mail::fake();
    let _disk = storage::fake("s3")?;
    let http = client::fake();
    feature::fake(features::telegram, true);
    feature::fake(features::ops_telegram, true);
    let (tenant, admin, platform_admin) = organization().await?;
    app.travel_to(maldives(2027, 1, 11));

    app.post("/organization/orders")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "kind": "plan", "plan_id": plan("Premium").await?.id }))
        .await
        .assert_redirect();
    billing_post(&http, "New request", &tenant);
    app.get("/platform/navigation")
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_ok()
        .assert_json_path("billing_waiting", 1);

    let order = Order::query()
        .filter(Order::tenant_id.eq(tenant.id))
        .order_by(Order::created_at.desc())
        .first_or_fail()
        .await?;
    app.post(format!("/platform/orders/{}/decision", order.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "status": "awaiting_payment" }))
        .await
        .assert_redirect();
    let told = inbox(&admin, NotificationType::RequestDecided).await?;
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, "Payment is needed for your request");
    assert!(told[0].1.contains("Premium"), "{}", told[0].1);

    let response = app
        .post(format!("/organization/orders/{}/payments", order.id))
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "content_type": "application/pdf", "size_bytes": PDF.len(), "filename": "slip.pdf" }))
        .await;
    response.assert_created();
    let key = response.json()["key"].as_str().expect("a storage key").to_string();
    storage::put(&key, PDF.to_vec()).await?;
    notify_uploaded(&app, &key).await;
    billing_post(&http, "Transfer slip to review", &tenant);

    let payment = Payment::query()
        .filter(Payment::order_id.eq(Some(order.id)))
        .first_or_fail()
        .await?;
    app.post(format!("/platform/payments/{}/review", payment.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "approved": false, "reason": "The amount is short" }))
        .await
        .assert_redirect();
    let told = inbox(&admin, NotificationType::PaymentReviewed).await?;
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, "Your transfer slip was rejected");
    assert!(told[0].1.contains("The amount is short"), "{}", told[0].1);

    Ok(())
}

#[laravel::test]
async fn invoices_are_announced_then_reminded_of_once_each(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let (tenant, admin, platform_admin) = organization().await?;
    app.travel_to(maldives(2027, 1, 10));
    billing::give_plan(
        tenant.id,
        &plan("Premium").await?,
        GivenFrom::Now,
        OrderStatus::ActiveUnpaid,
        &platform_admin,
        None,
        None,
    )
    .await?;

    let run = async |day: Timestamp| {
        app.travel_to(day);
        app.job(RenewTerms).await.assert_succeeded();
    };
    run(maldives(2027, 2, 1)).await;
    let invoice = Invoice::query()
        .filter(Invoice::tenant_id.eq(tenant.id))
        .first_or_fail()
        .await?;
    run(maldives(2027, 2, 5)).await;
    run(maldives(2027, 2, 13)).await;
    run(maldives(2027, 2, 14)).await;
    run(maldives(2027, 2, 17)).await;
    run(maldives(2027, 2, 18)).await;
    run(maldives(2027, 2, 25)).await;

    let titles: Vec<String> = inbox(&admin, NotificationType::Invoice)
        .await?
        .into_iter()
        .map(|(title, _)| title)
        .collect();
    let number = &invoice.number;
    assert_eq!(
        titles,
        [
            format!("Invoice {number} was issued"),
            format!("Invoice {number} is due soon"),
            format!("Invoice {number} is overdue"),
            format!("Invoice {number} is overdue"),
        ]
    );

    // Voided, it's said why.
    app.post(format!("/platform/invoices/{}/settlement", invoice.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "status": "void", "reason": "Agreed as a trial" }))
        .await
        .assert_redirect();
    let told = inbox(&admin, NotificationType::Invoice).await?;
    assert_eq!(
        told.last().map(|(title, _)| title.clone()),
        Some(format!("Invoice {number} was voided"))
    );
    assert!(told.last().is_some_and(|(_, body)| body.contains("Agreed as a trial")));

    Ok(())
}

#[laravel::test]
async fn admins_hear_before_a_term_ends_or_its_renewal_goes_unpaid(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let (dropping, dropping_admin, platform_admin) = organization().await?;
    let renewing = Tenant::factory().create().await?;
    let renewing_admin = member_with(&renewing, &[PermissionName::ManageOrganization]).await?;
    app.travel_to(maldives(2027, 1, 10));
    for tenant in [&dropping, &renewing] {
        billing::give_plan(
            tenant.id,
            &plan("Starter").await?,
            GivenFrom::Now,
            OrderStatus::Waived,
            &platform_admin,
            None,
            None,
        )
        .await?;
    }
    billing::current_term(renewing.id)
        .await?
        .update()
        .renews_automatically(true)
        .renewal_payment(RenewalPayment::PayAhead)
        .await?;

    // The terms end on 10 February.
    for day in [2, 4, 5, 9] {
        app.travel_to(maldives(2027, 2, day));
        app.job(RenewTerms).await.assert_succeeded();
    }

    let titles = async |user: &User| -> laravel::Result<Vec<String>> {
        Ok(inbox(user, NotificationType::TermEnding)
            .await?
            .into_iter()
            .map(|(title, _)| title)
            .collect())
    };
    assert_eq!(titles(&dropping_admin).await?, ["Your plan ends 2027-02-10"]);
    assert_eq!(
        titles(&renewing_admin).await?,
        ["Pay to renew Starter", "Pay to renew Starter"]
    );

    Ok(())
}

#[laravel::test]
async fn platform_admins_see_one_organizations_plan_and_billing(app: Application) -> laravel::Result<()> {
    let (tenant, _, platform_admin) = organization().await?;
    billing::give_plan(
        tenant.id,
        &plan("Premium").await?,
        GivenFrom::Now,
        OrderStatus::ActiveUnpaid,
        &platform_admin,
        None,
        None,
    )
    .await?;

    app.get(format!("/platform/tenants/{}/plan", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_inertia()
        .component("Platform/Tenants/Plan")
        .equals("tenant.name", tenant.name.as_str())
        .equals("term.plan_name", "Premium")
        .equals("plan.name", "Premium")
        .equals("usage.seats.limit", 20)
        .equals("orders.0.status", "active_unpaid")
        .equals("billing_enabled", true);

    app.get(format!("/platform/tenants/{}/plan", uuid::Uuid::max()))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_status(404);
    app.get(format!("/platform/tenants/{}/plan", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&member_with(&tenant, &[PermissionName::ManageOrganization]).await?)
        .await
        .assert_forbidden();

    Ok(())
}
