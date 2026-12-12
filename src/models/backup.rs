use laravel::model::model;
use laravel::time::Timestamp;

/// One successful nightly backup, recorded by the `backup` container in production
/// (`infra/production/backup/backup.sh`) straight into the database. Read by the heartbeat and
/// `ops::check_health`.
#[model]
pub struct Backup {
    pub id: i64,
    pub snapshot_id: String,
    pub size_bytes: i64,
    pub started_at: Timestamp,
    pub finished_at: Timestamp,
}

impl Backup {
    /// The most recent backup, if there's ever been one.
    pub async fn latest() -> laravel::Result<Option<Self>> {
        Self::query().order_by(Self::finished_at.desc()).first().await
    }
}
