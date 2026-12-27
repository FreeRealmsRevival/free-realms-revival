#!/bin/sh
# "run" gets the world and the settings ready and starts the server; any other word is a freerealms-server command.
# SPDX-License-Identifier: AGPL-3.0-or-later
set -eu
[ "${1:-run}" = run ] || exec freerealms-server "$@"
# On a small disk this check of 650 MB takes a while, so only after an update or an interrupted start.
version="$(cat /opt/free-realms-server/VERSION)"
if [ "$(cat /data/run/world-version 2>/dev/null || true)" != "$version" ]; then
    echo "Downloading the world of version $version (about 650 MB the first time) ..."
    # Until the download is whole the world belongs to no version, so going back downloads it again too.
    rm -f /data/run/world-version
    python3 /opt/free-realms-server/prepare.py /data >/tmp/prepare.txt
    tail -n 1 /tmp/prepare.txt
fi
set -- --yes --public --address "${ADDRESS:?Set ADDRESS to the internet address of this computer.}"
[ -z "${SERVER_NAME:-}" ] || set -- "$@" --name "$SERVER_NAME"
if [ -f /import/game-files.frgame ]; then
    set -- "$@" --game /import/game-files.frgame
fi
freerealms-server setup "$@"
echo "$version" >/data/run/world-version
# The person who runs this container accepts the operator terms, never this script. It waits for that here: Docker would
# start a container that has ended again and again.
if ! freerealms-server terms; then
    echo 'This container waits until you have. Type:  docker compose exec server freerealms-server terms accept'
    trap 'exit 0' TERM INT
    until freerealms-server terms >/dev/null; do
        sleep 10 &
        wait $!
    done
fi
exec freerealms-server run
