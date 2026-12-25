use laravel::event::{Event, listener};
use laravel::model::Created;

use crate::billing;
use crate::models::Tenant;

/// Starts every new organization on the free plan, in the transaction that creates it, however
/// it's created: registration, `organization:create`, a platform admin, or a factory.
#[listener(at_dispatch)]
pub async fn start_on_the_free_plan(event: Event<Created<Tenant>>) -> laravel::Result<()> {
    billing::start_free_term(event.model.id).await?;

    Ok(())
}
