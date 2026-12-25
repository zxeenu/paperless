use laravel::console::{Console, command};

use crate::billing;
use crate::models::{Plan, Tenant};

/// Put an organization on a plan from now, such as the platform's own organization on Unlimited.
/// A new term starts at once and the payment is never asked for.
#[command("organization:plan")]
async fn organization_plan(
    /// The organization's slug.
    tenant: String,
    /// The plan's name, as on the Plans page.
    plan: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(organization) = Tenant::query().filter(Tenant::slug.eq(&tenant)).first().await? else {
        console.error(format!("There's no organization `{tenant}`."));
        return Ok(1);
    };
    let Some(plan) = Plan::query()
        .filter(Plan::name.eq(&plan) & Plan::archived_at.is_null())
        .first()
        .await?
    else {
        console.error(format!("There's no plan `{plan}` on offer."));
        return Ok(1);
    };

    billing::start_term(organization.id, &plan, laravel::now().timestamp()).await?;
    console.success(format!("{} is on {} from now.", organization.name, plan.name));

    Ok(0)
}
