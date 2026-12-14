#!/bin/sh
# Runs `docker compose` on one local project, or on all of them in order, with infra/dev/.env.
# Creates the shared `paperless-dev` network first if it's missing.
#
#   infra/dev/compose.sh all up -d                # database, storage, auxiliaries, proxy
#   infra/dev/compose.sh all down                 # the reverse; -v deletes the data too
#   infra/dev/compose.sh storage logs -f          # one project: database, storage, auxiliaries, proxy or app
#   infra/dev/compose.sh backup-storage up -d     # the stand-in for R2, for rehearsing backups; not in `all`
set -eu
here=$(cd "$(dirname "$0")" && pwd)
projects="database storage auxiliaries proxy"

usage() {
    echo "Usage: $0 <database|storage|auxiliaries|proxy|backup-storage|app|all> <docker compose arguments>" >&2
    exit 1
}
[ $# -ge 2 ] || usage
target=$1
shift
case $target in
    database | storage | auxiliaries | proxy | backup-storage | app | all) ;;
    *) usage ;;
esac
[ -f "$here/.env" ] || { echo "Copy infra/dev/.env.example to infra/dev/.env first." >&2; exit 1; }

compose() {
    if [ "$1" = app ]; then file="$here/docker-compose.yml"; else file="$here/$1/docker-compose.yml"; fi
    shift
    docker compose --env-file "$here/.env" -f "$file" "$@"
}

docker network inspect paperless-dev >/dev/null 2>&1 || docker network create paperless-dev >/dev/null

if [ "$target" != all ]; then
    compose "$target" "$@"
    exit
fi

# Stopping goes in reverse, so nothing is left running without what it needs.
order=$projects
case $1 in
    down | stop | kill | rm) order=$(for project in $projects; do echo "$project"; done | sed '1!G;h;$!d') ;;
esac
for project in $order; do
    echo "==> $project"
    compose "$project" "$@"
done
