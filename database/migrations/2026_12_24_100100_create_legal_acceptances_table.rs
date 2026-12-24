use laravel::db::AnyTransaction;

/// Who agreed to which version of a legal document (`resources/legal/`), when and from where: the
/// evidence that they did. Never changed or removed (app_user may only add to it: `db:grants`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("legal_acceptances", |table| {
            table.uuid("id").primary();
            table.string("kind");
            // The file's date, such as `2026-12-24`.
            table.string("version");
            // Of the English text they agreed to, so an edited file is a new version.
            table.string("sha256");
            // No foreign keys, as for the other audit tables: an agreement outlives the account and
            // the organization it was made in.
            table.uuid("user_id");
            table.uuid("tenant_id").nullable();

            // As they were called then, since names and emails change.
            table.string("user_name");
            table.string("user_email");

            table.string("ip_address").nullable();
            table.text("user_agent").nullable();
            // When they agreed.
            table.timestamp("created_at");

            table.unique(["user_id", "sha256"]);
            table.index(["kind", "version"]);
        })
        .await
}
