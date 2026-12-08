use laravel::db::AnyTransaction;

/// Values platform admins chose for the settings listed in `PlatformConfigKey`, which apply to
/// the whole platform. A key without a row uses its default.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dynamic_platform_configs", |table| {
            table.uuid("id").primary();
            table.string("key").unique();
            table.json("value");

            table
                .foreign_uuid("updated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();
        })
        .await
}
