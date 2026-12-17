#!/bin/sh
# Bring a running SteamOS install's own binaries (tools/build-native.sh's archive) up to date, without reinstalling.
# Run as root on the headset:   sh update-native.sh native-arm64.tar.zst            (rollback: --rollback)
#
# Why: the installer unpacks the archive of the `prebuilt` branch, which is pushed by hand and lags behind main
# (2026-12-10: 148 commits to src/ behind; the device scripts in the same image are current). The image then runs
# today's units over last month's binaries: none of the later fixes of the Vulkan layer, Monado, the driver, the
# stream shim, memguard or memtrim (e.g. the room view during a stream 47-52 -> 69-72 fps, Steam's VR page
# 9-11 -> 18-20 fps, ~250 MB given back by Steam's UI renderer), and units whose binary is missing fail.
# Build a fresh archive from main first: tools/build-native.sh, on this headset (fastest; stop Steam and SteamVR
# first, W= on /home) or in WSL 2 in a Holo aarch64 chroot (AGENTS.md section 5).
#
# What it does: stops what loads these binaries (SteamVR, Steam, Monado, q1apps...), keeps a copy of every file the
# archive replaces (/home/q1-native-backup), unpacks the archive over /, runs ldconfig and asks for a reboot.
# Writes only files of the root file system, never a partition.
set -e
B=/home/q1-native-backup
[ "$(id -u)" = 0 ] || { echo "run as root" >&2; exit 1; }
[ -e /run/q1-user-testing ] && { echo "someone is wearing the headset (/run/q1-user-testing): try later" >&2; exit 1; }

stop_stack() {
	command -v quest1-frame >/dev/null && quest1-frame stop || true
	systemctl stop steam.service monado.service 2>/dev/null || true
	sleep 2
}

if [ "$1" = --rollback ]; then
	last=$(ls -1t $B/*.tar.zst 2>/dev/null | head -1)
	[ -n "$last" ] || { echo "no backup in $B" >&2; exit 1; }
	stop_stack
	zstd -dc "$last" | tar -C / -xp --numeric-owner --no-overwrite-dir
	[ -f "${last%.tar.zst}.new-files" ] && xargs -r -d '\n' rm -f < "${last%.tar.zst}.new-files"
	ldconfig
	echo "restored $last: reboot now (systemctl reboot)"
	exit 0
fi

A=$1
[ -f "$A" ] || { echo "usage: $0 native-arm64.tar.zst | --rollback" >&2; exit 2; }
zstd -t -q "$A" || { echo "$A is damaged" >&2; exit 1; }
list=$(mktemp)
zstd -dc "$A" | tar -t | sed -n 's|^\./||; /[^/]$/p' > "$list"
grep -q '^usr/lib/quest1-native.json$' "$list" || { echo "$A is not a tools/build-native.sh archive" >&2; exit 1; }

# room: the archive unpacked, plus the backup of what it replaces
need=$(( $(zstd -dc "$A" | wc -c) * 2 / 1024 ))
free=$(df -Pk / | awk 'NR == 2 { print $4 }')
[ "$free" -gt "$need" ] || { echo "not enough room on / (${free} KiB free, ${need} KiB needed)" >&2; exit 1; }

echo "== stopping SteamVR, Steam and Monado"
stop_stack

echo "== keeping a copy of the files it replaces in $B"
mkdir -p $B
stamp=$(date +%Y%m%d-%H%M%S)
old=$(mktemp); new=$B/$stamp.new-files; : > "$new"
while IFS= read -r f; do
	if [ -e "/$f" ] || [ -L "/$f" ]; then echo "$f" >> "$old"; else echo "/$f" >> "$new"; fi
done < "$list"
tar -C / -cpf - --numeric-owner -T "$old" | zstd -3 -T0 -q -o $B/$stamp.tar.zst
ls -1t $B/*.tar.zst | tail -n +4 | while read -r x; do rm -f "$x" "${x%.tar.zst}.new-files"; done  # keep 3
[ -f /usr/lib/quest1-native.json ] && echo "before: $(cat /usr/lib/quest1-native.json | tr -d '\n')"

echo "== unpacking"
zstd -dc "$A" | tar -C / -xp --numeric-owner --no-overwrite-dir
ldconfig
rm -f "$list" "$old"
echo "after:  $(tr -d '\n' < /usr/lib/quest1-native.json)"
echo "done: reboot now (systemctl reboot). To undo: sh $0 --rollback"
