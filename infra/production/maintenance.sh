#!/usr/bin/env sh
# Shows a static maintenance page (proxy/maintenance/maintenance.html, answered with a 503) for
# every request but storage's, for work that has to keep people out: migrations by hand, a
# Postgres upgrade. deploy.sh and restore.sh switch it on and off themselves. The page also
# shows by itself whenever the app is down or unhealthy, whether this is on or not.
#
#   ./maintenance.sh on
#   ./maintenance.sh off
#   ./maintenance.sh status
set -eu
cd "$(dirname "$0")"
. ./lib.sh

case "${1:-}" in
    on) maintenance_on ;;
    off) maintenance_off ;;
    status)
        if [ -f proxy/dynamic/maintenance.yml ]; then
            echo "Maintenance is switched on."
        else
            echo "Maintenance is switched off."
        fi
        if maintenance_page_shows; then
            echo "The maintenance page is showing."
        else
            echo "The app is showing."
        fi
        ;;
    *)
        echo "Usage: $0 <on|off|status>" >&2
        exit 1
        ;;
esac
