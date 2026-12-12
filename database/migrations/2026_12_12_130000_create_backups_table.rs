use laravel::db::AnyTransaction;

/// Each successful nightly backup, written by the `backup` container in production
/// (`infra/production/backup/backup.sh`), so the heartbeat can say when the last one was and ops
/// are alerted when they stop.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("backups", |table| {
            table.id();

            // restic's short id, for `restic restore <id>`.
            table.string("snapshot_id");
            // The database dump and the bucket together, as they were backed up.
            table.big_integer("size_bytes");
            table.timestamp("started_at");
            table.timestamp("finished_at");

            table.index(["finished_at"]);
        })
        .await
}
