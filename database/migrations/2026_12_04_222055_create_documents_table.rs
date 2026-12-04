use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("documents", |table| {
            table.uuid("id").primary();

            table.string("storage_key").unique();
            table.string("original_filename");
            table.string("content_type");
            table.uuid("tenant_id").nullable().index();

            table.timestamp("upload_started").use_current();
            table.timestamp("upload_ended").nullable();

            table.timestamps();
        })
        .await
}
