#!/usr/bin/env sh
# Rolls out a published image: pulls ghcr.io/…:<tag> (built by CI from a deploy-* tag), runs
# migrations, then restarts every container. The tag goes into .env, so later `docker compose`
# commands use the same image, and rolling back is ./deploy.sh <an earlier tag>.
#
#   ./deploy.sh deploy-2026-12-09
#   BUILD_LOCALLY=1 ./deploy.sh deploy-2026-12-09     # build here instead of pulling
set -eu
cd "$(dirname "$0")"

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

docker compose up -d postgres rustfs docker-api traefik
# Migrations, the permissions seeder and the app role's grants, as the owner role. The app, queue,
# scheduler and Reverb also wait on it below, so they never start on a schema it hasn't finished.
if ! docker compose run --rm migrate; then
    echo "The migrate service failed (above); nothing was restarted. Migrations that finished before" >&2
    echo "the failure stay applied, so check the output before ${previous:-the previous image} serves on." >&2
    exit 1
fi
if ! docker compose up -d --remove-orphans --wait --wait-timeout 120; then
    echo "$image:$IMAGE_TAG did not become healthy; .env still points at ${previous:-the previous image}." >&2
    echo "Migrations have run. To roll back: ./deploy.sh $previous" >&2
    exit 1
fi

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
