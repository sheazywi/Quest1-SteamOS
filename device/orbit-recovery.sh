#!/bin/sh
# Existing systemd restart policies handle crashes. No watcher in the idle stack.
set -eu
for unit in quest1-home q1-qam; do
    dir=/etc/systemd/system/$unit.service.d
    mkdir -p "$dir"
    cat > "$dir/orbit-recovery.conf.new" <<'EOF'
[Service]
ExecStopPost=-/usr/local/lib/orbit-report %n
EOF
    mv "$dir/orbit-recovery.conf.new" "$dir/orbit-recovery.conf"
done
cat >/usr/local/lib/orbit-report.new <<'EOF'
#!/bin/sh
[ "$SERVICE_RESULT" != success ] || exit 0
mem=$(awk '/^MemAvailable:/{print int($2/1024)}' /proc/meminfo)
logger -t orbit-recovery -- "$1 result=$SERVICE_RESULT exit=$EXIT_CODE status=$EXIT_STATUS available_mib=$mem"
EOF
chmod 755 /usr/local/lib/orbit-report.new
mv /usr/local/lib/orbit-report.new /usr/local/lib/orbit-report
systemctl daemon-reload
