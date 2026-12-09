use laravel::db::AnyTransaction;

/// Every time a feature flag was switched, and by whom, since the flags table only keeps the
/// current value.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("feature_changes", |table| {
            table.uuid("id").primary();

            table.string("feature");
            table.foreign_uuid("tenant_id").nullable().references("tenants");
            table.boolean("active");
            // Empty when switched from the console.
            table
                .foreign_uuid("changed_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamp("created_at");

            table.index(["feature", "created_at"]);
            table.index(["tenant_id", "created_at"]);
        })
        .await
}
