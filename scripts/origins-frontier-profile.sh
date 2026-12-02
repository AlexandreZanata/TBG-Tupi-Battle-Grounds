#!/usr/bin/env bash
# Exercise a matched Vulkan release from a private Xvfb with six observed AOI peers.
# Usage: origins-frontier-profile.sh ENDPOINT CONTENT KEY_DIRECTORY EVIDENCE CLIENT ASSETS MINOR
set -euo pipefail
umask 077
endpoint=$1;content=$2;run_dir=$3;evidence=$4;client=$5;assets=$6;minor=$7
script_dir=$(cd "$(dirname "$0")" && pwd)
status=0
python3 "$script_dir/origins-aoi-witness.py" --endpoint "$endpoint" --content "$content" \
    --minor "$minor" --seconds 190 --output "$evidence/aoi.json" --ready "$run_dir/ready" --stop "$run_dir/stop" \
    "$run_dir"/{0..5}.key >"$evidence/observer.log" 2>&1 & witness=$!
trap 'kill "$witness" 2>/dev/null || true;wait "$witness" 2>/dev/null || true' EXIT
for _ in {1..100};do [[ -f $run_dir/ready ]] && break;sleep .1;done
[[ -f $run_dir/ready ]] || { echo 'six-client AOI readiness failed' >&2;exit 1; }
profile_window=${TBG_PROFILE_WINDOW:-$script_dir/origins-profile-window.py}
display=(xvfb-run -a -n 116 -s '-screen 0 1920x1080x24')
if [[ ${TBG_PROFILE_DISPLAY:-xvfb} == sway-144 ]]; then
    display=(python3 "$script_dir/origins-private-display.py")
fi
for mode in walk farm;do
    flags=(--profile-walk);[[ $mode != farm ]] || flags=(--farm)
    mkdir -p "$run_dir/config"
    if [[ -n ${TBG_PROFILE_SETTINGS:-} ]]; then
        install -D -m 600 "$TBG_PROFILE_SETTINGS" "$run_dir/config/tbg-origins/settings.json"
    fi
    export XDG_CONFIG_HOME="$run_dir/config" WGPU_BACKEND=vulkan WGPU_ADAPTER_NAME=NVIDIA RUST_LOG=bevy_render::renderer=info,tbg_world_client::profile=info
    "${display[@]}" bash -c '
        python3 "$1" >"$4/$5-geometry.txt" & resizer=$!
        "$2" --connect "$6" --asset-root "$3" --token-file "$7" --profile 15 --profile-report "$4/$5-profile.json" "$8" >"$4/$5-render.log" 2>&1 &
        renderer=$!
        trap '\''kill "$renderer" "$resizer" 2>/dev/null || true'\'' EXIT
        wait "$renderer" && wait "$resizer"
    ' _ "$profile_window" "$client" "$assets" "$evidence" "$mode" "$endpoint" "$run_dir/6.key" "${flags[0]}" || status=1
done
touch "$run_dir/stop";wait "$witness" || status=1
exit "$status"
