# Loopback admission control for the single-authority Caddy upstream.
# Loaded by install-release.sh under its exclusive deployment lock.
gate_dir=/run/tbg-origins-admissions
gate_port=18787
gate_service=tbg-origins-admissions
gate_chain=TBG_ORIGINS_ADMIT
gate_rule=(-o lo -p tcp -d 127.0.0.1 --dport 8787 --syn -m owner --uid-owner "$(id -u caddy)"
           -m comment --comment tbg-origins-admissions -j "$gate_chain")

gate_ip() { iptables -w 3 -t nat "$@"; }

gate_open() {
    touch "$gate_dir/pass" || return 1
    if ! gate_ip -C "$gate_chain" -j RETURN 2>/dev/null; then
        gate_ip -I "$gate_chain" 1 -j RETURN || return 1
    fi
}

gate_routes() {
    # The redirect instruction remains installed. Deleting the last REDIRECT rule can
    # invalidate an active translated flow. A RETURN changes only subsequent SYNs.
    if ! gate_ip -S "$gate_chain" >/dev/null 2>&1; then
        gate_ip -N "$gate_chain"
        gate_ip -A "$gate_chain" -p tcp -j REDIRECT --to-ports "$gate_port"
        gate_ip -I "$gate_chain" 1 -j RETURN
    fi
    local chain_rules first_jump
    chain_rules=$(gate_ip -S "$gate_chain") || return 1
    # A partially installed or operator-modified chain must not admit world writers.
    awk -v chain="$gate_chain" -v port="$gate_port" '
        $1=="-N" && $2==chain { next }
        $0=="-A " chain " -j RETURN" && !redirect && !bypass++ { next }
        $0=="-A " chain " -p tcp -j REDIRECT --to-ports " port && !redirect++ { next }
        { bad=1 }
        END { exit !(!bad && redirect==1) }
    ' <<< "$chain_rules" || return 1
    if ! gate_ip -C OUTPUT "${gate_rule[@]}" 2>/dev/null; then
        gate_ip -I OUTPUT 1 "${gate_rule[@]}"
    fi
    first_jump=$(gate_ip -S OUTPUT | awk '$1=="-A" && !first {first=$0} END {print first}') || return 1
    [[ "$first_jump" == *" -j $gate_chain" ]]
}

gate_prepare() {
    local pid
    install -d -m 0755 "$gate_dir"
    if ! systemctl is-active --quiet "$gate_service"; then
        systemd-run --quiet --collect --unit "$gate_service" \
            -p DynamicUser=yes -p NoNewPrivileges=yes -p ProtectSystem=strict \
            -p Restart=on-failure -p RestartSec=1 \
            /usr/bin/python3 "$release/ops/hold_connections.py" \
            --listen "$gate_port" --upstream 8787 --pass-file "$gate_dir/pass"
    fi
    for _ in {1..40}; do
        pid=$(systemctl show "$gate_service" -p MainPID --value)
        if [[ "$pid" != 0 ]] && ss -Hlntp "sport = :$gate_port" | grep -Fq "pid=$pid,"; then
            gate_routes
            return $?
        fi
        sleep .05
    done
    return 1
}

gate_close() {
    rm -f "$gate_dir/pass"
    if gate_ip -C "$gate_chain" -j RETURN 2>/dev/null; then
        gate_ip -D "$gate_chain" -j RETURN
    fi
}

gate_probe() {
    # Test the actual kernel owner match without asking Caddy to discard any configuration.
    local rc=0
    sudo -u caddy curl --noproxy '*' -s -o /dev/null --max-time 0.25 \
        http://127.0.0.1:8787/account/options || rc=$?
    [[ $rc == 28 ]]
}

old_idle() {
    local metrics sockets
    metrics=$(curl -fsS --max-time 2 http://127.0.0.1:8788/metrics) || return 1
    awk '$1=="tbg_origins_pending_handshakes" || $1=="tbg_origins_active_connections" {
             seen++; if ($2 != 0) busy=1 } END {exit !(seen==2 && !busy)}' <<< "$metrics" || return 1
    # Existing HTTP keep-alives can carry a later account POST or WS upgrade. Include
    # pre-rule half-opens in this check. Only the authority's listening socket may remain.
    sockets=$(ss -Htna 'sport = :8787') || return 1
    awk '$1!="LISTEN" && $1!="TIME-WAIT" {busy=1} END {exit busy}' <<< "$sockets"
}

source "$(dirname "${BASH_SOURCE[0]}")/bootstrap-journal.sh"
