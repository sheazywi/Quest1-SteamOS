#!/bin/sh
set -eu
action=${1:-install}
selection=${2:-all}
case "$action" in install|fallback) ;; *) exit 2;; esac
case "$selection" in all|manager) ;; *) exit 2;; esac
configure() {
    if [ "$selection" != all ] && [ "$selection" != "$1" ]; then return; fi
    dir=/etc/systemd/system/$2.service.d
    file=$dir/50-quest1-rust.conf
    bin=/usr/local/bin/q1-$1
    if [ "$action" = install ] && [ -x "$bin" ]; then
        mkdir -p "$dir"
        printf '[Service]\nExecStart=\nExecStart=%s\n' "$bin" > "$file.new"
        mv "$file.new" "$file"
    elif [ -f "$file" ]; then
        mv "$file" "$file.disabled"
    fi
}
configure manager q1-steamos-manager
systemctl daemon-reload
