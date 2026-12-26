// Tests read what's stored directly, across organizations, to check it.
#![allow(clippy::disallowed_methods)]

use app::billing::{self, GivenFrom};
use app::features;
use app::jobs::RenewTerms;
use app::models::{
    DynamicPlatformConfig, Invoice, InvoiceLine, InvoiceStatus, Order, OrderStatus, Payment, PaymentProvider,
    PaymentStatus, PermissionName, Plan, PlatformConfigKey, TaxCategory, TaxRate, Tenant, User,
};
use app::testing::{member_with, notify_uploaded};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, civil};
use serde_json::json;

const PLATFORM: &str = "platform.paperless.test";
const PDF: &[u8] = b"%PDF-1.7\n% a transfer slip\n";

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

async fn charge_tax(on: bool) -> laravel::Result<()> {
    DynamicPlatformConfig::set(PlatformConfigKey::ChargeTax, json!(on), None).await
}

/// An organization with billing on, given Premium (555.56 MVR a month, 600.00 with GST) on 10 January 2027.
async fn given_premium(app: &Application, status: OrderStatus) -> laravel::Result<(Tenant, User, User, Order)> {
    laravel::feature::activate(features::billing).await?;
    let tenant = Tenant::factory().create().await?;
    let admin = member_with(&tenant, &[PermissionName::ManageOrganization]).await?;
    let platform_admin = User::factory().admin().create().await?;

    app.travel_to(maldives(2027, 1, 10));
    let order = billing::give_plan(
        tenant.id,
        &plan("Premium").await?,
        GivenFrom::Now,
        status,
        &platform_admin,
        None,
        None,
    )
    .await?;

    Ok((tenant, admin, platform_admin, order))
}

async fn invoices_of(tenant: &Tenant) -> laravel::Result<Vec<Invoice>> {
    Invoice::query()
        .filter(Invoice::tenant_id.eq(tenant.id))
        .order_by(Invoice::number.asc())
        .get()
        .await
}

#[laravel::test]
async fn charges_carry_the_tax_of_the_organizations_region_and_category(app: Application) -> laravel::Result<()> {
    // Off where the platform isn't registered for tax.
    charge_tax(false).await?;
    let (_, _, _, order) = given_premium(&app, OrderStatus::Paid).await?;
    assert_eq!(
        (order.tax_name.clone(), order.total().to_string()),
        (None, "555.56 MVR".to_string())
    );

    charge_tax(true).await?;
    let (tenant, admin, _, order) = given_premium(&app, OrderStatus::Paid).await?;
    assert_eq!(
        (
            order.tax_name.as_deref(),
            order.tax_rate.as_deref(),
            order.tax().to_string()
        ),
        (Some("GST"), Some("8.00"), "44.44 MVR".to_string())
    );
    let payment = Payment::query()
        .filter(Payment::order_id.eq(Some(order.id)))
        .first_or_fail()
        .await?;
    assert_eq!(payment.amount().to_string(), "600.00 MVR");
    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("tax.name", "GST")
        .equals("orders.0.tax.amount", "44.44 MVR")
        .equals("orders.0.total", "600.00 MVR");

    let (mut resort, _, platform_admin, _) = given_premium(&app, OrderStatus::Waived).await?;
    app.patch(format!("/platform/tenants/{}", resort.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({
            "name": resort.name, "slug": resort.slug, "domain": resort.domain,
            "region": "mv", "tax_category": "tourism",
        }))
        .await
        .assert_redirect();
    resort = Tenant::find_or_fail(resort.id).await?;
    assert_eq!(
        (resort.region.as_str(), resort.tax_category),
        ("MV", TaxCategory::Tourism)
    );
    let mut order = billing::request_plan(resort.id, &plan("Starter").await?, &platform_admin, None).await?;
    billing::decide(&mut order, OrderStatus::AwaitingPayment, &platform_admin, None, None).await?;
    assert_eq!(
        (order.tax_name.as_deref(), order.tax().to_string()),
        (Some("T-GST"), "47.22 MVR".to_string())
    );

    // Only regions with tax rates can be chosen.
    app.patch(format!("/platform/tenants/{}", resort.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "name": resort.name, "slug": resort.slug, "domain": resort.domain, "region": "ZZ" }))
        .await
        .assert_invalid(&["region"]);

    Ok(())
}

