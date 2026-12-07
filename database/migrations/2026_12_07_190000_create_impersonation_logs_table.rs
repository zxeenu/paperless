use laravel::db::AnyTransaction;

/// Every request made while someone impersonates another user, so their actions can be traced
/// back to the real person.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("impersonation_logs", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("tenant_id").nullable().references("tenants");
            table
                .foreign_uuid("impersonator_id")
                .references("users")
                .restrict_on_delete();
            table.foreign_uuid("user_id").references("users").restrict_on_delete();

            table.string("method");
            table.string("path");
            table.text("query").nullable();
            table.string("route").nullable();
            table.integer("status");

            table.string("ip_address").nullable();
            table.text("user_agent").nullable();

            table.timestamp("created_at");

            table.index(["impersonator_id", "created_at"]);
            table.index(["user_id", "created_at"]);
            table.index(["tenant_id", "created_at"]);
        })
        .await
}
