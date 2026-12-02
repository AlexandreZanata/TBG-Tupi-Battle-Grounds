#!/usr/bin/env bash
# Recover a legacy-to-edge bootstrap if the installer loses its process before opening admissions.
bootstrap_dir=/var/lib/tbg-origins-deployment
bootstrap_record=$bootstrap_dir/legacy-bootstrap

bootstrap_write() {
    local phase=$1 tmp
    tmp=$(mktemp "$bootstrap_dir/.record.XXXXXXXX") || return 1
    printf '%s\n' "$phase" "$release" "$previous" "$backup" "$bots_were_active" "$bots_were_enabled" > "$tmp" &&
        chmod 0600 "$tmp" && sync -f "$tmp" && mv -fT "$tmp" "$bootstrap_record" && sync -f "$bootstrap_dir"
}

bootstrap_arm() {
    install -d -m 0700 -o root -g root "$bootstrap_dir"
    [[ ! -e $bootstrap_record && -s $backup/server.service ]] || return 1
    install -d -m0755 /usr/local/libexec
    install -m0755 "$release/ops/bootstrap-journal.sh" /usr/local/libexec/tbg-origins-bootstrap-recover
    install -m0644 "$release/ops/systemd/tbg-origins-bootstrap-recover."{service,timer} /etc/systemd/system/
    systemctl daemon-reload
    systemctl enable --now tbg-origins-bootstrap-recover.timer
    bootstrap_write armed
}

bootstrap_stage() {
    case "$1" in sealed|stopping|dumped|migrating|db-restored|previous-ready|committed) ;; *) return 1;; esac
    bootstrap_write "$1"
}

bootstrap_done() {
    rm -f -- "$bootstrap_record" && sync -f "$bootstrap_dir" || return 1
    systemctl disable --now tbg-origins-bootstrap-recover.timer
}

bootstrap_health() {
    for _ in {1..80}; do
        if [[ $(curl -fsS --max-time 1 http://127.0.0.1:8788/health 2>/dev/null) == ready ]] &&
            curl -fsS --max-time 2 http://127.0.0.1:8787/account/options >/dev/null; then
            return 0
        fi
        sleep .1
    done
    return 1
}

bootstrap_restore_database() {
    local present quarantine
    [[ -s $backup/world.dump ]] && pg_restore --list "$backup/world.dump" >/dev/null || return 1
    # Admissions and both authorities are stopped. Retain every failed or partially restored copy.
    present=$(sudo -u postgres psql -XAtq -v ON_ERROR_STOP=1 -d postgres \
        -c "SELECT count(*) FROM pg_database WHERE datname='tbg_origins'") || return 1
    if [[ $present == 1 ]]; then
        quarantine=tbg_origins_failed_$(date -u +%Y%m%d%H%M%S%N)
        sudo -u postgres psql -Xq -v ON_ERROR_STOP=1 -d postgres \
            -c "ALTER DATABASE tbg_origins RENAME TO $quarantine" || return 1
    elif [[ $present != 0 ]]; then
        return 1
    fi
    sudo -u postgres pg_restore --exit-on-error --create -d postgres < "$backup/world.dump" &&
        bootstrap_stage db-restored
}

bootstrap_stop_candidate() {
    local unit
    for unit in tbg-origins-edge.service tbg-origins-authority@a.service tbg-origins-authority@b.service; do
        if [[ $(systemctl show "$unit" -p LoadState --value) != not-found ]]; then
            systemctl stop "$unit" && systemctl disable "$unit" || return 1
        fi
    done
    systemctl stop tbg-origins.service
}

bootstrap_reconcile() {
    local -a record=()
    [[ -f $bootstrap_record ]] || return 0
    mapfile -t record < "$bootstrap_record"
    [[ ${#record[@]} == 6 ]] || return 1
    local phase=${record[0]} release=${record[1]} previous=${record[2]} backup=${record[3]}
    local bots_were_active=${record[4]} bots_were_enabled=${record[5]}
    [[ $(dirname "$release") == /opt/tbg-origins/releases && $(dirname "$previous") == /opt/tbg-origins/releases &&
       $(dirname "$backup") == /var/backups/tbg-origins && -s $backup/server.service &&
       $bots_were_active =~ ^[01]$ && $bots_were_enabled =~ ^[01]$ ]] || return 1
    # Re-acquire the holding listener if the service manager itself restarted.
    gate_prepare || return 1
    case "$phase" in
        committed)
            bootstrap_health && gate_open && bootstrap_done
            return $?
            ;;
        armed|sealed) ;;
        stopping|dumped|migrating|db-restored)
            gate_close && bootstrap_stop_candidate || return 1
            if [[ $phase == migrating ]]; then bootstrap_restore_database || return 1; fi
            ln -sfnT "$previous" /opt/tbg-origins/current &&
                install -m0644 "$backup/server.service" /etc/systemd/system/tbg-origins.service &&
                systemctl daemon-reload && systemctl enable --now tbg-origins.service || return 1
            ;;
        previous-ready) ;;
        *) return 1;;
    esac
    bootstrap_health && bootstrap_stage previous-ready && gate_open || return 1
    if (( bots_were_enabled )); then systemctl enable tbg-origins-bots.service || return 1; fi
    if (( bots_were_active )); then systemctl start tbg-origins-bots.service || return 1; fi
    bootstrap_done
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    set -euo pipefail
    umask 077
    [[ $EUID == 0 ]]
    exec 9>/run/lock/tbg-origins-promote.lock
    flock -n 9 || exit 0
    [[ -f $bootstrap_record ]] || exit 0
    release=$(sed -n '2p' "$bootstrap_record")
    [[ $(dirname "$release") == /opt/tbg-origins/releases && -r $release/ops/edge-admissions.sh ]]
    source "$release/ops/edge-admissions.sh"
    bootstrap_reconcile
fi
