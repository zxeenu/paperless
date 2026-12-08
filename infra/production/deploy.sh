#!/usr/bin/env sh
# Builds the current checkout as paperless:<commit> and rolls it out: migrations first, then every
# container. The tag goes into .env, so later `docker compose` commands use the same image.
set -eu
cd "$(dirname "$0")"

tag=$(git rev-parse --short=12 HEAD)
if [ -n "$(git status --porcelain)" ]; then
    tag="$tag-dirty-$(date +%Y%m%d%H%M%S)"
fi
previous=$(sed -n 's/^IMAGE_TAG=//p' .env)
export IMAGE_TAG="$tag"

if [ "${SKIP_BUILD:-0}" != 1 ]; then
    docker compose build app
fi
docker image inspect "paperless:$tag" >/dev/null

docker compose up -d postgres rustfs docker-api traefik
docker compose run --rm app migrate --force
docker compose run --rm app db:seed permissions --force
if ! docker compose up -d --remove-orphans --wait --wait-timeout 120; then
    echo "paperless:$tag did not become healthy; .env still points at ${previous:-the previous image}." >&2
    echo "Migrations have run. To roll back: IMAGE_TAG=$previous docker compose up -d" >&2
    exit 1
fi

if grep -q '^IMAGE_TAG=' .env; then
    sed -i "s/^IMAGE_TAG=.*/IMAGE_TAG=$tag/" .env
else
    printf '\nIMAGE_TAG=%s\n' "$tag" >> .env
fi
echo "Deployed paperless:$tag (previously ${previous:-none})."

# Keep the five newest builds to roll back to; prune the rest and dangling layers.
docker image ls paperless --format '{{.CreatedAt}}\t{{.Tag}}' \
    | sort -r | cut -f2 | grep -v '^latest$' | tail -n +6 \
    | while read -r old; do docker image rm "paperless:$old" || true; done
docker image prune -f
