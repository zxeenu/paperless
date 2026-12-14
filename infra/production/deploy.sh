#!/usr/bin/env sh
# Rolls out a published image: pulls ghcr.io/…:<tag> (built by CI from a deploy-* tag), starts
# the other projects (database, storage, auxiliaries, proxy) if they aren't running, puts up the
# maintenance page, stops the queue worker and scheduler, runs migrations, replaces the app's
# containers and takes the page down once the new app is healthy. If anything fails on the way,
# the page stays up, since the previous version can't be trusted on a half-migrated schema. The tag goes into .env, so later `docker compose`
# commands use the same image, and rolling back is ./deploy.sh <an earlier tag>.
#
#   ./deploy.sh deploy-2026-12-09
#   BUILD_LOCALLY=1 ./deploy.sh deploy-2026-12-09     # build here instead of pulling
set -eu
cd "$(dirname "$0")"
. ./lib.sh

if [ $# -ne 1 ]; then
    echo "Usage: $0 <tag>, such as deploy-2026-12-09 (see the repository's tags or GHCR)." >&2
    exit 1
fi

previous=$(sed -n 's/^IMAGE_TAG=//p' .env)
export IMAGE_TAG="$1"
image="$(sed -n 's/^IMAGE=//p' .env)"
image="${image:-ghcr.io/zxeenu/paperless}"

if [ "${BUILD_LOCALLY:-0}" = 1 ]; then
    docker compose -f docker-compose.yml -f docker-compose.build.yml build app
else
    docker compose pull app
fi
docker image inspect "$image:$IMAGE_TAG" >/dev/null
docker compose build backup

start_dependencies

maintenance_on
trap 'echo "The deploy failed; the maintenance page stays up. Fix it and deploy again, or ./maintenance.sh off to let people back in." >&2' EXIT
# No old code writes while the schema changes. Running jobs get a minute to finish.
docker compose stop --timeout 60 queue scheduler

# As migration_user, the only one that can change tables; the app keeps app_user.
(
    use_migration_user
    docker compose run --rm --no-deps -e DATABASE_URL app migrate --force
    docker compose run --rm --no-deps -e DATABASE_URL app db:grants
    docker compose run --rm --no-deps -e DATABASE_URL app db:seed permissions --force
)
if ! docker compose up -d --remove-orphans --wait --wait-timeout 120; then
    echo "$image:$IMAGE_TAG did not become healthy; .env still points at ${previous:-the previous image}." >&2
    echo "Migrations have run. To roll back: ./deploy.sh $previous" >&2
    exit 1
fi
trap - EXIT
maintenance_off

if grep -q '^IMAGE_TAG=' .env; then
    sed -i "s/^IMAGE_TAG=.*/IMAGE_TAG=$IMAGE_TAG/" .env
else
    printf '\nIMAGE_TAG=%s\n' "$IMAGE_TAG" >> .env
fi
echo "Deployed $image:$IMAGE_TAG (previously ${previous:-none})."

# The registry keeps every published image, so only the five newest stay on disk.
docker image ls "$image" --format '{{.CreatedAt}}\t{{.Tag}}' \
    | sort -r | cut -f2 | tail -n +6 \
    | while read -r old; do docker image rm "$image:$old" || true; done
docker image prune -f
