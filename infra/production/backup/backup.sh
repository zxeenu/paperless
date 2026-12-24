#!/bin/sh
# Takes one backup: the database first, then the bucket, so every file a record points at is in
# the same snapshot. Then applies retention and, on Sundays, checks part of the repository.
#
#   docker compose exec backup backup
set -eu
. /usr/local/lib/backup-lib.sh

require_repository

started=$(date +%s)
mkdir -p "$STAGING/postgres" "$STAGING/bucket"

# Created only when restic says there's none: a wrong password or key must fail and alert, not
# read as a missing repository.
status=0
restic cat config >/dev/null 2>&1 || status=$?
case $status in
    0) ;;
    10)
        log "No repository at $RESTIC_REPOSITORY yet; creating it."
        restic init
        ;;
    12)
        echo "BACKUP_PASSWORD doesn't open the repository at $RESTIC_REPOSITORY." >&2
        exit 1
        ;;
    *)
        echo "Couldn't read the repository at $RESTIC_REPOSITORY; check BACKUP_ACCESS_KEY_ID and BACKUP_SECRET_ACCESS_KEY, and that it can be reached:" >&2
        restic cat config >/dev/null || true
        exit 1
        ;;
esac

log "Dumping the database."
# Uncompressed, so restic can deduplicate one night's dump against the last; restic compresses.
pg_dump --format=custom --compress=0 --file="$STAGING/postgres/paperless.dump.partial"
mv "$STAGING/postgres/paperless.dump.partial" "$STAGING/postgres/paperless.dump"

log "Mirroring the bucket."
rclone sync "rustfs:$AWS_BUCKET" "$STAGING/bucket" --checksum --stats-one-line --stats=0

log "Backing up."
restic backup "$STAGING" --exclude "$STAGING/restore" --tag paperless --host "${DOMAIN:-paperless}"

# Recorded in the database for the heartbeat, which warns when backups stop. Not part of this
# snapshot, since the dump was taken first, so a restored database lacks its own snapshot's row.
snapshot=$(restic snapshots latest --tag paperless --json)
psql --quiet --no-psqlrc --set ON_ERROR_STOP=1 \
    --set snapshot="$(echo "$snapshot" | jq -r '.[0].short_id')" \
    --set size="$(echo "$snapshot" | jq -r '.[0].summary.total_bytes_processed // 0')" \
    --set started="$started" <<'SQL'
INSERT INTO backups (snapshot_id, size_bytes, started_at, finished_at)
VALUES (:'snapshot', :size, to_timestamp(:started) AT TIME ZONE 'UTC', now() AT TIME ZONE 'UTC');
SQL

restic forget --tag paperless --keep-daily 30 --keep-monthly 12 --prune

if [ "$(date +%u)" = 7 ]; then
    log "Checking a tenth of the repository's data."
    restic check --read-data-subset=10%
fi

log "Backup finished in $(($(date +%s) - started))s."
