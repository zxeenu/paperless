use laravel::db::AnyTransaction;

/// Values for the settings listed in `ConfigKey`, at three levels: the platform's for every
/// organization, the platform's for one organization, and the organization's own. Each platform
/// rule says whether the level below may change it. A key without a row inherits from above, and
/// in the end uses its default.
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
        .await?;

    tx.schema()
        .create("platform_config_rules", |table| {
            table.uuid("id").primary();
            table.string("key").unique();
            table.json("value");
            table.boolean("overridable");

            table
                .foreign_uuid("updated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("tenant_config_rules", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.string("key");
            table.json("value");
            table.boolean("overridable");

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
