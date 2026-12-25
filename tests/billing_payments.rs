// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::billing::{self, CurrentPlan};
use app::features;
use app::models::{
    Document, DynamicPlatformConfig, Order, OrderStatus, Payment, PaymentProvider, PaymentStatus, PermissionName, Plan,
    PlatformConfigKey, Tenant, User, WorkflowType,
};
use app::testing::{member_with, notify_uploaded};
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const PLATFORM: &str = "platform.paperless.test";
const PDF: &[u8] = b"%PDF-1.7\n% a transfer slip\n";

/// An organization with billing on, an admin, and a Starter request awaiting payment.
async fn awaiting_payment() -> laravel::Result<(Tenant, User, Order)> {
    laravel::feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(&tenant, &[PermissionName::ManageOrganization]).await?;
    let starter = Plan::query().filter(Plan::name.eq("Starter")).first_or_fail().await?;
    let mut order = billing::request_plan(tenant.id, &starter, &admin, None).await?;
    let platform_admin = User::factory().admin().create().await?;
    billing::decide(&mut order, OrderStatus::AwaitingPayment, &platform_admin, None, None).await?;

    Ok((tenant, admin, order))
}

async fn send_slip(app: &Application, tenant: &Tenant, admin: &User, order: &Order, body: Value) -> TestResponse {
    app.post(format!("/organization/orders/{}/payments", order.id))
        .header("Host", &tenant.domain)
        .acting_as(admin)
        .json(body)
        .await
}

/// Starts a slip upload, and puts `bytes` in storage as the browser would.
async fn upload_slip(
    app: &Application,
    tenant: &Tenant,
    admin: &User,
    order: &Order,
    content_type: &str,
    bytes: &[u8],
) -> laravel::Result<Payment> {
    let response = send_slip(
        app,
        tenant,
        admin,
        order,
        json!({ "content_type": content_type, "size_bytes": bytes.len(), "filename": "receipt.pdf", "reference": "TRX-42" }),
    )
    .await;
    response.assert_created();
    let key = response.json()["key"].as_str().expect("a storage key").to_string();
    storage::put(&key, bytes.to_vec()).await?;
    notify_uploaded(app, &key).await;

    Payment::query()
        .filter(Payment::order_id.eq(order.id))
        .order_by(Payment::created_at.desc())
        .first_or_fail()
        .await
}

