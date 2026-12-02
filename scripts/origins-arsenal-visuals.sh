#!/usr/bin/env bash
# Capture registered weapon assets through the normal client on the fixture's private display.
set -euo pipefail
endpoint=$1
run_dir=$2
evidence=$3
client=$(realpath "$4")
assets=$(realpath "$5")
script_dir=$(cd "$(dirname "$0")" && pwd)
[[ $endpoint =~ ^ws://127\.0\.0\.1:[0-9]+/ws$ && ($DISPLAY == "${TBG_PRIVATE_SWAY_DISPLAY:-}" || $DISPLAY =~ ^:([0-9]{3,}|9[0-9])(\.[0-9]+)?$) ]]
export WGPU_BACKEND=vulkan WGPU_ADAPTER_NAME=NVIDIA RUST_LOG=bevy_render::renderer=info,tbg_world_client::game::tour=info
for pass in 720p 1080p roster; do
    case $pass in
        720p)  size=1280x720;  actor=0; mode=TBG_TOUR_ARSENAL=yes ;;
        1080p) size=1920x1080; actor=1; mode=TBG_TOUR_ARSENAL=yes ;;
        roster) size=1920x1080; actor=2; mode=TBG_TOUR_RIDER_AUDIT=arsenal ;;
    esac
    dir="$evidence/$pass"
    mkdir -p "$dir" "$run_dir/config-$pass"
    python3 "$script_dir/origins-profile-window.py" "$size" > "$dir/geometry.txt" &
    resize=$!
    timeout 330 env "$mode" XDG_CONFIG_HOME="$run_dir/config-$pass" "$client" --connect "$endpoint" --token-file "$run_dir/$actor.key" --asset-root "$assets" --outpost-tour "$dir" >"$dir/client.log" 2>&1
    wait "$resize"
    python3 -c 'import json,sys; m=json.load(open(sys.argv[1])); print(sys.argv[1], m["missing_captures"]); sys.exit(bool(m["missing_captures"]))' "$dir/motion-tour-metrics.json"
done
