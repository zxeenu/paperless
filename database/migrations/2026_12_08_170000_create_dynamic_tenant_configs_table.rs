use laravel::db::AnyTransaction;

/// Values an organization chose for the settings listed in `ConfigKey`. A key without a row uses
/// its default.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("dynamic_tenant_configs", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.string("key");
            table.json("value");

            table
                .foreign_uuid("updated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table.unique(["tenant_id", "key"]);
        })
        .await
}
