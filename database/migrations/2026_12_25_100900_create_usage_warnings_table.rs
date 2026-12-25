use laravel::db::AnyTransaction;

/// Which usage warnings an organization's admins were sent each term, so each goes out once: a
/// limit (`seats`, `storage`, or a workflow type) and the share of it reached (80 or 100).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("usage_warnings", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("subscription_id")
                .references("subscriptions")
                .cascade_on_delete();
            table.string("limit_name");
            table.integer("threshold");
            table.timestamps();

            table.unique(["subscription_id", "limit_name", "threshold"]);
        })
        .await
}
