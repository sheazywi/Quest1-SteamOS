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
iface=$(ip -4 -o addr show scope global | awk '$2 ~ /^wl/ {print $2; exit}')
test -n "$iface"
key=$(awk '{print $2}' /etc/ssh/ssh_host_ed25519_key.pub)
test -n "$key"
suffix=$(printf %s "$key" | sha256sum | cut -c1-16)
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
usermod -aG aid_inet avahi
mv "$conf.new" "$conf"
mv "$dir/q1-discovery.conf.new" "$dir/q1-discovery.conf"
systemctl daemon-reload
systemctl add-wants sshd.service avahi-daemon.service
systemctl start avahi-daemon.service
