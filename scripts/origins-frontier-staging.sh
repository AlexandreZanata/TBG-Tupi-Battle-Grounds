#!/usr/bin/env bash
# Connect six local actors through SSH to a user-owned PostgreSQL 19 and gameplay server.
# Usage: origins-frontier-staging.sh SSH_HOST SERVER CONTENT EXAMPLE LOCAL_REPORT_DIR all|pvp|hunt|load|profile|accounts|pair [CLIENT ASSETS MINOR]
set -euo pipefail
umask 077
host=$1; server=$(realpath "$2"); content=$(realpath "$3"); example=$(realpath "$4")
mkdir -p "$5"; evidence=$(realpath "$5"); scenario=$6
case "$scenario" in pvp|hunt|load|all|profile|accounts|pair) ;; *) exit 2;; esac
[[ $host =~ ^[a-zA-Z0-9][a-zA-Z0-9._@-]*$ ]] || exit 2
src=$(cd "$(dirname "$0")/.." && pwd)
remote=$(ssh -o BatchMode=yes "$host" 'umask 077; mktemp -d /tmp/tbg-staging.XXXXXXXX')
[[ $remote =~ ^/tmp/tbg-staging\.[A-Za-z0-9]+$ ]] || exit 2
keys=$(mktemp -d /tmp/tbg-test-keys.XXXXXXXX);worker=;tunnel=
cleanup(){
    if [[ -n $tunnel ]];then kill "$tunnel" 2>/dev/null || true;wait "$tunnel" 2>/dev/null || true;fi
    if [[ -n $worker ]];then ssh -o BatchMode=yes "$host" touch "$remote/control/stop" >/dev/null || true;wait "$worker" || true;fi
    scp -qr "$host:$remote/evidence/." "$evidence/" || true
    if ssh -o BatchMode=yes "$host" rm -rf -- "$remote" && ssh -o BatchMode=yes "$host" test ! -e "$remote";then
        echo 'temporary staging directory removed' >"$evidence/staging-cleanup.txt"
    fi
    rm -rf -- "$keys"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
ssh -o BatchMode=yes "$host" mkdir -p "$remote/scripts" "$remote/content" "$remote/evidence" "$remote/control"
scp -q "$src/scripts/origins-postgres-init.sh" "$src/scripts/origins-frontier-pg.sh" "$src/scripts/origins-frontier-fixture.sh" "$host:$remote/scripts/"
scp -q "$server" "$host:$remote/server"
tar -C "$content" -cf - . | ssh -o BatchMode=yes "$host" tar -C "$remote/content" -xf -
candidate_hash=$(sha256sum "$server" | cut -d' ' -f1)
uploaded_hash=$(ssh -o BatchMode=yes "$host" sha256sum "$remote/server" | cut -d' ' -f1)
[[ $candidate_hash == "$uploaded_hash" ]] || { echo 'server upload checksum mismatch' >&2;exit 1; }
echo "$uploaded_hash" >"$evidence/server.sha256"
git -C "$src" rev-parse HEAD >"$evidence/driver-revision.txt"
account_qa=0
[[ $scenario != accounts ]] || account_qa=1
remote_user=$(ssh -o BatchMode=yes "$host" id -u)
unprivileged=()
if [[ $remote_user == 0 ]]; then
    # The installed SSH alias may log in as root. Run all candidate binaries and PostgreSQL as nobody.
    ssh -o BatchMode=yes "$host" chown -R nobody -- "$remote"
    unprivileged=(runuser -u nobody --)
fi
ssh -o BatchMode=yes "$host" "${unprivileged[@]}" env "TBG_STAGE_COORD=$remote/control" "TBG_FRONTIER_ACCOUNT_QA=$account_qa" "$remote/scripts/origins-frontier-pg.sh" "$remote/scripts/origins-frontier-fixture.sh" "$remote/server" "$remote/content" "$remote/server" "$remote/evidence" tunnel >"$evidence/staging.log" 2>&1 & worker=$!
for _ in {1..60}; do
    if ssh -o BatchMode=yes "$host" test -f "$remote/control/ready";then break;fi
    kill -0 "$worker" 2>/dev/null || { echo 'isolated service failed to start' >&2;exit 1; }
    sleep .5
done
port=$(ssh -o BatchMode=yes "$host" cat "$remote/control/game_port")
[[ $port =~ ^[0-9]{2,5}$ ]] || exit 2
for n in {0..6};do scp -q "$host:$remote/control/$n.key" "$keys/$n.key";chmod 600 "$keys/$n.key";done
localport=$(python3 - <<'PY'
import socket
with socket.socket() as s:
    s.bind(("127.0.0.1",0));print(s.getsockname()[1])
PY
)
ssh -o BatchMode=yes -o ExitOnForwardFailure=yes -N -L "127.0.0.1:$localport:127.0.0.1:$port" "$host" & tunnel=$!
for _ in {1..50};do
    if python3 -c 'import socket,sys;s=socket.create_connection(("127.0.0.1",int(sys.argv[1])),.15);s.close()' "$localport" 2>/dev/null;then break;fi
    sleep .12
done
if [[ $scenario == profile ]];then
    "$src/scripts/origins-frontier-profile.sh" "ws://127.0.0.1:$localport/ws" "$content" "$keys" "$evidence" "$7" "$8" "$9"
elif [[ $scenario == pair ]];then
    xvfb-run -a -n 116 -s '-screen 0 1920x1080x24' python3 "$src/scripts/origins-frontier-pair.py" "ws://127.0.0.1:$localport/ws" "$content" "$keys" "$evidence" "$7" "$8"
elif [[ $scenario == accounts ]];then
    python3 "$src/scripts/origins-frontier-accounts.py" "http://127.0.0.1:$localport" "$content" "$host" "$remote/control" "$evidence/accounts.json"
else
creds=$(IFS=,; paths=("$keys"/{0..5}.key);echo "${paths[*]}")
"$example" --mode frontier --endpoint "ws://127.0.0.1:$localport/ws" --credentials "$creds" --report "$evidence/scenarios.json" --scenario "$scenario" >"$evidence/actors.log" 2>&1
fi
