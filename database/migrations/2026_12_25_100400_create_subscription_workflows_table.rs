use laravel::db::AnyTransaction;

use crate::billing;
use crate::models::Tenant;

/// Each workflow type's limit as a term's plan had it when the term started.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("subscription_workflows", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("subscription_id")
                .references("subscriptions")
                .cascade_on_delete();
            // A `WorkflowType`, such as `electronic_signature`.
            table.string("workflow_type");
            // Empty means no limit.
            table.big_integer("max_per_term").nullable();
            table.timestamps();

            table.unique(["subscription_id", "workflow_type"]);
        })
        .await?;

    for tenant in Tenant::all().await? {
        billing::start_free_term(tenant.id).await?;
    }

    Ok(())
}
