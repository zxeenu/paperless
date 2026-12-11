use laravel::db::AnyTransaction;

/// What browsers reported the Content-Security-Policy blocked, or would have: one row per kind of
/// violation (directive, what was blocked, which page), counted, so repeats don't grow the table.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("csp_violations", |table| {
            table.uuid("id").primary();

            // Such as `script-src-elem`.
            table.string("directive");
            // `inline`, `eval`, a scheme such as `data`, or the origin a resource came from.
            table.string("blocked");
            // The page's path, with ids replaced by `{id}`.
            table.string("page");
            // The script and line that caused it, when the browser says.
            table.string("source").nullable();
            // The first report as sent, cut to 4 KB, with whoever sent it.
            table.text("sample");
            table.string("ip_address").nullable();
            table.text("user_agent").nullable();

            table.integer("occurrences").default(1);
            table.timestamp("first_seen_at");
            table.timestamp("last_seen_at");

            table.unique(["directive", "blocked", "page"]);
            table.index(["first_seen_at"]);
            table.index(["last_seen_at"]);
        })
        .await
}
