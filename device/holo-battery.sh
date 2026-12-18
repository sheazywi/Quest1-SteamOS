#!/bin/sh
# Battery state for Steam (every 5 s): q1-battery. The power LED: q1-led (src/q1led), its effects chosen in
# /etc/quest1/led.conf (`q1-led set effect=... color=...`, `q1-led list`); by default the battery's colours below.
#
# Steam: on the Steam Frame (-steamframe), Steam reads the battery from /run/vpower/ (steamclient's
# battery manager, query mode 3) before the Deck's /sys/class/power_supply/BAT* and SDL: without it
# it fell back to SDL, which has no charge time ("?h ?min"). Files: battery_percent,
# secs_until_battery_full, secs_until_shutdown_request, ac_status (Connected / Disconnected),
# battery_status (Charging / Discharging / Full). The times are UPower's (averaged rate).
# secs_until_shutdown_request is when Steam powers the headset off: 0 makes it shut down at once
# (it did, 2026-11-03), so it is never under 60 s except on an empty battery without charger; when
# UPower has no time to empty (charging) it is estimated from the charge and the current.
#
# LED (the PMI8998 RGB LED, /sys/class/leds/{red,green,blue}), q1-led's default effect, as on the stock Quest 1
# (q1-battery drew it until 2026-12-04):
#  - under 10 % (config_lowBatteryWarningLevel): red, steady (Meta's
#    config_notificationsBatteryLowAnimation is empty);
#  - charging: orange, green when full or from 98 % (config_oculusFullBatteryLevel), asleep too;
#  - on battery: white while the headset is on (user, 2026-11-03), off in standby
#    (/run/quest1-standby).
# Meta's BatteryService sets the battery colours through the Monterey light HAL (framework-res:
# low 0xff0000, medium 0xff4600, full 0x00ff00), each channel scaled by the HAL's 0.2745 (70/255):
# red 70, orange 70/19, green 70; white the same 70. The bootloader leaves it lit (yellow) and
# nothing turned it off before.
#
# Run as root: sh holo-battery.sh install
set -e
[ "$1" = install ] || { echo "usage: $0 install" >&2; exit 2; }

cat > /usr/local/sbin/q1-battery <<'EOF'
#!/bin/bash
# q1-battery: /run/vpower for Steam (device/holo-battery.sh); the power LED is q1-led's.
P=/sys/class/power_supply
V=/run/vpower
put() {
	local previous
	if [[ -f $V/$1 ]] && read -r previous < "$V/$1" && [[ $previous == "$2" ]]; then return; fi
	printf '%s\n' "$2" > "$V/.$1" && mv "$V/.$1" "$V/$1"
}
upower_secs() {
	local type value
	read -r type value < <(busctl --timeout=1s get-property org.freedesktop.UPower \
		/org/freedesktop/UPower/devices/battery_battery org.freedesktop.UPower.Device "$1" 2>/dev/null)
	[[ $type == x && $value =~ ^[1-9][0-9]*$ ]] || value=0
	printf -v "$2" '%s' "$value"
}
online() {
	local state
	[[ -r $1 ]] && read -r state < "$1" && [[ $state == 1 ]]
}
publish() {
	local level status ac=Disconnected st full=0 empty=0 cf cn
	# Never turn a missing gauge sample into an empty battery.
	read -r level < "$P/battery/capacity" && [[ $level =~ ^([0-9]|[1-9][0-9]|100)$ ]] || return 1
	read -r status < "$P/battery/status" || return 1
	if online "$P/usb/online" || online "$P/dc/online"; then ac=Connected; fi
	case $status in
	Charging|Full) st=$status ;;
	Discharging|"Not charging") st=Discharging; [[ $ac == Connected ]] && st=Charging ;;
	*) return 1 ;;
	esac

	# 2026-12-11: only ask for the estimate that applies to this power source.
	if [[ $st == Discharging ]]; then
		upower_secs TimeToEmpty empty
	elif [[ $st == Charging ]]; then
		upower_secs TimeToFull full
	fi
	if (( empty == 0 && level > 0 )); then
		read -r cf < "$P/battery/charge_full" || cf=0
		read -r cn < "$P/battery/current_now" || cn=0
		[[ $cf =~ ^[1-9][0-9]*$ ]] || cf=0
		[[ $cn =~ ^-?[1-9][0-9]*$ ]] || cn=0
		(( cn < 0 )) && cn=$((-cn))
		(( cn < 500000 )) && cn=500000
		empty=$((cf * level * 36 / cn))
	fi
	if (( empty < 60 )) && [[ $level != 0 || $st != Discharging ]]; then empty=60; fi
	put secs_until_shutdown_request "$empty"
	put secs_until_battery_full "$full"
	put battery_percent "$level"
	put ac_status "$ac"
	put battery_status "$st"
}
trap 'exit 0' TERM INT
mkdir -p "$V"
while :; do
	publish
	sleep 5 &
	wait $!
done
EOF
chmod 755 /usr/local/sbin/q1-battery

cat > /etc/systemd/system/quest1-battery.service <<'EOF'
[Unit]
Description=Quest 1 battery state for Steam (/run/vpower)
After=upower.service
Wants=upower.service

[Service]
ExecStart=/usr/local/sbin/q1-battery
Restart=on-failure
RestartSec=5
Nice=10

[Install]
WantedBy=multi-user.target
EOF
install -Dm755 "$(dirname "$0")/q1-charge-poweroff.sh" /usr/local/sbin/q1-charge-poweroff
cat > /etc/systemd/system/quest1-charge-poweroff.service <<'EOF'
[Unit]
Description=Enter Quest charger mode directly on plugged-in shutdown
DefaultDependencies=no
After=shutdown.target umount.target final.target
Before=systemd-poweroff.service
RefuseManualStart=yes

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/q1-charge-poweroff stage
TimeoutStartSec=5s
StandardOutput=kmsg
StandardError=kmsg

[Install]
WantedBy=systemd-poweroff.service
EOF
systemctl enable quest1-charge-poweroff.service
# the power LED (src/q1led, built into /usr/local/sbin by tools/build-native.sh)
cat > /etc/systemd/system/quest1-led.service <<'EOF'
[Unit]
Description=Quest 1 power LED and its effects (q1-led, /etc/quest1/led.conf)

[Service]
ExecStart=/usr/local/sbin/q1-led daemon
Nice=5

[Install]
WantedBy=multi-user.target
EOF
systemctl daemon-reload
systemctl enable quest1-battery.service quest1-led.service
systemctl restart quest1-battery.service
