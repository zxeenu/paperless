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

if ! restic cat config >/dev/null 2>&1; then
    log "No repository at $RESTIC_REPOSITORY yet; creating it."
    restic init
fi

log "Dumping the database."
# Uncompressed, so restic can deduplicate one night's dump against the last; restic compresses.
pg_dump --format=custom --compress=0 --file="$STAGING/postgres/paperless.dump.partial"
mv "$STAGING/postgres/paperless.dump.partial" "$STAGING/postgres/paperless.dump"

log "Mirroring the bucket."
rclone sync "rustfs:$AWS_BUCKET" "$STAGING/bucket" --checksum --stats-one-line --stats=0

log "Backing up."
restic backup "$STAGING" --exclude "$STAGING/restore" --tag paperless --host "${DOMAIN:-paperless}"

restic forget --tag paperless --keep-daily 30 --keep-monthly 12 --prune

if [ "$(date +%u)" = 7 ]; then
    log "Checking a tenth of the repository's data."
    restic check --read-data-subset=10%
fi

log "Backup finished in $(($(date +%s) - started))s."
