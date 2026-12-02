#!/usr/bin/env bash
# Play the release catalog on a private loopback world that lasts until the window closes.
set -euo pipefail
cd "$(dirname "$(realpath "$0")")"
if [[ ${1:-} != --fixture-session ]]; then
    exec bash scripts/origins-db-fixture.sh ./play-local.sh --fixture-session "$@"
fi
shift
: "${TBG_ORIGINS_TEST_RUNTIME_URL:?A disposable Origins fixture is required}"
: "${TBG_ORIGINS_TEST_MIGRATOR_URL:?A disposable Origins fixture is required}"
umask 077
session_dir=$(mktemp -d)
service_pid=
cleanup() {
    if [[ -n "$service_pid" ]]; then
        kill "$service_pid" 2>/dev/null || true
        wait "$service_pid" 2>/dev/null || true
    fi
    rm -f "$session_dir/token" "$session_dir/service.log"
    rmdir "$session_dir"
}
trap cleanup EXIT
# Request two free loopback ports so a second local session can coexist with the first.
read -r game_port ops_port < <(python3 - <<'PY'
import socket
with socket.socket() as game, socket.socket() as ops:
    game.bind(("127.0.0.1", 0))
    ops.bind(("127.0.0.1", 0))
    print(game.getsockname()[1], ops.getsockname()[1])
PY
)
export TBG_ORIGINS_GAME_BIND="127.0.0.1:$game_port" TBG_ORIGINS_OPS_BIND="127.0.0.1:$ops_port"
export TBG_ORIGINS_CONTENT_DIR="$PWD/content" TBG_ORIGINS_DB_URL="$TBG_ORIGINS_TEST_RUNTIME_URL"
export TBG_ORIGINS_MIGRATOR_URL="$TBG_ORIGINS_TEST_MIGRATOR_URL"
bin/tbg-world-server migrate
bin/tbg-world-server issue --dev "$session_dir/token"
bin/tbg-world-server serve --dev >"$session_dir/service.log" 2>&1 &
service_pid=$!
ready=false
for attempt in {1..100}; do
    if grep -q 'Origins service ready' "$session_dir/service.log"; then ready=true; break; fi
    if ! kill -0 "$service_pid" 2>/dev/null; then break; fi
    sleep 0.15
done
if [[ $ready != true ]]; then cat "$session_dir/service.log" >&2; exit 1; fi
bin/tbg-world-client --connect "ws://$TBG_ORIGINS_GAME_BIND/ws" --token-file "$session_dir/token" --asset-root "$PWD/assets" "$@"
