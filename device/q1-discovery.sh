#!/bin/sh
# Sent over the pinned SSH session by qsh.py. Give Avahi its own Wi-Fi-only
# configuration without changing system hostname, resolver or vendor files.
set -eu
command -v avahi-daemon >/dev/null
dir=/etc/systemd/system/avahi-daemon.service.d
conf=/etc/avahi/q1-discovery.conf
if [ ! -f "$dir/q1-discovery.conf" ] &&
   { systemctl is-active --quiet avahi-daemon || systemctl is-enabled --quiet avahi-daemon; }; then
    echo "An existing Avahi setup is already in use. Leaving it unchanged." >&2
    exit 1
fi
# 2026-12-17: the Wi-Fi address can be mid-renewal when this runs over SSH, so
# the detection retries instead of failing on a single empty read.
iface=""
for _ in 1 2 3 4 5 6 7 8 9 10; do
    iface=$(ip -4 -o addr show scope global | awk '$2 ~ /^wl/ {print $2; exit}')
    if [ -n "$iface" ]; then break; fi
    sleep 1
done
test -n "$iface"
key=$(awk '{print $2}' /etc/ssh/ssh_host_ed25519_key.pub)
test -n "$key"
suffix=$(printf %s "$key" | sha256sum | cut -c1-16)
# 2026-12-17: two names, two mechanisms. The host-name below is the per-headset
# key-derived name (q1-<suffix>): unique, and the daemon tracks its address. The
# fixed name quest1.local is published separately by avahi-publish further down,
# because the daemon's host-name is a single label (it is not split on commas,
# and a second name for one address collides on the reverse entry unless the
# publisher skips it with -R; measured: "Local name collision"). The fixed name
# is known to the PC before any pairing, so the first Wi-Fi connect needs no USB
# and no scan-by-name; the key-derived name keeps per-headset uniqueness.
mkdir -p "$dir"
cat > "$conf.new" <<EOF
[server]
host-name=q1-$suffix
allow-interfaces=$iface
use-ipv4=yes
use-ipv6=no
ratelimit-interval-usec=1000000
ratelimit-burst=100
[publish]
publish-workstation=no
publish-hinfo=no
publish-domain=no
EOF
cat > "$dir/q1-discovery.conf.new" <<EOF
[Unit]
PartOf=sshd.service
[Service]
# The Quest kernel requires GID 3003 for IP sockets.
SupplementaryGroups=aid_inet
ExecStart=
ExecStart=/usr/bin/avahi-daemon -s -f $conf
EOF
# The fixed name: a standing publisher. -R skips the reverse entry so the second
# name does not collide with the host-name's reverse record for the same address.
# It re-publishes when the Wi-Fi address changes or the publisher exits (the
# daemon restarting withdraws the record), so the name stays current.
cat > /usr/local/bin/q1-fixed-name.sh.new <<'E'
#!/bin/sh
set -eu
last=""
pid=""
while :; do
    ip=$(ip -4 -o addr show scope global | awk '$2 ~ /^wl/ {print $4; exit}' | cut -d/ -f1 || true)
    if [ -n "$ip" ]; then
        if [ "$ip" != "$last" ] || [ -z "$pid" ] || ! kill -0 "$pid" 2>/dev/null; then
            if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; fi
            avahi-publish -a -R quest1.local "$ip" &
            pid=$!
            last="$ip"
        fi
    fi
    sleep 10
done
E
cat > /etc/systemd/system/q1-fixed-name.service.new <<'E'
[Unit]
Description=Quest 1 fixed mDNS name
After=avahi-daemon.service network-online.target
Wants=network-online.target

[Service]
ExecStart=/usr/local/bin/q1-fixed-name.sh
Restart=always
RestartSec=5

[Install]
WantedBy=multi-user.target
E
usermod -aG aid_inet avahi
mv "$conf.new" "$conf"
mv "$dir/q1-discovery.conf.new" "$dir/q1-discovery.conf"
chmod 755 /usr/local/bin/q1-fixed-name.sh.new
mv /usr/local/bin/q1-fixed-name.sh.new /usr/local/bin/q1-fixed-name.sh
mv /etc/systemd/system/q1-fixed-name.service.new /etc/systemd/system/q1-fixed-name.service
systemctl daemon-reload
systemctl add-wants sshd.service avahi-daemon.service
systemctl start avahi-daemon.service
systemctl enable --now q1-fixed-name.service