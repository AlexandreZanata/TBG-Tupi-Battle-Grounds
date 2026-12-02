#!/usr/bin/env bash
# Run a matched gameplay server and six temporary actors in a disposable loopback database.
# Usage: origins-frontier-fixture.sh SERVER CONTENT EXAMPLE REPORT_DIR all|pvp|hunt|load|arsenal
# The profile mode takes CLIENT ASSETS MINOR after "profile".
set -euo pipefail
umask 077
script_dir=$(cd "$(dirname "$0")" && pwd)
if [[ ${TBG_FRONTIER_IN_FIXTURE:-} != yes ]]; then
    exec "$script_dir/origins-db-fixture.sh" env TBG_FRONTIER_IN_FIXTURE=yes "$0" "$@"
fi
server=$(realpath "$1")
content=$(realpath "$2")
example=$(realpath "$3")
mkdir -p "$4"; evidence=$(realpath "$4"); scenario=$5
: "${TBG_ORIGINS_TEST_RUNTIME_URL:?isolated runtime is required}"
: "${TBG_ORIGINS_TEST_MIGRATOR_URL:?isolated migrator is required}"
run_dir=$(mktemp -d /tmp/tbg-frontier-clients.XXXXXX)
children=()
cleanup() {
    local pid
    for pid in "${children[@]}"; do kill "$pid" 2>/dev/null || true; done
    for pid in "${children[@]}"; do wait "$pid" 2>/dev/null || true; done
    rm -fr -- "$run_dir"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
read -r game ops < <(python3 - <<'PY'
import socket
with socket.socket() as a,socket.socket() as b:
    a.bind(("127.0.0.1",0));b.bind(("127.0.0.1",0))
    print(a.getsockname()[1],b.getsockname()[1])
PY
)
export TBG_ORIGINS_GAME_BIND="127.0.0.1:$game" TBG_ORIGINS_OPS_BIND="127.0.0.1:$ops"
export TBG_ORIGINS_CONTENT_DIR="$content" TBG_ORIGINS_DB_URL="$TBG_ORIGINS_TEST_RUNTIME_URL"
export TBG_ORIGINS_MIGRATOR_URL="$TBG_ORIGINS_TEST_MIGRATOR_URL"
"$server" migrate >"$evidence/migrate.log" 2>&1
for n in {0..6}; do "$server" issue --dev "$run_dir/$n.key" >/dev/null 2>&1; done
if [[ ${TBG_FRONTIER_ACCOUNT_QA:-0} == 1 ]];then
    [[ ${TBG_STAGE_COORD:-} == /tmp/tbg-staging.*/control ]] || exit 2
    export TBG_ORIGINS_ACCOUNT_ORIGIN="http://127.0.0.1:$game"
    export TBG_ORIGINS_SENDMAIL="$run_dir/test-mail"
    export TBG_FIXTURE_MAIL="$TBG_STAGE_COORD/test-mail"
    cat >"$TBG_ORIGINS_SENDMAIL" <<'MAIL'
#!/bin/sh
umask 077
cat >"$TBG_FIXTURE_MAIL.part" && mv "$TBG_FIXTURE_MAIL.part" "$TBG_FIXTURE_MAIL"
MAIL
    chmod 700 "$TBG_ORIGINS_SENDMAIL"
fi
"$server" serve --dev >"$evidence/server.log" 2>&1 & children+=("$!")
for _ in {1..100}; do
    if curl -fsS "http://127.0.0.1:$ops/health" >/dev/null 2>&1;then break;fi
    sleep 0.12
done
curl -fsS "http://127.0.0.1:$ops/health" >"$evidence/health.txt"
curl -fsS "http://127.0.0.1:$ops/metrics" >"$evidence/metrics-before.txt"
endpoint="ws://127.0.0.1:$game/ws"
status=0
if [[ $scenario == tunnel ]]; then
    coord=$(realpath "${TBG_STAGE_COORD:?}")
    [[ $coord == /tmp/tbg-staging.*/control ]] || exit 2
    for n in {0..6}; do install -m 600 "$run_dir/$n.key" "$coord/$n.key"; done
    echo "$game" >"$coord/game_port"; touch "$coord/ready"
    for _ in {1..5400}; do [[ ! -f $coord/stop ]] || break; sleep 1; done
    for n in {0..6};do rm -f "$coord/$n.key";done
elif [[ $scenario == arsenal-visuals ]]; then
    display=(xvfb-run -a -n 196 -s '-screen 0 1920x1080x24 -nolisten tcp')
    if command -v sway >/dev/null && [[ ${TBG_PROFILE_DISPLAY:-xvfb} == sway-144 ]]; then
        display=(python3 "$script_dir/origins-private-display.py")
    fi
    "${display[@]}" "$script_dir/origins-arsenal-visuals.sh" "$endpoint" "$run_dir" "$evidence" "$6" "$7" >"$evidence/capture.log" 2>&1 || status=1
elif [[ $scenario == farmer-panel ]]; then
    python3 "$script_dir/origins-private-display.py" python3 "$script_dir/origins-farm-panel.py" "$endpoint" "$content" "$run_dir/0.key" "$evidence" "$6" "$7" >"$evidence/capture.log" 2>&1 || status=1
elif [[ $scenario == farmers ]]; then
    python3 "$script_dir/origins-farmer-contract.py" "$endpoint" "$content" "$run_dir" "$evidence/farmers.json" >"$evidence/farmers.log" 2>&1 || status=1
elif [[ $scenario == profile ]]; then
    "$script_dir/origins-frontier-profile.sh" "$endpoint" "$content" "$run_dir" "$evidence" "$6" "$7" "$8" || status=1
else
    creds=$(IFS=,;paths=("$run_dir"/{0..5}.key);echo "${paths[*]}")
    "$example" --mode frontier --endpoint "$endpoint" --credentials "$creds" --report "$evidence/scenarios.json" --scenario "$scenario" >"$evidence/actors.log" 2>&1 || status=1
fi
curl -fsS "http://127.0.0.1:$ops/metrics" >"$evidence/metrics-after.txt"
exit "$status"
