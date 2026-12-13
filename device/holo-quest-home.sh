#!/bin/sh
set -eu
test -x /usr/local/lib/q1-panel
test -x /usr/local/bin/q1-dashboard
unit=/etc/systemd/system/quest1-home.service
cat > "$unit.new" <<'UNIT'
[Unit]
Description=Quest native VR Home
Requires=quest1-steamvr.service
After=quest1-steamvr.service quest1-vrsession.service
PartOf=quest1-steamvr.service
StartLimitIntervalSec=120
StartLimitBurst=10

[Service]
User=steamos
Environment=HOME=/home/steamos USER=steamos Q1_HOME_SERVICE=1
ExecStartPre=/bin/sh -c 'for i in $(seq 1 30); do pgrep -u steamos -x vrcompositor >/dev/null && exit 0; sleep 1; done; exit 1'
ExecStart=/usr/local/bin/q1-dashboard
Restart=always
RestartSec=4
Nice=5
LimitCORE=0

[Install]
WantedBy=quest1-steamvr.service
UNIT
mv "$unit.new" "$unit"
systemctl disable quest1-frame-dashboard.service 2>/dev/null || true
systemctl daemon-reload
systemctl enable quest1-home.service
