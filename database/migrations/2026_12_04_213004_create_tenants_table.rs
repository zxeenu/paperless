use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tenants", |table| {
            table.uuid("id").primary();
            table.string("name");
            table.string("slug").unique();
            table.string("domain").unique();
            table.string("timezone").default("UTC");
            // Where it's taxed (an ISO 3166 country code) and as what (`general` or `tourism`):
            // with `tax_rates`, the tax on what it's charged.
            table.string("region").length(2).default("MV");
            table.string("tax_category").default("general");
            table.timestamps();
        })
        .await
}
