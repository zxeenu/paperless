use laravel::db::AnyTransaction;

/// Every change to a person's account, append-only: who changed it (and who was impersonating
/// them), in which organization, what changed, and when.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_logs", |table| {
            table.uuid("id").primary();

            // The account it's about.
            table.foreign_uuid("user_id").references("users").cascade_on_delete();
            // The organization it happened in; `None` for the account itself (name, password,
            // sign-in, two-factor), which every organization they belong to sees.
            table
                .foreign_uuid("tenant_id")
                .nullable()
                .references("tenants")
                .cascade_on_delete();

            table
                .foreign_uuid("actor_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table
                .foreign_uuid("impersonator_id")
                .nullable()
                .references("users")
                .null_on_delete();

            // As they were called then, since names and emails change.
            table.string("actor_name").nullable();
            table.string("actor_email").nullable();
            table.string("impersonator_name").nullable();
            table.string("impersonator_email").nullable();
            table.string("tenant_name").nullable();

            table.string("action");
            table.json("metadata").nullable();

            table.timestamp("created_at");

            table.index(["user_id", "created_at"]);
            table.index(["tenant_id", "user_id", "created_at"]);
        })
        .await
}
