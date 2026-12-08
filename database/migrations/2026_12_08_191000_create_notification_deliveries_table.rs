use laravel::db::AnyTransaction;

/// Every notification meant for someone, on each channel: sent, or skipped because a setting
/// turned it off. Sent in-app rows are the person's inbox.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notification_deliveries", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.foreign_uuid("user_id").references("users");
            table.string("type");
            table.string("channel");
            table.string("status");
            table.string("skipped_by").nullable();

            table.string("title");
            table.text("body");
            table.string("path").nullable();

            table.timestamp("read_at").nullable();

            table.timestamps();

            table.index(["tenant_id", "user_id", "channel", "status", "read_at"]);
            table.index(["tenant_id", "created_at"]);
        })
        .await
}
