use laravel::db::AnyTransaction;

/// Which billing reminders went out, so each goes once: what it's about (an invoice or a term)
/// and which reminder, such as `due_soon` or `overdue_2`.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("billing_reminders", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("tenant_id").references("tenants").cascade_on_delete();
            table.uuid("subject_id");
            table.string("kind");
            table.timestamps();

            table.unique(["subject_id", "kind"]);
        })
        .await
}
