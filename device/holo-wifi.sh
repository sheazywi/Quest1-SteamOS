#!/bin/sh
# Native Wi-Fi on Holo: NetworkManager (what the Steam UI drives) runs wlan0 only, usb0 stays with
# systemd-networkd. wlan0 itself comes from android-modem-wifi.service (holo-android-modem.sh).
# Usage (on the headset): holo-wifi.sh install
set -e
P="networkmanager wpa_supplicant iw iproute2"
pacman -Q $P >/dev/null 2>&1 || pacman -S --needed --noconfirm $P
mkdir -p /etc/NetworkManager/conf.d
cat > /etc/NetworkManager/conf.d/10-holo-quest.conf <<EOF2
# NetworkManager runs the Wi-Fi only; usb0 (the USB link to the PC) stays with systemd-networkd.
[main]
dns=default
[keyfile]
unmanaged-devices=*,except:interface-name:wlan0
[device]
wifi.backend=wpa_supplicant
wifi.scan-rand-mac-address=no
EOF2
cat > /etc/systemd/network/10-usb0.network <<EOF2
[Match]
Name=usb0
[Network]
# USB link to the PC only (PC = 192.168.77.2). Internet comes from the Wi-Fi (NetworkManager).
Address=192.168.77.1/24
ConfigureWithoutCarrier=yes
IPv6AcceptRA=no
IPv6SendRA=no
EOF2
networkctl reload || true   # 2026-12-10: times out while systemd is busy; the config is picked up at the next boot
# android-modem-wifi.service is enabled by holo-android-modem.sh install, which runs after this script
systemctl enable NetworkManager.service
# 2026-12-11: after a reboot NetworkManager listed wlan0 as "unmanaged" and the Wi-Fi stayed down until NetworkManager was
# restarted: wlan0 was created by android-modem.service 12 s after NetworkManager had started (it was there first, with
# no device to manage). NetworkManager now starts once the modem and its Wi-Fi firmware are up.
# 2026-12-18: modem startup runs in stages; the firmware (wlan0) is android-modem-wifi.service, which needs the
# core unit (QRTR, pd-mapper, remote FS, binder). Start NetworkManager after the Wi-Fi stage, not the core one.
mkdir -p /etc/systemd/system/NetworkManager.service.d
cat > /etc/systemd/system/NetworkManager.service.d/quest1-after-modem.conf <<'EOF3'
[Unit]
After=android-modem-wifi.service
Wants=android-modem-wifi.service
EOF3
# No boot stall waiting for a network (issue #114). NetworkManager's wait: 30 s when no Wi-Fi network is around.
# systemd-networkd's, which Holo's preset enables (90-systemd.preset): it waits for usb0, networkd's only link, which
# has no carrier without the USB cable, and so runs to its 120 s timeout on every wireless boot of a fresh image. The
# development headset had it masked by hand since 2026-10-05, which is why it never stalled there (2026-12-18).
# The consumers wait for the Wi-Fi themselves (q1-fixed-name polls the address every 10 s, q1-update has
# need_net/wifi_watch); Steam starts offline, so network-online must not gate boot.
systemctl disable NetworkManager-wait-online.service
systemctl mask systemd-networkd-wait-online.service

# Wi-Fi power saving only while little goes through (user, 2026-11-12): the chip sleeps between beacons when idle
# (battery), and stays awake while a stream or a download runs, where its wake-ups would delay packets. q1-wifipower
# looks at wlan0's byte counters every 0.5 s: power saving off above 1 MB/s, back on after 30 s below 128 kB/s. It sets
# the state again every 30 s, since a reconnection gives the driver's default (on) back.
# 2026-12-10: every 0.5 s instead of 2 s, and held off while Steam Link VR submits pictures. With power saving on, the
# frame after an 80 ms pause lost 147 of its 180 datagrams (udpburst.py, docs/streaming.md "Stalls of 1-3 s worn"), the
# kind of loss vrlink aborts its stream on, and the first burst of each stream came while it was still on (it took up
# to 2 s to go off). A stream whose traffic falls below 128 kB/s for 30 s (a still loading screen) could also have
# turned it back on in the middle of a session. vrlink's shim counts its submits in /dev/shm/quest1-vrlink-poses (the
# first u32, src/vklayer-steamvr/quest1_views.h q1_poses.n): while that count moves the stream runs, whatever its rate.
mkdir -p /usr/local/sbin
cat > /usr/local/sbin/q1-wifipower <<'EOF2'
#!/bin/bash
D=wlan0 S=/sys/class/net/wlan0/statistics P=/dev/shm/quest1-vrlink-poses
want=on cur='' calm=0 tick=0 last='' sub=''
while :; do
	# Bash reads sysfs directly. Avoid a subshell and an od process every
	# half second when the headset has not started a Steam Link session.
	read -r r 2>/dev/null < "$S/rx_bytes" || r=0
	read -r t 2>/dev/null < "$S/tx_bytes" || t=0
	now=$((r + t))
	n=
	if [[ -r $P ]]; then
		n=$(od -An -tu4 -N4 "$P" 2>/dev/null)
		n=${n// /}
	fi
	# 2026-12-11: count silence once. Previously the submit hold and the
	# quiet-traffic timer ran consecutively, leaving power saving off for 60 s.
	if [[ -n $n && $n != 0 && $n != "$sub" ]]; then
		want=off calm=0
	elif [[ -n $last ]] && (( now >= last )); then
		rate=$(((now - last) * 2))
		if (( rate > 1048576 )); then
			want=off calm=0
		elif (( rate < 131072 )); then
			calm=$((calm + 1))
			(( calm >= 60 )) && want=on
		else
			calm=0
		fi
	else
		calm=0
	fi
	sub=$n
	last=$now
	tick=$((tick + 1))
	if [ "$want" != "$cur" ] || [ $tick -ge 60 ]; then
		[ -d /sys/class/net/$D ] && iw dev $D set power_save $want 2>/dev/null &&
			{ [ "$want" != "$cur" ] && echo "q1-wifipower: power saving $want"; cur=$want; }
		tick=0
	fi
	sleep 0.5
done
EOF2
chmod 755 /usr/local/sbin/q1-wifipower
cat > /etc/systemd/system/q1-wifipower.service <<'EOF2'
[Unit]
Description=Wi-Fi power saving only while the link is quiet (q1-wifipower)
After=NetworkManager.service

[Service]
ExecStart=/usr/local/sbin/q1-wifipower
Restart=always
RestartSec=10
Nice=10

[Install]
WantedBy=multi-user.target
EOF2
systemctl enable q1-wifipower.service