#[laravel::test]
async fn a_new_tax_rate_ends_the_one_before_it(app: Application) -> laravel::Result<()> {
    let platform_admin = User::factory().admin().create().await?;
    let add = |starts_on: &'static str, rate: &'static str| {
        app.post("/platform/tax-rates")
            .header("Host", PLATFORM)
            .acting_as(&platform_admin)
            .json(json!({ "region": "MV", "category": "general", "name": "GST", "rate": rate, "starts_on": starts_on }))
    };

    add("2027-07-01", "10").await.assert_redirect();
    add("2027-06-01", "9").await.assert_invalid(&["starts_on"]);
    add("2027-08-01", "8.125").await.assert_invalid(&["rate"]);

    let rates = TaxRate::query()
        .filter(TaxRate::region.eq("MV") & TaxRate::category.eq(TaxCategory::General))
        .order_by(TaxRate::valid_from.asc())
        .get()
        .await?;
    let july = civil::date(2027, 7, 1)
        .at(0, 0, 0, 0)
        .in_tz(billing::TIMEZONE)?
        .timestamp();
    assert_eq!(rates.len(), 2);
    assert_eq!((rates[0].rate.as_str(), rates[0].valid_until), ("8.00", Some(july)));
    assert_eq!((rates[1].rate.as_str(), rates[1].valid_until), ("10.00", None));

    let tenant = Tenant::factory().create().await?;
    let tenant = Tenant::find_or_fail(tenant.id).await?;
    assert_eq!(
        billing::tax::rate_for(&tenant, maldives(2027, 6, 30))
            .await?
            .unwrap()
            .rate,
        "8.00"
    );
    assert_eq!(
        billing::tax::rate_for(&tenant, maldives(2027, 7, 1))
            .await?
            .unwrap()
            .rate,
        "10.00"
    );

    app.get("/platform/tax-rates")
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_inertia()
        .component("Platform/TaxRates/Index")
        .has_count("rates", 3);

    Ok(())
}

#[laravel::test]
async fn billed_monthly_requests_are_invoiced_on_the_first_with_tax(app: Application) -> laravel::Result<()> {
    let (tenant, admin, platform_admin, order) = given_premium(&app, OrderStatus::ActiveUnpaid).await?;
    // Billed monthly, the invoice carries the tax.
    assert_eq!(order.tax_name, None);

    app.travel_to(maldives(2027, 1, 20));
    app.job(RenewTerms).await.assert_succeeded();
    assert!(invoices_of(&tenant).await?.is_empty());

    app.travel_to(maldives(2027, 2, 1));
    app.job(RenewTerms).await.assert_succeeded();
    app.job(RenewTerms).await.assert_succeeded();
    let invoices = invoices_of(&tenant).await?;
    assert_eq!(invoices.len(), 1);
    let invoice = &invoices[0];
    assert_eq!(invoice.number, "INV-2027-0001");
    assert_eq!(
        (
            invoice.subtotal().to_string(),
            invoice.tax().to_string(),
            invoice.total().to_string()
        ),
        (
            "555.56 MVR".to_string(),
            "44.44 MVR".to_string(),
            "600.00 MVR".to_string()
        )
    );
    assert_eq!(invoice.status, InvoiceStatus::Open);
    let lines = InvoiceLine::query()
        .filter(InvoiceLine::invoice_id.eq(invoice.id))
        .get()
        .await?;
    assert_eq!(lines.len(), 1);
    assert_eq!(Order::find_or_fail(order.id).await?.invoice_id, Some(invoice.id));

    app.get("/organization/plan")
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("invoices.0.number", "INV-2027-0001")
        .equals("invoices.0.total", "600.00 MVR")
        .equals("invoices.0.overdue", false)
        .equals("orders.0.invoice_number", "INV-2027-0001");

    // Overdue after 14 days.
    app.travel_to(maldives(2027, 2, 16));
    app.get("/platform/billing")
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_inertia()
        .equals("invoices.0.number", "INV-2027-0001")
        .equals("invoices.0.overdue", true);

    let settle = |body: serde_json::Value| {
        app.post(format!("/platform/invoices/{}/settlement", invoice.id))
            .header("Host", PLATFORM)
            .acting_as(&platform_admin)
            .json(body)
    };
    settle(json!({ "status": "paid" })).await.assert_redirect();
    settle(json!({ "status": "paid" })).await.assert_status(409);
    assert_eq!(Invoice::find_or_fail(invoice.id).await?.status, InvoiceStatus::Paid);
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    let payment = Payment::query()
        .filter(Payment::invoice_id.eq(Some(invoice.id)))
        .first_or_fail()
        .await?;
    assert_eq!(
        (payment.provider, payment.status, payment.amount_minor),
        (PaymentProvider::Manual, PaymentStatus::Approved, 60_000)
    );

    Ok(())
}

