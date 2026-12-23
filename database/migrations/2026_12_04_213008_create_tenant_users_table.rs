use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tenant_users", |table| {
            table.uuid("id").primary();
            table.uuid("tenant_id").index();
            table.uuid("user_id").index();
            table.string("role").default("customer");
            table.timestamps();

            table.unique(["tenant_id", "user_id"]);
        })
        .await
}
