use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_signature_documents", |table| {
            table.uuid("id").primary();

            table.foreign_uuid("user_id").references("users").restrict_on_delete();

            table
                .foreign_uuid("document_id")
                .references("documents")
                .restrict_on_delete();

            table.string("name").nullable();

            table.timestamp("deleted_at").nullable();

            table.timestamps();

            table.unique(["user_id", "document_id"]);

            table.index(["user_id", "deleted_at"]);
        })
        .await
}
