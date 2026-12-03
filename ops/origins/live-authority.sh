#!/usr/bin/env bash
# Operate the single PostgreSQL owner behind a long-lived public WebSocket gateway.
set -Eeuo pipefail
umask 077
base=/opt/tbg-origins
live=$base/live
runtime=/run/tbg-origins-live
state=/var/lib/tbg-origins-live
journal=/var/lib/tbg-origins-rollout
operation=$journal/pending
boot_guard=/run/tbg-origins-rollout
unit=tbg-origins-authority
ops=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
source "$ops/new-edge-wire.sh"
ctl() { python3 "$ops/edge_ctl.py" "$@"; }
write_slot_env() {
    local slot=$1 restore=$2 suffix=0 target
    [[ $slot == a || $slot == b ]] && [[ $restore == 0 || $restore == 1 ]] || return 1
    [[ $slot != b ]] || suffix=1
    target=/etc/tbg-origins/authority-$slot.env
    cat > "$target.next" <<EOF
TBG_ORIGINS_GAME_BIND=127.0.0.1:1887$suffix
TBG_ORIGINS_OPS_BIND=127.0.0.1:1888$suffix
TBG_ORIGINS_CONTENT_DIR=$live/$slot/content
TBG_EDGE_RUNTIME_SOCKET=$runtime/$slot.sock
TBG_HANDOFF_IMAGE=$state/world.handoff
TBG_HANDOFF_RESTORE=$restore
EOF
    mv -T "$target.next" "$target"
}
bootstrap_live() {
    local release=$1
    [[ -x $release/tbg-world-edge && -f $release/release-contract.json ]]
    install -d -m 0755 "$live"
    install -d -m 0700 -o tbg-origins -g tbg-origins "$runtime" "$state"
    ln -sfnT "$release" "$live/a"
    ln -sfnT "$release" "$live/edge"
    printf 'a' > "$state/active"
    chown tbg-origins:tbg-origins "$state/active"
    write_slot_env a 0
    write_slot_env b 0
    # Copy the optional browser Origin only. The public edge never receives DB or SMTP credentials.
    awk '/^TBG_ORIGINS_BROWSER_ORIGIN=/{print}' /etc/tbg-origins/server.env > /etc/tbg-origins/edge-live.env
    cat >> /etc/tbg-origins/edge-live.env <<EOF
TBG_EDGE_BIND=127.0.0.1:8787
TBG_EDGE_OPS_BIND=127.0.0.1:8788
TBG_EDGE_ADMIN_SOCKET=$runtime/admin.sock
TBG_EDGE_STATE_FILE=$state/active
TBG_EDGE_A_SOCKET=$runtime/a.sock
TBG_EDGE_A_ACCOUNTS=127.0.0.1:18870
TBG_EDGE_A_HEALTH=127.0.0.1:18880
TBG_EDGE_B_SOCKET=$runtime/b.sock
TBG_EDGE_B_ACCOUNTS=127.0.0.1:18871
TBG_EDGE_B_HEALTH=127.0.0.1:18881
EOF
    install -m 0644 "$ops/systemd/tbg-origins-edge.service" "$ops/systemd/tbg-origins-authority@.service" /etc/systemd/system/
    local relay=/etc/systemd/system/tbg-origins.service.d/account-relay.conf
    if [[ -f $relay ]]; then
        install -d -m 0755 /etc/systemd/system/tbg-origins-authority@.service.d
        install -m 0600 "$relay" /etc/systemd/system/tbg-origins-authority@.service.d/account-relay.conf
    fi
    install -m 0644 "$ops/systemd/tbg-origins-drain."{service,timer} /etc/systemd/system/
    systemctl daemon-reload
    systemctl enable --now "$unit@a.service" tbg-origins-edge.service
    systemctl disable tbg-origins.service
}
slot_ready() {
    local slot=$1 port=18870 check=18880
    [[ $slot != b ]] || { port=18871; check=18881; }
    for _ in {1..80}; do
        if [[ -S $runtime/$slot.sock ]] && [[ $(curl -fsS --max-time 1 "http://127.0.0.1:$check/health" 2>/dev/null) == ready ]]; then
            curl -fsS --max-time 1 "http://127.0.0.1:$port/account/options" |
                python3 -c 'import json,sys; x=json.load(sys.stdin); assert len(x["appearances"])==3 and x["mail_available"]' || return 1
            local code
            code=$(curl -sS --max-time 2 -o /dev/null -w '%{http_code}' -H 'Content-Type: application/json' --data-binary '{"action":"check_session","session":"0000000000000000000000000000000000000000000000000000000000000000"}' "http://127.0.0.1:$port/account/api") || return 1
            [[ $code == 401 ]] || return 1
            return 0
        fi
        sleep .05
    done
    return 1
}
sync_file() { sync -f "$1"; }
stage() {
    printf '%s\n' "$1" > "$operation/stage.next"
    mv -T "$operation/stage.next" "$operation/stage"
    sync_file "$operation"
}
close_journal() {
    edge_complete
    local end
    end=$journal/finished-$(date -u +%s%N)
    # A sealed image contains per-session credentials and has no purpose once consumed.
    rm -f "$operation/sealed.image" "$operation/unused-cold.image"
    mv -T "$operation" "$end"
    sync_file "$journal"
    rm -f "$boot_guard/same-boot" "$boot_guard/allow-a" "$boot_guard/allow-b"
}
finish() {
    local slot=$1 dest=$2 old=$3
    write_slot_env "$slot" 0
    ln -sfnT "$dest" "$base/current"
    systemctl enable "$unit@$slot.service"
    systemctl disable "$unit@$old.service"
    close_journal
}
load_journal() {
    read -r old < "$operation/old"
    read -r new < "$operation/new"
    read -r dest < "$operation/release"
    read -r mode < "$operation/mode"
    [[ "$old$new" == ab || "$old$new" == ba ]]
    [[ $(dirname "$(realpath "$dest")") == "$base/releases" ]]
}
start_slot() {
    local slot=$1 restore=$2
    write_slot_env "$slot" "$restore"
    touch "$boot_guard/allow-$slot"
    systemctl start "$unit@$slot.service"
    slot_ready "$slot"
    rm -f "$boot_guard/allow-$slot"
}
wait_status() {
    local line
    for _ in {1..120}; do
        line=$(ctl STATUS 2>/dev/null) && { printf '%s\n' "$line"; return 0; }
        sleep .1
    done
    return 1
}
recover() {
    [[ -d $operation ]] || return 0
    local old new dest mode status step route
    load_journal
    step=$(cat "$operation/stage")
    if [[ -s $operation/original-edge ]]; then
        source "$ops/edge-admissions.sh"
        # An interrupted service restart can precede HOLD. Bring up the original
        # decoder while the database and stored route still belong to the old slot.
        if [[ $step == armed && $(cat "$state/active") == "$old" ]] && ! wait_status >/dev/null; then
            edge_running_release "$(cat "$operation/original-edge")"
        fi
    fi
    status=$(wait_status)
    route=$(cat "$state/active")
    # The gateway fsyncs its decision before ACTIVATE. An uncertain reply can only
    # move forward from that decision, since acknowledged inputs may already exist.
    if [[ $route == "$new" || $status == "OK serving $new "* || $status == "OK activating $new "* ]]; then
        if [[ $status != "OK serving $new "* ]]; then
            if [[ $mode == incompatible ]]; then ctl COLD "$new"; else ctl SWITCH "$new"; fi
        fi
        slot_ready "$new"
        finish "$new" "$dest" "$old"
        return
    fi
    if [[ $status == "OK serving $old "* && ( $step == armed || $step == recovering ) ]]; then
        slot_ready "$old"
        write_slot_env "$old" 0
        close_journal
        return
    fi
    if [[ $status == "OK holding "* ]]; then
        if ! ctl HOLD; then
            [[ $(ctl STATUS) == "OK serving $old "* && $step == armed ]] || return 1
            close_journal
            return
        fi
    fi
    stage recovering
    systemctl stop "$unit@$new.service"
    if [[ $mode == incompatible && -f $operation/db-changing ]]; then
        # No public request can reach the destination until COLD commits its slot.
        "$ops/rollout-database.sh" restore "$operation" "$dest"
        start_slot "$old" 0
        ctl COLD "$old"
    else
        if ! systemctl is-active --quiet "$unit@$old.service"; then
            [[ -f $operation/sealed.image ]]
            install -m 0600 -o tbg-origins -g tbg-origins "$operation/sealed.image" "$state/world.handoff"
            start_slot "$old" 1
        fi
        ctl ABORT
    fi
    write_slot_env "$old" 0
    close_journal
}
arm() {
    [[ ! -d $operation ]] || { echo 'A rollout recovery is pending.' >&2; return 1; }
    install -d -m 0700 "$journal"
    install -d -m 0755 -o root -g root "$boot_guard"
    touch "$boot_guard/same-boot"
    local prepared
    prepared=$(mktemp -d "$journal/preparing.XXXXXXXX")
    printf '%s\n' "$old" > "$prepared/old"
    printf '%s\n' "$new" > "$prepared/new"
    printf '%s\n' "$dest" > "$prepared/release"
    printf '%s\n' "$mode" > "$prepared/mode"
    printf 'armed\n' > "$prepared/stage"
    if [[ $edge_action == rotate ]]; then
        readlink -e "$live/edge" > "$prepared/original-edge"
    fi
    # The watchdog waits on the same lock as install-release.sh. An SSH hangup or
    # SIGKILL releases the lock and starts reconciliation without a second operator.
    systemd-run --quiet --collect --unit="tbg-origins-recover-$(date +%s%N)" -p Restart=on-failure -p RestartSec=2 \
        /usr/bin/flock /run/lock/tbg-origins-promote.lock /bin/bash "$ops/live-authority.sh" recover
    mv -T "$prepared" "$operation"
    sync_file "$journal"
}
defer() {
    install -d -m 0700 "$journal"
    printf '%s\n' "$current" "$dest" > "$journal/deferred.next"
    mv -T "$journal/deferred.next" "$journal/deferred"
    sync_file "$journal"
    systemctl enable --now tbg-origins-drain.timer
    echo 'Release queued. Active players stay on the previous version until natural departure.' >&2
}
deferred() {
    exec 9>/run/lock/tbg-origins-promote.lock
    flock -n 9 || return 0
    [[ -s $journal/deferred ]] || return 0
    local -a queued
    mapfile -t queued < "$journal/deferred"
    [[ ${#queued[@]} == 2 && $(dirname "${queued[0]}") == "$base/releases" && $(dirname "${queued[1]}") == "$base/releases" ]]
    if [[ $(readlink -e "$base/current") == "${queued[0]}" ]]; then
        (cd "${queued[1]}" && sha256sum -c --quiet SHA256SUMS)
        local mode
        mode=$(python3 "$ops/release_contract.py" plan "${queued[0]}/release-contract.json" "${queued[1]}/release-contract.json")
        [[ $mode == incompatible ]]
        # The status check alone cannot authorize a migration; promote fences again.
        [[ $(ctl STATUS) == "OK serving "*" peers=0 "* ]] || return 0
        # The candidate controller matches the staged release and shares fd 9's host lock.
        /bin/bash "${queued[1]}/ops/live-authority.sh" promote "${queued[1]}" "$mode" "${queued[0]}"
    fi
    rm -f "$journal/deferred"
    systemctl disable --now tbg-origins-drain.timer
}
promote() {
    local dest=$1 mode=$2 current=$3 old new status edge_action=keep release=$1
    status=$(ctl STATUS)
    [[ $status =~ ^OK\ serving\ ([ab])\ peers=([0-9]+)\  ]] || { echo 'Active rollout requires recovery first.' >&2; return 1; }
    old=${BASH_REMATCH[1]}
    local count=${BASH_REMATCH[2]}
    new=a; [[ $old != a ]] || new=b
    [[ $mode != client-only ]] || { ln -sfnT "$dest" "$base/current"; return; }
    if [[ $mode == incompatible ]]; then
        edge_action=$(edge_contract_action "$current/release-contract.json" "$dest/release-contract.json") || return 75
        if ((count != 0)); then defer; return 75; fi
    fi
    if [[ $edge_action == rotate ]]; then
        source "$ops/edge-admissions.sh"
        gate_prepare
    fi
    arm
    if [[ $edge_action == rotate ]]; then
        if ! edge_seal_empty; then
            close_journal
            defer
            return 75
        fi
        # Start the replacement decoder before migrating data. The unchanged
        # internal ABI lets it seal the old authority and activate the new one.
        edge_running_release "$dest"
        [[ $(ctl STATUS) == "OK serving $old peers=0 "* ]]
        slot_ready "$old"
    fi
    ctl HOLD
    status=$(ctl STATUS)
    if [[ $mode == incompatible && $status != *" peers=0 frozen=0 "* ]]; then
        ctl ABORT
        close_journal
        defer
        return 75
    fi
    install -m 0600 "$state/world.handoff" "$operation/sealed.image"
    sync_file "$operation"
    stage stopping
    systemctl stop "$unit@$old.service"
    ln -sfnT "$dest" "$live/$new"
    if [[ $mode == incompatible ]]; then
        mv -T "$state/world.handoff" "$operation/unused-cold.image"
        "$ops/rollout-database.sh" migrate "$operation" "$dest" "$current"
        start_slot "$new" 0
        ctl COLD "$new"
    else
        start_slot "$new" 1
        ctl SWITCH "$new"
    fi
    finish "$new" "$dest" "$old"
}
[[ ${BASH_SOURCE[0]} == "$0" ]] || return 0
case ${1:-} in
    bootstrap) bootstrap_live "$2" ;;
    promote) promote "$2" "$3" "$4" ;;
    recover) recover ;;
    deferred) deferred ;;
    *) echo 'Usage: live-authority.sh bootstrap RELEASE | promote RELEASE MODE PREVIOUS | recover' >&2; exit 2 ;;
esac
