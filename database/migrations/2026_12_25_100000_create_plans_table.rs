use laravel::db::AnyTransaction;

/// What organizations may subscribe to, set up by platform admins: a price per month or year
/// and the seats and storage it allows. Workflow types and their limits are in `plan_workflows`.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("plans", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.text("description").nullable();
            // In the currency's smallest unit, such as laari.
            table.big_integer("price_minor").default(0);
            table.string("currency").length(3);
            // `month` or `year`; empty on unlimited plans, whose terms never end.
            table.string("interval").nullable();
            // Empty means no limit.
            table.big_integer("max_seats").nullable();
            table.big_integer("max_storage_bytes").nullable();
            // No limits at all, every workflow type, no price and no end. Only platform admins
            // give it; organizations can't request it.
            table.boolean("unlimited").default(false);
            // The plan every organization starts on and falls back to. Exactly one.
            table.boolean("is_default").default(false);
            // Offered only to the organizations in `plan_tenants`, and not on the landing page.
            table.boolean("private").default(false);
            table.timestamp("archived_at").nullable();
            table.timestamps();
        })
        .await
}
