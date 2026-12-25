use laravel::db::AnyTransaction;

/// The lines of an order, each keeping what was bought as it was then: the plan and its price
/// (or the prorated difference), or a pack of workflows with its size and price.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_items", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("order_id").references("orders").cascade_on_delete();
            table.string("description");
            table.foreign_uuid("plan_id").nullable().references("plans").null_on_delete();
            table
                .foreign_uuid("plan_workflow_top_up_id")
                .nullable()
                .references("plan_workflow_top_ups")
                .null_on_delete();
            // On a pack: its workflow type and how many workflows one adds.
            table.string("workflow_type").nullable();
            table.big_integer("workflows").nullable();
            table.big_integer("quantity").default(1);
            // In the currency's smallest unit.
            table.big_integer("unit_price_minor");
            table.big_integer("amount_minor");
            table.string("currency").length(3);
            table.timestamps();
        })
        .await
}
