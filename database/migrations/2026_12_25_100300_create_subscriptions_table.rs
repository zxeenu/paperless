use laravel::db::AnyTransaction;

/// Each organization's terms on a plan, one row per term. A term keeps the price and limits its
/// plan had when it started: a plan's raised limits apply at once, its cuts from the next term.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("subscriptions", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            table.foreign_uuid("plan_id").references("plans").restrict_on_delete();
            table.timestamp("starts_at");
            // Empty on unlimited plans, which never end.
            table.timestamp("ends_at").nullable();
            // In the currency's smallest unit, as the plan's price was when the term started.
            table.big_integer("price_minor");
            table.string("currency").length(3);
            table.big_integer("max_seats").nullable();
            table.big_integer("max_storage_bytes").nullable();
            // A downgrade waiting for the next term.
            table
                .foreign_uuid("next_plan_id")
                .nullable()
                .references("plans")
                .restrict_on_delete();
            // Renewed when it ends, without a request, as `renewal_payment` says. Set by platform
            // admins and carried to the next term.
            table.boolean("renews_automatically").default(false);
            // `bill_monthly`, `pay_ahead` or `waived`.
            table.string("renewal_payment").default("pay_ahead");
            // A price agreed for renewing; empty for the plan's price on the day. Cleared when
            // the next term is on another plan.
            table.big_integer("renewal_price_minor").nullable();
            table.timestamps();

            table.index(["tenant_id", "starts_at"]);
        })
        .await
}
