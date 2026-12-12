#!/bin/sh
# Restores one snapshot (default: the latest) into the database and the bucket, replacing what
# they hold. Run by infra/production/restore.sh, which stops the app first; see the runbook in
# infra/production/README.md.
#
#   restore [snapshot id]
set -eu
. /usr/local/lib/backup-lib.sh

require_repository

snapshot=${1:-latest}
target=/staging/restore
rm -rf "$target"

log "Restoring snapshot $snapshot from $RESTIC_REPOSITORY."
restic restore "$snapshot" --tag paperless --target "$target" --verify
dump="$target$STAGING/postgres/paperless.dump"
bucket="$target$STAGING/bucket"
[ -f "$dump" ] || { echo "The snapshot has no database dump at $STAGING/postgres/paperless.dump." >&2; exit 1; }
[ -d "$bucket" ] || { echo "The snapshot has no bucket mirror at $STAGING/bucket." >&2; exit 1; }

log "Restoring the database as $PGUSER."
# The schema is dropped and made again rather than cleaned, so tables added since the snapshot
# don't survive into it. Run as migration_user (restore.sh passes it), which owns the database:
# what it restores is its own, and app_user's default privileges cover it.
psql --quiet --no-psqlrc --set ON_ERROR_STOP=1 \
    --command "DROP SCHEMA public CASCADE" --command "CREATE SCHEMA public"
pg_restore --no-owner --no-privileges --exit-on-error --single-transaction \
    --dbname="$PGDATABASE" "$dump"

log "Restoring the bucket."
rclone mkdir "rustfs:$AWS_BUCKET"
rclone sync "$bucket" "rustfs:$AWS_BUCKET" --checksum --stats-one-line --stats=0

rm -rf "$target"
log "Restored snapshot $snapshot."
