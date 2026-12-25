#!/usr/bin/env sh
# Restores a backup into this server's stack: the database and the bucket are replaced by the
# snapshot's, then the app is migrated, set up and checked. Times each step. See README
# "Backups and restoring" for the whole runbook.
#
#   ./restore.sh deploy-2026-12-09                 # the latest snapshot, then start everything
#   ./restore.sh deploy-2026-12-09 1a2b3c4d        # a particular snapshot (restic snapshots)
#   REHEARSAL=1 ./restore.sh deploy-2026-12-09     # a rehearsal on another machine
#   BUILD_LOCALLY=1 ./restore.sh deploy-2026-12-09 # build the app here instead of pulling it
#
# The tag is the build to run afterwards: the one that was live when the snapshot was taken, or
# a newer one. A rehearsal starts only the app and Reverb: no queue worker, scheduler or
# backups, so nothing restored is sent to real people and nothing is written to the repository.
set -eu
cd "$(dirname "$0")"
. ./lib.sh

if [ $# -lt 1 ] || [ $# -gt 2 ]; then
    echo "Usage: $0 <tag> [snapshot]" >&2
    exit 1
fi
export IMAGE_TAG="$1"
snapshot="${2:-latest}"
rehearsal="${REHEARSAL:-0}"

started=$(date +%s)
step_started=$started
step() {
    now=$(date +%s)
    [ "$now" = "$started" ] || echo "    ($((now - step_started))s)"
    step_started=$now
    echo "==> $*"
}

if [ "$rehearsal" != 1 ]; then
    printf 'This replaces the database and every stored file with snapshot %s. Type "restore" to go on: ' "$snapshot"
    read -r answer
    [ "$answer" = restore ] || exit 1
fi

if [ "${BUILD_LOCALLY:-0}" = 1 ]; then
    step "Building $IMAGE_TAG and the backup image"
    docker compose -f docker-compose.yml -f docker-compose.build.yml build app
else
    step "Pulling $IMAGE_TAG and building the backup image"
    docker compose pull app
fi
docker compose build backup

step "Stopping everything that writes"
docker compose stop app queue scheduler reverb backup

# Traefik too: the app reaches storage at s3.DOMAIN through it.
step "Starting the database, storage with upload notifications off, ClamAV and Traefik"
ensure_network
start_database
(
    export RUSTFS_NOTIFY_ENABLE=false
    compose storage up -d --wait
)
compose auxiliaries up -d
compose proxy up -d --wait
# Stays up through the checks below, and after them if they find problems.
maintenance_on

# As migration_user, so the restored tables are its own and db:grants can set app_user's share.
step "Restoring snapshot $snapshot"
(
    use_migration_user
    docker compose run --rm --no-deps -e PGUSER -e PGPASSWORD backup restore "$snapshot"
)

step "Turning upload notifications back on"
compose storage up -d --wait

step "Migrating and setting up storage"
(
    use_migration_user
    docker compose run --rm --no-deps -e DATABASE_URL app migrate --force
    docker compose run --rm --no-deps -e DATABASE_URL app db:grants
    docker compose run --rm --no-deps -e DATABASE_URL app db:seed permissions --force
)
docker compose run --rm --no-deps app setup
# The seal's key isn't in the backup; a new server makes its own.
docker compose run --rm --no-deps app seal:generate

step "Starting the app"
if [ "$rehearsal" = 1 ]; then
    docker compose up -d --wait app reverb
else
    docker compose up -d --remove-orphans --wait --wait-timeout 120
fi

step "Checking storage against the database, and the signed copies"
checks=0
docker compose run --rm --no-deps app storage:audit || checks=1
docker compose run --rm --no-deps app signing:check || checks=1

step "Done"
echo "Restored snapshot $snapshot and started $IMAGE_TAG in $(($(date +%s) - started))s."
if [ "$checks" = 1 ]; then
    echo "A check above found problems, so the maintenance page stays up; look, then ./maintenance.sh off to let people in." >&2
else
    maintenance_off
fi
if [ "$rehearsal" = 1 ]; then
    echo "Rehearsal: the queue worker, scheduler and backups are stopped. Don't start them here." >&2
elif ! grep -q '^IMAGE_TAG=' .env; then
    printf '\nIMAGE_TAG=%s\n' "$IMAGE_TAG" >> .env
else
    sed -i "s/^IMAGE_TAG=.*/IMAGE_TAG=$IMAGE_TAG/" .env
fi
exit "$checks"
