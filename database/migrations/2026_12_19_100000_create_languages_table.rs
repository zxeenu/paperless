use laravel::db::AnyTransaction;
use laravel::model::create;

use crate::models::{Language, LanguageDirection};

/// The languages organizations may use besides English, which is built in. Platform admins add
/// and turn them on and off; one turned off keeps whatever was written in it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("languages", |table| {
            table.uuid("id").primary();

            // Such as `dv`, as interface translations and saved names refer to it.
            table.string("code").unique();
            // In English, such as `Dhivehi`.
            table.string("name");
            // In the language itself, such as `ދިވެހި`.
            table.string("native_name");
            table.string("direction").default("ltr");
            table.boolean("enabled").default(true);

            table.timestamps();
        })
        .await?;

    create!(Language {
        code: "dv",
        name: "Dhivehi",
        native_name: "ދިވެހި",
        direction: LanguageDirection::Rtl,
    })
    .await?;

    Ok(())
}
