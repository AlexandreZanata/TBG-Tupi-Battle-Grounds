#!/usr/bin/env bash
# Record the sound of a scripted hunt against a disposable loopback server.
#
#   scripts/origins-audio-session.sh SERVER CLIENT EVIDENCE_DIR [arsenal|hunt]
#
# A touring player hunts on a private Xvfb display while a second player stands
# at the Outpost. Each client plays into its own PipeWire/PulseAudio null sink,
# so nothing reaches the speakers and the two perspectives are recorded apart:
#   actor.wav     what the hunter hears (own shots, impacts, steps, voice)
#   actor-av.mp4  the hunter's screen and sound, recorded together in real time
#   observer.wav  what a nearby player hears of the same hunt
#   actor.log     client log with projectile launch and arrival times
# Sinks are created for the run and removed on exit.
set -euo pipefail
umask 077
server=$(realpath "$1"); client=$(realpath "$2"); mkdir -p "$3"; evidence=$(realpath "$3"); mode=${4:-hunt}
root=$(cd "$(dirname "$0")/.." && pwd)
stage=$(mktemp -d /tmp/tbg-staging.XXXXXX); coord="$stage/control"; mkdir -p "$coord"
children=(); modules=(); fixture=
cleanup() {
    touch "$coord/stop"
    # The fixture polls for the stop file once a second, then removes its own database.
    for _ in {1..60}; do kill -0 "$fixture" 2>/dev/null || break; sleep 0.25; done
    # Every child leads its own process group: the display server and client go with their wrapper.
    for pid in "${children[@]}"; do kill -TERM -- "-$pid" 2>/dev/null || kill "$pid" 2>/dev/null || true; done
    for pid in "${children[@]}"; do wait "$pid" 2>/dev/null || true; done
    for module in "${modules[@]}"; do pactl unload-module "$module" 2>/dev/null || true; done
    rm -fr -- "$stage"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

for name in actor observer; do
    modules+=("$(pactl load-module module-null-sink "sink_name=tbg_audio_session_$name" rate=48000 channels=2)")
done
TBG_STAGE_COORD="$coord" setsid "$root/scripts/origins-frontier-fixture.sh" "$server" "$root/content" "$server" "$evidence/fixture" tunnel \
    >"$evidence/fixture.log" 2>&1 & fixture=$!
for _ in {1..600}; do [[ -f $coord/ready ]] && break; sleep 0.2; done
[[ -f $coord/ready ]] || { echo "the fixture server did not start" >&2; exit 1; }
endpoint="ws://127.0.0.1:$(cat "$coord/game_port")/ws"

settings() {
    mkdir -p "$stage/config-$1/tbg-origins"
    printf '%s\n' '{"muted":false,"master_volume":0.85,"locale":"pt-BR"}' >"$stage/config-$1/tbg-origins/settings.json"
}
record() {
    setsid ffmpeg -v error -y -f pulse -i "tbg_audio_session_$1.monitor" -ac 2 -ar 48000 "$evidence/$1.wav" & children+=("$!")
}
settings actor; settings observer
export WGPU_BACKEND=vulkan WGPU_ADAPTER_NAME=NVIDIA
record observer
PULSE_SINK=tbg_audio_session_observer XDG_CONFIG_HOME="$stage/config-observer" \
    setsid xvfb-run -a -s '-screen 0 1280x720x24 -nolisten tcp' "$client" --connect "$endpoint" \
    --token-file "$coord/1.key" --asset-root "$root/assets" >"$evidence/observer.log" 2>&1 & children+=("$!")
record actor
tour=(); [[ $mode == arsenal ]] && tour=(TBG_TOUR_ARSENAL=yes)
display=${TBG_AUDIO_SESSION_DISPLAY:-197}
# Screen and sound share one recorder so the picture and the audio keep their real timing.
setsid bash -c '
    for _ in {1..100}; do [[ -S /tmp/.X11-unix/X$0 ]] && break; sleep 0.1; done
    sleep 1
    XAUTHORITY="$1/xauth" exec ffmpeg -v error -y -f x11grab -framerate 30 -video_size 1280x720 -i ":$0" \
        -f pulse -i tbg_audio_session_actor.monitor -c:v libx264 -preset veryfast -crf 27 -pix_fmt yuv420p \
        -c:a aac -b:a 160k "$2/actor-av.mp4"
' "$display" "$stage" "$evidence" & children+=("$!")
date +%s.%N >"$evidence/actor-start.txt"
timeout "${TBG_AUDIO_SESSION_SECONDS:-240}" env "${tour[@]}" PULSE_SINK=tbg_audio_session_actor XDG_CONFIG_HOME="$stage/config-actor" \
    RUST_LOG="info,tbg_world_client::game::effects=debug,tbg_world_client::game::tour=info" \
    xvfb-run -n "$display" -f "$stage/xauth" -s '-screen 0 1280x720x24 -nolisten tcp' "$client" --connect "$endpoint" \
    --token-file "$coord/0.key" --asset-root "$root/assets" --outpost-tour "$evidence/tour" >"$evidence/actor.log" 2>&1 || true
# Let the recorders close their files before the sinks disappear.
for pid in "${children[@]}"; do kill -INT -- "-$pid" 2>/dev/null || true; done
sleep 2
