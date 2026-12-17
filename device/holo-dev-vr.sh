#!/bin/sh
# Developer switch "Keep VR running" (VR Settings > Developer in the panel).
#
# While /run/quest1-devvr/on exists, Monado shows frames with nobody wearing the headset
# (QUEST1_IGNORE_PROX=1) and SteamVR does not pause its compositor or turn the panels off, so VR stays
# open for development and tests. The panel (user steamos) creates or removes the flag; a path unit
# notices and quest1-dev-vr applies it: a volatile Monado drop-in, then Monado and SteamVR restarted
# through the shared lock (device/q1restart.sh).
#
# Safety, so that it can never strand the headset:
#   - the flag lives on /run (tmpfs): the switch is off after every boot;
#   - the OLED panels stay lit unworn (burn-in), so the switch turns itself off 2 hours after it was set
#     (quest1-dev-vr-off.timer), and the user can always turn it off from the panel;
#   - nothing here writes a partition or touches Meta's files; the drop-in is under /run.
# Run this once on the headset (as root) to install it; it is also called by the image build.
set -e

install -d -m 755 /usr/local/sbin /etc/systemd/system /etc/tmpfiles.d

cat > /etc/tmpfiles.d/quest1-devvr.conf <<'T'
d /run/quest1-devvr 0755 steamos steamos -
T
systemd-tmpfiles --create /etc/tmpfiles.d/quest1-devvr.conf

cat > /usr/local/sbin/quest1-dev-vr <<'S'
#!/bin/sh
# quest1-dev-vr: makes the system match /run/quest1-devvr/on (see device/holo-dev-vr.sh)
exec 8>/run/quest1-devvr.lock; flock 8   # the path unit and the timer may both call: one at a time
FLAG=/run/quest1-devvr/on
DROP=/run/systemd/system/monado.service.d/zz-dev-vr.conf
case "$1" in
off) rm -f "$FLAG" ;;   # the timer: remove the flag, the path unit then calls "sync"
esac
if [ -e "$FLAG" ]; then want=on; else want=off; fi
[ -e "$DROP" ] && have=on || have=off
[ "$want" = "$have" ] && exit 0
if [ "$want" = on ]; then
	mkdir -p "${DROP%/*}"
	printf '[Service]\nEnvironment=QUEST1_IGNORE_PROX=1\n' > "$DROP"
	systemctl stop quest1-dev-vr-off.timer 2>/dev/null
	systemctl start quest1-dev-vr-off.timer
else
	rm -f "$DROP"
	systemctl stop quest1-dev-vr-off.timer 2>/dev/null
fi
systemctl daemon-reload
# Monado reads QUEST1_IGNORE_PROX at start, so it restarts; SteamVR after it (its direct connection to
# Monado breaks otherwise). The brightness stays where the user put it.
sh /root/q1restart.sh main "dev vr $want" sh -c 'systemctl restart monado; sleep 4; quest1-frame restart'
S
chmod 755 /usr/local/sbin/quest1-dev-vr

cat > /etc/systemd/system/quest1-dev-vr.service <<'U'
[Unit]
Description=Apply the developer switch "Keep VR running"
[Service]
Type=oneshot
ExecStart=/usr/local/sbin/quest1-dev-vr sync
U
cat > /etc/systemd/system/quest1-dev-vr.path <<'U'
[Unit]
Description=Watch the developer switch "Keep VR running"
[Path]
PathChanged=/run/quest1-devvr
[Install]
WantedBy=multi-user.target
U
cat > /etc/systemd/system/quest1-dev-vr-off.service <<'U'
[Unit]
Description=Turn the developer switch "Keep VR running" off
[Service]
Type=oneshot
ExecStart=/usr/local/sbin/quest1-dev-vr off
U
cat > /etc/systemd/system/quest1-dev-vr-off.timer <<'U'
[Unit]
Description=The developer switch turns itself off after 2 hours (OLED burn-in)
[Timer]
OnActiveSec=2h
U
systemctl daemon-reload
systemctl enable --now quest1-dev-vr.path
