use laravel::db::AnyTransaction;

/// Some roles must always exist unchanged, so an organization can't lock itself out: today that is
/// each organization's Admin role.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("roles", |table| {
            table.boolean("protected").default(false);
        })
        .await?;

    tx.query("UPDATE roles SET protected = TRUE WHERE name = 'Admin' AND deleted_at IS NULL")
        .statement()
        .await?;

    Ok(())
}
