# Rotate a wire-incompatible gateway only behind the existing TCP admission bridge.
edge_contract_action() {
    python3 - "$1" "$2" <<'PY'
import json, sys
with open(sys.argv[1]) as old, open(sys.argv[2]) as new:
    before, after = json.load(old), json.load(new)
if before["edge_abi"] != after["edge_abi"]:
    sys.exit("Internal gateway interface changed; a matching handoff adapter is required.")
print("keep" if before["wire"] == after["wire"] else "rotate")
PY
}

edge_running_release() {
    local destination=$1 pid
    [[ -x $destination/tbg-world-edge && $(dirname "$destination") == "$base/releases" ]] || return 1
    ln -sfnT "$destination" "$live/edge" || return 1
    pid=$(systemctl show tbg-origins-edge.service -p MainPID --value) || return 1
    if [[ $pid != 0 && /proc/$pid/exe -ef "$destination/tbg-world-edge" ]]; then return 0; fi
    systemctl restart tbg-origins-edge.service || return 1
    wait_status >/dev/null
}

edge_seal_empty() {
    # No accepted WS, pending HELLO, HTTP keepalive or direct connection may be discarded.
    gate_close && gate_probe && old_idle
}

edge_complete() {
    [[ -s $operation/original-edge ]] || return 0
    local selected old_slot destination chosen
    # The gateway writes the selected slot without a trailing newline, so `read`
    # would report EOF here even though it captured the slot.
    selected=$(<"$state/active") || return 1
    [[ $selected == a || $selected == b ]] || return 1
    read -r old_slot < "$operation/old" || return 1
    if [[ $selected == "$old_slot" ]]; then
        read -r destination < "$operation/original-edge" || return 1
    else
        read -r chosen < "$operation/new" || return 1
        [[ $selected == "$chosen" ]] || return 1
        read -r destination < "$operation/release" || return 1
    fi
    edge_running_release "$destination" || return 1
    [[ $(ctl STATUS) == "OK serving $selected "* ]] || return 1
    gate_open
}
