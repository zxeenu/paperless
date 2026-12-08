use laravel::db::AnyTransaction;

/// Which notifications go out, and on which channels, at three levels. The platform sets each one
/// on or off and says whether organizations may change it; an organization does the same for its
/// members; a member chooses where allowed. A missing row inherits from the level above.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("platform_notification_settings", |table| {
            table.uuid("id").primary();
            table.string("type");
            table.string("channel");
            table.boolean("enabled");
            table.boolean("overridable");

            table
                .foreign_uuid("updated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table.unique(["type", "channel"]);
        })
        .await?;

    tx.schema()
        .create("tenant_notification_settings", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.string("type");
            table.string("channel");
            table.boolean("enabled");
            table.boolean("overridable");

            table
                .foreign_uuid("updated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table.unique(["tenant_id", "type", "channel"]);
        })
        .await?;

    tx.schema()
        .create("user_notification_settings", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.foreign_uuid("user_id").references("users");
            table.string("type");
            table.string("channel");
            table.boolean("enabled");

            table.timestamps();

            table.unique(["tenant_id", "user_id", "type", "channel"]);
        })
        .await
}
