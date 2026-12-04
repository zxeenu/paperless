use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tenants", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.string("slug").unique();
            table.timestamps();
        })
        .await
}
