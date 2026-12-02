#!/usr/bin/env bash
# Exercise the production local-world wrapper twice using an HTTP client in place of the graphical launcher.
set -euo pipefail
umask 077
server=$(realpath "${1:?pass the matching world server binary}")
source_dir=$(cd "$(dirname "$0")/../../.." && pwd)
test_dir=$(mktemp -d)
package="$test_dir/package"
export XDG_DATA_HOME="$test_dir/data" XDG_CONFIG_HOME="$test_dir/public-profile"
mkdir -p "$package/bin" "$package/scripts" "$XDG_CONFIG_HOME"
echo public-profile-sentinel > "$XDG_CONFIG_HOME/untouched"
world="$XDG_DATA_HOME/tbg-origins-local-world"
cleanup(){
    if [[ -f $world/postgres.env ]]; then
        local project
        project=$(sed -n 's/^WORLD_PROJECT=//p' "$world/postgres.env")
        if [[ $project =~ ^tbg-origins-world-[0-9a-f]{20}$ ]]; then
            docker compose --env-file "$world/postgres.env" -p "$project" -f "$package/compose.origins.yaml" down --volumes >/dev/null 2>&1 || true
        fi
    fi
    rm -rf -- "$test_dir"
}
trap cleanup EXIT
cp "$source_dir/packaging/linux/play-world.sh" "$source_dir/compose.origins.yaml" "$package/"
install -m 0755 "$source_dir/scripts/origins-postgres-init.sh" "$package/scripts/"
cp -r "$source_dir/content" "$package/content"
ln -s "$server" "$package/bin/tbg-world-server"
cat > "$package/bin/tbg-world-client" <<'PY'
#!/usr/bin/env python3
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
from urllib.request import Request, urlopen

assert sys.argv[1:] == ["--launcher"]
assert os.environ["TBG_ORIGINS_LOCAL_LAUNCHER_EXEC"] == "1"
assert "TBG_ORIGINS_DB_URL" not in os.environ
profile = Path(os.environ["XDG_CONFIG_HOME"])
world = Path(os.environ["XDG_DATA_HOME"]) / "tbg-origins-local-world"
assert profile == world / "config"
server = os.environ["TBG_ORIGINS_SERVER"]
assert server.startswith("ws://127.0.0.1:")
endpoint = server.removeprefix("ws://").removesuffix("/ws")
def post(action, **fields):
    req = Request("http://" + endpoint + "/account/api", data=json.dumps({"action":action, **fields}).encode(),
                  headers={"Content-Type":"application/json", "Origin":"http://" + endpoint})
    with urlopen(req, timeout=5) as res:
        payload = res.read()
        return json.loads(payload) if payload else None
credential = profile / "tbg-origins/credential.token"
receipt = profile / "test.identity"
if not receipt.exists():
    key = secrets.token_hex(32)
    session = post("key_register", key=key)
    post("appearance", session=session["session"], character=session["character"], appearance="relic_scout")
    credential.write_text(session["session"])
    receipt.write_text(json.dumps([key, session["character"], endpoint]))
    other = subprocess.run(["./play-world.sh"], capture_output=True, timeout=4, check=False)
    assert other.returncode != 0 and b"already running" in other.stderr
    print("First launch: key account, character appearance and single-owner lock verified.")
else:
    key, character, old_endpoint = json.loads(receipt.read_text())
    session = post("key_login", key=key)
    assert endpoint == old_endpoint and session["character"] == character and session["appearance"] == "relic_scout"
    assert credential.read_text() != session["session"]
    assert credential.stat().st_mode & 0o077 == 0
    print("Second launch: same character, saved appearance, dedicated profile and fresh session verified.")
PY
chmod +x "$package/bin/tbg-world-client"
"$package/play-world.sh"
# Simulate an updated catalog with an identical map but a new manifest digest.
printf '\n' >> "$package/content/catalog.json"
"$package/play-world.sh"
[[ $(stat -c '%a' "$world/postgres.env") == 600 && $(cat "$XDG_CONFIG_HOME/untouched") == public-profile-sentinel ]]
echo 'Catalog rebind, untouched public profile and owner-only database credentials verified.'