#[laravel::test]
async fn an_invoice_is_paid_by_slip_or_voided_with_a_reason(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake("s3")?;
    let (tenant, admin, platform_admin, order) = given_premium(&app, OrderStatus::ActiveUnpaid).await?;

    // Issued now, rather than on the 1st.
    app.post(format!("/platform/tenants/{}/invoices", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();
    let invoice = invoices_of(&tenant).await?.remove(0);
    assert_eq!(invoice.total().to_string(), "600.00 MVR");

    let response = app
        .post(format!("/organization/invoices/{}/payments", invoice.id))
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "content_type": "application/pdf", "size_bytes": PDF.len(), "filename": "slip.pdf" }))
        .await;
    response.assert_created();
    let key = response.json()["key"].as_str().expect("a storage key").to_string();
    storage::put(&key, PDF.to_vec()).await?;
    notify_uploaded(&app, &key).await;
    let payment = Payment::query()
        .filter(Payment::invoice_id.eq(Some(invoice.id)))
        .first_or_fail()
        .await?;
    assert_eq!(
        (payment.status, payment.amount_minor),
        (PaymentStatus::InReview, 60_000)
    );

    app.post(format!("/platform/payments/{}/review", payment.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .json(json!({ "approved": true }))
        .await
        .assert_redirect();
    assert_eq!(Invoice::find_or_fail(invoice.id).await?.status, InvoiceStatus::Paid);
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Paid);
    // The approved slip is the payment; none is made up beside it.
    assert_eq!(
        Payment::query()
            .filter(Payment::invoice_id.eq(Some(invoice.id)))
            .count()
            .await?,
        1
    );

    // Another tenant's invoice isn't this organization's to pay.
    let (other, _, _, other_order) = given_premium(&app, OrderStatus::ActiveUnpaid).await?;
    app.post("/platform/invoice-runs")
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .await
        .assert_redirect();
    let other_invoice = invoices_of(&other).await?.remove(0);
    assert_eq!(other_invoice.number, "INV-2027-0002");
    app.post(format!("/organization/invoices/{}/payments", other_invoice.id))
        .header("Host", &tenant.domain)
        .acting_as(&admin)
        .json(json!({ "content_type": "application/pdf", "size_bytes": 10 }))
        .await
        .assert_not_found();

    let void = |body: serde_json::Value| {
        app.post(format!("/platform/invoices/{}/settlement", other_invoice.id))
            .header("Host", PLATFORM)
            .acting_as(&platform_admin)
            .json(body)
    };
    void(json!({ "status": "void" })).await.assert_invalid(&["reason"]);
    void(json!({ "status": "void", "reason": "Billed twice by mistake." }))
        .await
        .assert_redirect();
    let other_invoice = Invoice::find_or_fail(other_invoice.id).await?;
    assert_eq!(
        (other_invoice.status, other_invoice.reason.as_deref()),
        (InvoiceStatus::Void, Some("Billed twice by mistake."))
    );
    assert_eq!(Order::find_or_fail(other_order.id).await?.status, OrderStatus::Waived);

    Ok(())
}

#[laravel::test]
async fn issuing_an_invoice_is_refused_while_impersonating(app: Application) -> laravel::Result<()> {
    let (tenant, _, platform_admin, _) = given_premium(&app, OrderStatus::ActiveUnpaid).await?;
    let impersonator = User::factory().admin().create().await?;

    app.post(format!("/platform/tenants/{}/invoices", tenant.id))
        .header("Host", PLATFORM)
        .acting_as(&platform_admin)
        .with_session(json!({ "impersonator_id": impersonator.id, "impersonated_tenant_id": tenant.id }))
        .await
        .assert_forbidden();
    assert!(invoices_of(&tenant).await?.is_empty());

    Ok(())
}
