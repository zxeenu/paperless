use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");

            table.string("name");
            table.string("description").nullable();

            // Roles that must always exist unchanged, so an organization can't lock itself out:
            // today each organization's Admin role.
            table.boolean("protected").default(false);

            table.timestamp("deactivated_at").nullable();
            table
                .foreign_uuid("deactivated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamp("deleted_at").nullable();
            table
                .foreign_uuid("deleted_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            // Lets the grant tables reference (id, tenant_id), so a grant can't cross tenants.
            table.unique(["id", "tenant_id"]);

            table.index(["tenant_id", "deactivated_at", "deleted_at"]);
        })
        .await
}
