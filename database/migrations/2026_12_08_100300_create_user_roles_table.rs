use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_roles", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.foreign_uuid("user_id").references("users").restrict_on_delete();
            table.uuid("role_id");

            table.timestamp("expires_at").nullable();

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

            table
                .foreign(["role_id", "tenant_id"])
                .references("roles", ["id", "tenant_id"])
                .restrict_on_delete();

            table.index(["tenant_id", "user_id"]);
        })
        .await
}
