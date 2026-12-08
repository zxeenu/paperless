use laravel::db::AnyTransaction;

/// Whose recalls need approval in an organization: nobody (no row, or `off`), `everyone`, or the
/// `selected` members listed in `recall_approval_members`.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("recall_approval_policies", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.string("scope");

            table
                .foreign_uuid("updated_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();

            table.timestamps();

            table.unique("tenant_id");
        })
        .await?;

    tx.schema()
        .create("recall_approval_members", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants");
            table.foreign_uuid("user_id").references("users");

            table.timestamps();

            table.unique(["tenant_id", "user_id"]);
        })
        .await
}
