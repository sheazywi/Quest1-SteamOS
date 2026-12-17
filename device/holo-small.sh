#!/bin/sh
# Override only ExecStart. Keep each unit's existing UID, groups, ordering,
# input device setup and restart policy. The scripts stay available for rollback.
set -eu
bin=/usr/local/bin/q1-small
configure() {
    unit=$1 mode=$2
    if [ "$selection" != all ] && [ "$selection" != "$mode" ]; then return; fi
    dir=/etc/systemd/system/$unit.service.d
    file=$dir/50-quest1-rust.conf
    if [ "$action" = install ] && [ -x "$bin" ]; then
        mkdir -p "$dir"
        printf '[Service]\nExecStart=\nExecStart=%s %s\n' "$bin" "$mode" > "$file.new"
        mv "$file.new" "$file"
    elif [ -f "$file" ]; then
        mv "$file" "$file.disabled"
    fi
}
action=${1:-install}
selection=${2:-all}
case "$action" in install|fallback) ;; *) exit 2;; esac
case "$selection" in all|battery|wifi|volume|power|jack|echo) ;; *) exit 2;; esac
configure quest1-battery battery
configure q1-wifipower wifi
configure quest1-volkeys volume
configure quest1-powerbutton power
configure quest1-jack jack
configure quest1-aecgate echo
systemctl daemon-reload
