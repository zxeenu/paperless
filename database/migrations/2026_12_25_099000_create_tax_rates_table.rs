use laravel::db::AnyTransaction;

use crate::billing;

/// The tax charged in each region on each category of organization, from when to when. A change
/// of rate is a new row from its start, so earlier charges keep the rate they were charged. Then
/// the rates every server starts with (`billing::tax::seed_tax_rates`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tax_rates", |table| {
            table.uuid("id").primary();
            // An ISO 3166 country code, such as `MV`.
            table.string("region").length(2);
            // `general` or `tourism`.
            table.string("category");
            // Shown on charges, such as `GST`.
            table.string("name");
            // A percentage as written, such as `8.00`: text, as SQLite keeps decimals as floats.
            table.string("rate").length(10);
            table.timestamp("valid_from");
            // Empty while it's in force.
            table.timestamp("valid_until").nullable();
            table.timestamps();

            table.index(["region", "category", "valid_from"]);
        })
        .await?;

    billing::tax::seed_tax_rates().await
}
