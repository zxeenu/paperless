#!/usr/bin/env sh
# Builds the current checkout and rolls it out: migrations first, then every app container.
set -eu
cd "$(dirname "$0")"

docker compose build app
docker compose up -d postgres rustfs traefik
docker compose run --rm app migrate --force
docker compose run --rm app db:seed permissions --force
docker compose up -d --remove-orphans
docker image prune -f
