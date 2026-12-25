use laravel::queue::{Queueable, job};

use crate::billing;
use crate::models::Tenant;

/// Hands over every organization's ended term (the scheduled plan, an automatic renewal, or free)
/// and asks for pay-ahead renewals due within `billing::renewals::PAY_AHEAD_DAYS`. Runs hourly,
/// as terms end at the time of day they started. Then, on the 1st, bills each organization for
/// last month (`billing::invoices`), and sends the reminders due (`billing::notices`). Does
/// nothing while billing is off.
#[derive(Queueable)]
pub struct RenewTerms;

#[job]
impl RenewTerms {
    pub async fn handle(self) -> laravel::Result<()> {
        if !billing::enabled().await? {
            return Ok(());
        }

        // One organization going wrong mustn't hold up the others; it's tried again next run.
        for tenant in Tenant::query().get().await? {
            if let Err(error) = renew(&tenant).await {
                tracing::warn!(tenant_id = %tenant.id, %error, "Couldn't renew or bill an organization");
            }
        }

        Ok(())
    }
}

async fn renew(tenant: &Tenant) -> laravel::Result<()> {
    let term = billing::current_term(tenant.id).await?;
    if let Some(order) = billing::renewals::prepare_renewal(tenant.id).await? {
        tracing::info!(tenant_id = %tenant.id, order_id = %order.id, term_id = %term.id, "Asked for a pay-ahead renewal");
    }
    for invoice in billing::invoices::issue_monthly(tenant).await? {
        tracing::info!(tenant_id = %tenant.id, invoice = %invoice.number, "Issued an invoice");
    }
    billing::notices::send_reminders(tenant, &term).await;

    Ok(())
}
