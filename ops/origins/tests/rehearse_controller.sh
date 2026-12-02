#!/usr/bin/env bash
# Kill the deployment controller between authority decisions. Real file locks, journal
# files and recovery functions are exercised; service and socket operations are recorded.
set -euo pipefail
source "$(dirname "$0")/../live-authority.sh"
root=$(mktemp -d)
trap 'rm -rf -- "$root"' EXIT
for phase in source-stopped partial-restore lost-ack already-serving; do (
    testdir=$root/$phase
    base=$testdir/opt
    live=$base/live
    state=$testdir/state
    journal=$testdir/rollout
    operation=$journal/pending
    boot_guard=$testdir/run
    runtime=$testdir/run
    target=$base/releases/candidate
    previous=$base/releases/previous
    log=$testdir/log
    mkdir -p "$target" "$previous" "$state" "$boot_guard" "$operation" "$live"
    ln -s "$previous" "$base/current"
    printf 'a\n' > "$operation/old"
    printf 'b\n' > "$operation/new"
    printf '%s\n' "$target" > "$operation/release"
    printf 'live-handoff\n' > "$operation/mode"
    printf 'stopping\n' > "$operation/stage"
    # No real ticket is stored in this fixture.
    printf 'sealed fixture' > "$operation/sealed.image"
    printf 'a' > "$state/active"
    case "$phase" in
        source-stopped) reply='sealed a peers=2 frozen=2 attached=0' ;;
        partial-restore) reply='restoring b peers=2 frozen=2 attached=1' ;;
        lost-ack) reply='activating b peers=2 frozen=2 attached=2'; printf b > "$state/active" ;;
        already-serving) reply='serving b peers=2 frozen=0 attached=2'; printf b > "$state/active" ;;
    esac
    printf '%s\n' "$reply" > "$testdir/status"
    systemctl() {
        echo "systemctl $*" >> "$log"
        [[ $1 != is-active ]]
    }
    ctl() {
        echo "ctl $*" >> "$log"
        case "$1" in
            STATUS) printf 'OK %s\n' "$(cat "$testdir/status")" ;;
            ABORT) [[ -f $testdir/restored ]]; printf 'serving a peers=2 frozen=0 attached=2' > "$testdir/status" ;;
            SWITCH) [[ $2 == b ]]; printf 'serving b peers=2 frozen=0 attached=2' > "$testdir/status" ;;
            *) return 1 ;;
        esac
    }
    install() { cp -- "${@: -2:1}" "${@: -1}"; }
    start_slot() {
        [[ $1 == a && $2 == 1 ]] && cmp "$operation/sealed.image" "$state/world.handoff"
        touch "$testdir/restored"
    }
    slot_ready() { [[ $1 == a || $1 == b ]]; }
    write_slot_env() { [[ $1 == a || $1 == b ]] && [[ $2 == 0 ]]; }
    # Set up the exact post-crash state, then kill an actual lock owner. Only the
    # independent waiter can reconcile and change the simulated service route.
    bash -c 'exec 9>"$1"; flock 9; touch "$2"; exec sleep 30' _ "$testdir/lock" "$testdir/owned" & controller=$!
    for _ in {1..100}; do [[ -f $testdir/owned ]] && break; sleep .01; done
    [[ -f $testdir/owned ]]
    (exec 9>"$testdir/lock"; flock 9; recover) & watchdog=$!
    kill -KILL "$controller"
    wait "$controller" 2>/dev/null || true
    wait "$watchdog"
    [[ ! -e $operation ]]
    if [[ $phase == lost-ack || $phase == already-serving ]]; then
        [[ "$(readlink "$base/current")" == "$target" && ! -e $testdir/restored ]]
        ! grep -q 'ctl ABORT' "$log"
    else
        [[ "$(readlink "$base/current")" == "$previous" && -f $testdir/restored ]]
        grep -q 'ctl ABORT' "$log"
    fi
    printf '%s -> %s\n' "$phase" "$(cat "$testdir/status")"
); done
