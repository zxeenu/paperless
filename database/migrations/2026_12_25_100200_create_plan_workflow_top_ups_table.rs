use laravel::db::AnyTransaction;

use crate::billing;

/// Packs of extra workflows of one type that organizations on a plan may buy for their current
/// term. A type can offer several sizes; a retired pack is archived so past requests keep it.
/// Then the plans every server starts with (`billing::seed_plans`), now that their tables exist.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plan_workflow_top_ups", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("plan_workflow_id")
                .references("plan_workflows")
                .cascade_on_delete();
            // How many workflows one pack adds.
            table.big_integer("workflows");
            // In the currency's smallest unit, such as laari.
            table.big_integer("price_minor");
            table.string("currency").length(3);
            table.timestamp("archived_at").nullable();
            table.timestamps();
        })
        .await?;

    billing::seed_plans().await
}
