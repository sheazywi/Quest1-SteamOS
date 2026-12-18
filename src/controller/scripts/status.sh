# q1-control's one-shot headset status: key=value lines, read-only from /proc, /sys and the
# battery. The PC polls it over SSH every two seconds; nothing is written on the headset.
awk 'NR==1 { t = 0; for (i = 2; i <= 9; i++) t += $i; printf "cpu_total=%d\ncpu_idle=%d\n", t, $4 + $5 }' /proc/stat
awk '/^MemTotal:/ { t = $2 } /^MemAvailable:/ { a = $2 } END { printf "mem_total=%d\nmem_avail=%d\n", t, a }' /proc/meminfo
c=$(cat /sys/class/power_supply/battery/capacity 2>/dev/null) && printf 'battery=%s\n' "$c"
s=$(cat /sys/class/power_supply/battery/status 2>/dev/null)
case "$s" in
*Charging* | *Full*) printf 'charging=1\n' ;;
*) printf 'charging=0\n' ;;
esac
g=$(cat /sys/class/kgsl/kgsl-3d0/gpu_busy_percentage 2>/dev/null) && printf 'gpu=%s\n' "$g"
best=
for z in /sys/class/thermal/thermal_zone*/type; do
	case "$(cat "$z" 2>/dev/null)" in
	tsens_tz*)
		v=$(cat "${z%type}temp" 2>/dev/null)
		[ -n "$v" ] && { [ -z "$best" ] || [ "$v" -gt "$best" ]; } && best=$v
		;;
	esac
done
[ -n "$best" ] && printf 'soc=%s\n' "$best"
f=$(cat /sys/class/graphics/fb0/measured_fps 2>/dev/null) && printf 'fps=%s\n' "$f"
[ -e /tmp/quest1-panels-off ] && printf 'panels=off\n'
exit 0