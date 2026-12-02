#!/usr/bin/env bash
# Run the packaged server and launcher for this user's persistent loopback world.
set -euo pipefail
umask 077
cd "$(dirname "$(realpath "$0")")"
world_dir="${XDG_DATA_HOME:-$HOME/.local/share}/tbg-origins-local-world"
mkdir -p -m 700 "$world_dir"
world_dir=$(realpath "$world_dir")
exec 9>"$world_dir/world.lock"
if ! flock -n 9; then
    echo 'TBG Origins: this local world is already running.' >&2
    exit 1
fi
for tool in docker openssl python3; do command -v "$tool" >/dev/null || { echo "TBG Origins: missing $tool." >&2; exit 1; }; done
daemon=${DOCKER_HOST:-$(docker context inspect --format '{{.Endpoints.docker.Host}}')}
[[ $daemon == unix:///* ]] || { echo 'TBG Origins: select a local Unix-socket Docker context.' >&2; exit 1; }
# Parent shells can also be used for administration. Keep official credentials out of this world.
unset TBG_ORIGINS_DB_URL TBG_ORIGINS_MIGRATOR_URL TBG_ORIGINS_SENDMAIL TBG_ORIGINS_PG_PORT
unset TBG_ORIGINS_PG_ADMIN_PASSWORD TBG_ORIGINS_PG_MIGRATOR_PASSWORD TBG_ORIGINS_PG_RUNTIME_PASSWORD TBG_ORIGINS_DB_NAME
config="$world_dir/postgres.env"
if [[ ! -e $config ]]; then
    tmp=$(mktemp "$world_dir/postgres.env.XXXXXX")
    {
        echo "WORLD_PROJECT=tbg-origins-world-$(openssl rand -hex 10)"
        echo "TBG_ORIGINS_DB_NAME=tbg_origins"
        echo "TBG_ORIGINS_PG_PORT=0"
        echo "TBG_ORIGINS_PG_ADMIN_PASSWORD=$(openssl rand -hex 32)"
        echo "TBG_ORIGINS_PG_MIGRATOR_PASSWORD=$(openssl rand -hex 32)"
        echo "TBG_ORIGINS_PG_RUNTIME_PASSWORD=$(openssl rand -hex 32)"
    } >"$tmp"
    mv "$tmp" "$config"
fi
chmod 600 "$config"
value() { sed -n "s/^$1=//p" "$config"; }
project=$(value WORLD_PROJECT)
[[ $project =~ ^tbg-origins-world-[a-f0-9]{20}$ ]] || { echo 'Invalid local world identity.' >&2; exit 1; }
compose() { docker compose --env-file "$config" -p "$project" -f "$PWD/compose.origins.yaml" "$@" 9>&-; }
server_pid=
launcher_pid=
cleanup() {
    if [[ -n $launcher_pid ]]; then kill "$launcher_pid" 2>/dev/null || true; wait "$launcher_pid" 2>/dev/null || true; fi
    if [[ -n $server_pid ]]; then kill -TERM "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; fi
    # Stop the container and network while retaining the named PostgreSQL volume.
    compose down >/dev/null 2>&1 || true
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP
compose up -d --wait
database=$(compose port postgres 5432)
[[ $database =~ ^127\.0\.0\.1:[0-9]+$ ]] || { echo 'Local database listener must be loopback.' >&2; exit 1; }
migrator_secret=$(value TBG_ORIGINS_PG_MIGRATOR_PASSWORD)
runtime_secret=$(value TBG_ORIGINS_PG_RUNTIME_PASSWORD)
[[ $migrator_secret =~ ^[a-f0-9]{64}$ && $runtime_secret =~ ^[a-f0-9]{64}$ ]] || { echo 'Invalid local database credentials.' >&2; exit 1; }
migrator="postgresql://tbg_origins_migrator:$migrator_secret@$database/tbg_origins"
runtime="postgresql://tbg_origins_runtime:$runtime_secret@$database/tbg_origins"
sql() { compose exec -T postgres psql -X -qAt -v ON_ERROR_STOP=1 -U tbg_origins_bootstrap -d tbg_origins -c "$1"; }
digest=$(sha256sum content/catalog.json | cut -d' ' -f1)
catalogs="$world_dir/catalogs"
mkdir -p "$catalogs" "$world_dir/config/tbg-origins"
if [[ ! -d $catalogs/$digest ]]; then
    cache=$(mktemp -d "$catalogs/candidate.XXXXXX")
    cp -r content/. "$cache/"
    mv -T "$cache" "$catalogs/$digest"
fi
migrate() { TBG_ORIGINS_MIGRATOR_URL="$migrator" TBG_ORIGINS_CONTENT_DIR="$1" bin/tbg-world-server migrate 9>&-; }
if [[ $(sql "SELECT to_regclass('tbg_origins.worlds') IS NOT NULL") == t ]]; then
    previous=$(sql "SELECT encode(catalog_digest,'hex') FROM tbg_origins.worlds WHERE world_id=1")
    if [[ $previous != "$digest" ]]; then
        [[ $previous =~ ^[a-f0-9]{64}$ && -f $catalogs/$previous/catalog.json ]] || { echo 'Previous world catalog is unavailable. The saved world has been preserved.' >&2; exit 1; }
        migrate "$catalogs/$previous"
        TBG_ORIGINS_MIGRATOR_URL="$migrator" TBG_ORIGINS_CONTENT_DIR="$PWD/content" bin/tbg-world-server rebind-catalog "$previous" 9>&-
    fi
fi
migrate "$PWD/content"
if [[ ! -e $world_dir/ports ]]; then
    port_file=$(mktemp "$world_dir/ports.XXXXXX")
    python3 - <<'PY' >"$port_file"
import socket
with socket.socket() as game, socket.socket() as operations:
    for listener in (game, operations):
        listener.bind(("127.0.0.1", 0))
    print(game.getsockname()[1], operations.getsockname()[1])
PY
    mv "$port_file" "$world_dir/ports"
fi
read -r game_port ops_port <"$world_dir/ports"
[[ $game_port =~ ^[0-9]{1,5}$ && $ops_port =~ ^[0-9]{1,5}$ ]] || { echo 'Invalid local world ports.' >&2; exit 1; }
game="127.0.0.1:$game_port"
TBG_ORIGINS_DB_URL="$runtime" TBG_ORIGINS_CONTENT_DIR="$PWD/content" TBG_ORIGINS_GAME_BIND="$game" \
TBG_ORIGINS_OPS_BIND="127.0.0.1:$ops_port" TBG_ORIGINS_ACCOUNT_ORIGIN="http://$game" \
bin/tbg-world-server serve --dev >"$world_dir/service.log" 2>&1 9>&- &
server_pid=$!
ready=false
for attempt in {1..120}; do
    if ! kill -0 "$server_pid" 2>/dev/null; then break; fi
    if grep -q 'Origins service ready' "$world_dir/service.log"; then ready=true; break; fi
    sleep 0.1
done
if [[ $ready != true ]]; then echo "TBG Origins: local server failed to start. See $world_dir/service.log" >&2; exit 1; fi
XDG_CONFIG_HOME="$world_dir/config" TBG_ORIGINS_SERVER="ws://$game/ws" TBG_ORIGINS_LOCAL_LAUNCHER_EXEC=1 \
bin/tbg-world-client --launcher 9>&- &
launcher_pid=$!
wait "$launcher_pid"
launcher_pid=
