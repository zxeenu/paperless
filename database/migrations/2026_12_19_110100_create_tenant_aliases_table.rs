use laravel::db::AnyTransaction;

/// The organization's name written in another language it uses, one per language, set by those
/// who manage it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tenant_aliases", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            // A `languages.code`.
            table.string("language_code");
            table.string("name");
            table.timestamps();

            table.unique(["tenant_id", "language_code"]);
        })
        .await
}
