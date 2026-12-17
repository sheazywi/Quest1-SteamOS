#!/bin/sh
set -eu
cd "$(dirname "$0")"
dest=/usr/local/sbin/orbit-devices
install -m755 orbit-devices "$dest.new"
mv "$dest.new" "$dest"
conf=/etc/sudoers.d/orbit-connect
printf '%s\n' 'steamos ALL=(root) NOPASSWD: /usr/local/sbin/orbit-devices list, /usr/local/sbin/orbit-devices revoke *' > "$conf.new"
chmod 440 "$conf.new"
visudo -cf "$conf.new" >/dev/null
mv "$conf.new" "$conf"
