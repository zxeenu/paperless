#!/usr/bin/env sh
# Runs `docker compose` on one of the server's projects, with the right .env, or on all of them in
# order. Creates the shared `paperless` network first if it's missing.
#
#   ./compose.sh storage logs -f          # database, storage, auxiliaries, proxy or app
#   ./compose.sh proxy restart traefik
#   ./compose.sh all ps                   # every project, in start order
set -eu
cd "$(dirname "$0")"
. ./lib.sh

if [ $# -lt 2 ]; then
    echo "Usage: $0 <database|storage|auxiliaries|proxy|app|all> <docker compose arguments>" >&2
    exit 1
fi
target=$1
shift
ensure_network

if [ "$target" != all ]; then
    compose "$target" "$@"
    exit
fi

# Stopping goes in reverse, so nothing is left running without what it needs.
order=$PROJECTS
case $1 in
    down | stop | kill | rm) order=$(for project in $PROJECTS; do echo "$project"; done | sed '1!G;h;$!d') ;;
esac
for project in $order; do
    echo "==> $project"
    compose "$project" "$@"
done
