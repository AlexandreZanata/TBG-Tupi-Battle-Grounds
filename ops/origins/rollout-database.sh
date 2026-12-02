#!/usr/bin/env bash
# Backup and rebind the one world database during a sealed, empty incompatible rollout.
set -Eeuo pipefail
umask 077
action=$1 record=$2 release=$3
[[ $record == /var/lib/tbg-origins-rollout/pending && -d $record && -f $record/mode ]]
[[ $(cat "$record/mode") == incompatible && $(dirname "$release") == /opt/tbg-origins/releases ]]
backup=$record/world.dump
migrate() (
    set -a
    . /etc/tbg-origins/migrator.env
    export TBG_ORIGINS_CONTENT_DIR=$1
    shift
    exec "$release/tbg-world-server" "$@"
)
case "$action" in
    migrate)
        previous=$4
        sudo -u postgres pg_dump --create -Fc tbg_origins > "$backup"
        pg_restore --list "$backup" >/dev/null
        sync -f "$backup"
        touch "$record/db-changing"
        sync -f "$record"
        old=$(sha256sum "$previous/content/catalog.json" | cut -d' ' -f1)
        new=$(sha256sum "$release/content/catalog.json" | cut -d' ' -f1)
        if [[ $old != "$new" ]]; then
            migrate "$previous/content" migrate
            migrate "$release/content" rebind-catalog "$old"
        fi
        migrate "$release/content" migrate
        ;;
    restore)
        [[ ! -e $record/db-restored ]] || exit 0
        pg_restore --list "$backup" >/dev/null
        present=$(sudo -u postgres psql -XAtq -v ON_ERROR_STOP=1 -d postgres -c "SELECT count(*) FROM pg_database WHERE datname='tbg_origins'")
        if [[ $present == 1 ]]; then
            failed=tbg_origins_failed_$(date -u +%Y%m%d%H%M%S%N)
            sudo -u postgres psql -Xq -v ON_ERROR_STOP=1 -d postgres -c "ALTER DATABASE tbg_origins RENAME TO $failed"
        else
            [[ $present == 0 ]]
        fi
        sudo -u postgres pg_restore --exit-on-error --create -d postgres < "$backup"
        touch "$record/db-restored"
        sync -f "$record"
        ;;
    *) exit 2 ;;
esac
