use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("permissions", |table| {
            table.uuid("id").primary();
            table.string("name").unique();
            table.timestamps();
        })
        .await
}