async fn review(app: &Application, payment: &Payment, body: Value) -> TestResponse {
    let platform_admin = User::factory().admin().create().await.unwrap();
    app.post(format!("/platform/payments/{}/review", payment.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(body)
        .await
}

#[laravel::test]
async fn an_approved_slip_pays_for_the_request(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let (tenant, admin, order) = awaiting_payment().await?;
    DynamicPlatformConfig::set(
        PlatformConfigKey::BankDetails,
        json!("BML 7730000123456\nPaperless Pvt Ltd"),
        None,
    )
    .await?;

    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("orders.0.status", "awaiting_payment")
        .equals("bank_details", "BML 7730000123456\nPaperless Pvt Ltd");

    let payment = upload_slip(&app, &tenant, &admin, &order, "application/pdf", PDF).await?;
    assert_eq!(payment.status, PaymentStatus::InReview);
    assert_eq!(payment.provider, PaymentProvider::BankSlip);
    assert_eq!(payment.reference.as_deref(), Some("TRX-42"));
    assert_eq!(payment.amount_minor, 30_000);

    // A second slip waits until this one is reviewed.
    send_slip(
        &app,
        &tenant,
        &admin,
        &order,
        json!({ "content_type": "image/png", "size_bytes": 10 }),
    )
    .await
    .assert_status(409);

    let platform_admin = User::factory().admin().create().await?;
    let slip = app
        .get(format!("/platform/payments/{}/slip", payment.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await;
    slip.assert_ok();
    assert!(
        slip.header("content-disposition")
            .unwrap_or_default()
            .starts_with("attachment")
    );

    app.get("/platform/billing")
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_inertia()
        .equals("open.0.payments.0.status", "in_review")
        .equals("open.0.payments.0.filename", "receipt.pdf");

    review(&app, &payment, json!({ "approved": true }))
        .await
        .assert_redirect();

    let order = Order::find_or_fail(order.id).await?;
    assert_eq!(order.status, OrderStatus::Paid);
    assert_eq!(Payment::find_or_fail(payment.id).await?.status, PaymentStatus::Approved);
    let term = billing::current_term(tenant.id).await?;
    assert_eq!(Plan::find_or_fail(term.plan_id).await?.name, "Starter");
    review(&app, &payment, json!({ "approved": true }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn a_rejected_slip_can_be_sent_again(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let (tenant, admin, order) = awaiting_payment().await?;
    let payment = upload_slip(&app, &tenant, &admin, &order, "application/pdf", PDF).await?;

    review(&app, &payment, json!({ "approved": false }))
        .await
        .assert_invalid(&["reason"]);
    review(
        &app,
        &payment,
        json!({ "approved": false, "reason": "The amount is short" }),
    )
    .await
    .assert_redirect();

    let rejected = Payment::find_or_fail(payment.id).await?;
    assert_eq!(rejected.status, PaymentStatus::Rejected);
    assert_eq!(rejected.reason.as_deref(), Some("The amount is short"));
    assert_eq!(
        Order::find_or_fail(order.id).await?.status,
        OrderStatus::AwaitingPayment
    );
    assert_eq!(CurrentPlan::load(tenant.id).await?.plan.name, "Free");

    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("orders.0.payments.0.status", "rejected")
        .equals("orders.0.payments.0.reason", "The amount is short");

    let again = upload_slip(&app, &tenant, &admin, &order, "application/pdf", PDF).await?;
    assert_eq!(again.status, PaymentStatus::InReview);

    Ok(())
}

#[laravel::test]
async fn a_slip_that_isnt_what_it_says_is_turned_away(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let (tenant, admin, order) = awaiting_payment().await?;

    send_slip(
        &app,
        &tenant,
        &admin,
        &order,
        json!({ "content_type": "text/html", "size_bytes": 10 }),
    )
    .await
    .assert_invalid(&["content_type"]);
    send_slip(
        &app,
        &tenant,
        &admin,
        &order,
        json!({ "content_type": "application/pdf", "size_bytes": 11 * 1024 * 1024 }),
    )
    .await
    .assert_invalid(&["size_bytes"]);

    let payment = upload_slip(
        &app,
        &tenant,
        &admin,
        &order,
        "application/pdf",
        b"<html>not a pdf</html>",
    )
    .await?;
    assert_eq!(payment.status, PaymentStatus::Rejected);
    assert!(payment.reason.is_some());
    let slip = Document::find_or_fail(payment.document_id.unwrap()).await?;
    assert!(slip.deleted_at.is_some());

    Ok(())
}

#[laravel::test]
async fn slips_are_only_for_requests_awaiting_payment(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    laravel::feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(&tenant, &[PermissionName::ManageOrganization]).await?;
    let starter = Plan::query().filter(Plan::name.eq("Starter")).first_or_fail().await?;
    let order = billing::request_plan(tenant.id, &starter, &admin, None).await?;

    send_slip(
        &app,
        &tenant,
        &admin,
        &order,
        json!({ "content_type": "application/pdf", "size_bytes": 10 }),
    )
    .await
    .assert_status(409);

    // Another organization's request isn't found.
    let (other, other_admin, _) = awaiting_payment().await?;
    send_slip(
        &app,
        &other,
        &other_admin,
        &order,
        json!({ "content_type": "application/pdf", "size_bytes": 10 }),
    )
    .await
    .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn marking_a_request_paid_records_the_payment(app: Application) -> laravel::Result<()> {
    let (tenant, _, order) = awaiting_payment().await?;
    let platform_admin = User::factory().admin().create().await?;

    app.post(format!("/platform/orders/{}/decision", order.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "status": "paid" }))
        .await
        .assert_redirect();

    let payment = Payment::query()
        .filter(Payment::order_id.eq(order.id))
        .first_or_fail()
        .await?;
    assert_eq!(
        (payment.provider, payment.status),
        (PaymentProvider::Manual, PaymentStatus::Approved)
    );
    assert_eq!(payment.amount_minor, 30_000);
    assert_eq!(
        CurrentPlan::load(tenant.id)
            .await?
            .limits
            .workflow(WorkflowType::ElectronicSignature),
        Some(Some(100))
    );

    Ok(())
}
