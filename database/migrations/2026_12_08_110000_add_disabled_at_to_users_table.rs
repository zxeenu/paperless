use laravel::db::AnyTransaction;

/// Platform admins disable sign-in for a user without deleting them.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.timestamp("disabled_at").nullable();
            table
                .foreign_uuid("disabled_by_user_id")
                .nullable()
                .references("users")
                .restrict_on_delete();
        })
        .await
}
