#!/bin/sh
set -eu
test -x /usr/local/lib/q1-panel
test -x /usr/local/bin/q1-dashboard
unit=/etc/systemd/system/quest1-home.service
cat > "$unit.new" <<'UNIT'
[Unit]
Description=Quest native VR Home
Requires=quest1-frame-dashboard.service
After=quest1-frame-dashboard.service
PartOf=quest1-frame-dashboard.service quest1-steamvr.service
StartLimitIntervalSec=120
StartLimitBurst=10

[Service]
User=steamos
Environment=HOME=/home/steamos USER=steamos Q1_HOME_SERVICE=1
ExecStart=/usr/local/bin/q1-dashboard
Restart=always
RestartSec=4
Nice=5
LimitCORE=0

[Install]
WantedBy=quest1-frame-dashboard.service
UNIT
mv "$unit.new" "$unit"
dir=/etc/systemd/system/quest1-frame-dashboard.service.d
mkdir -p "$dir"
printf '[Service]\nExecStartPost=\n' > "$dir/90-quest-home.conf.new"
mv "$dir/90-quest-home.conf.new" "$dir/90-quest-home.conf"
systemctl daemon-reload
systemctl enable quest1-home.service
