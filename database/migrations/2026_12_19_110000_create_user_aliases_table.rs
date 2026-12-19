use laravel::db::AnyTransaction;

/// A person's name written in another language, such as Dhivehi, one per language. Accounts are
/// shared across organizations, so only the person themselves sets these; each organization offers
/// the languages it uses. A language turned off keeps the names written in it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_aliases", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("user_id").references("users").cascade_on_delete();
            // A `languages.code`.
            table.string("language_code");
            table.string("name");
            table.timestamps();

            table.unique(["user_id", "language_code"]);
        })
        .await
}
