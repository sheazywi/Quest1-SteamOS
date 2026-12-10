#!/bin/bash
# q1-update: update a flashed SteamOS install (the PC installer's full layout) to a newer version of this project,
# without reinstalling and without touching Steam's library, the user's data or any partition.
#
#   q1-update check                       installed version vs the latest one
#   q1-update run [options]               update, then reboot; the next boot checks the system and rolls back by
#                                         itself if it does not come up
#   q1-update rollback                    put the previous version back (then reboot)
#   q1-update status                      what is installed, the last update and its result
#   q1-update install                     install this script and its boot check (device/install-image.sh)
# Options of run:
#   --repo OWNER/NAME   GitHub repository (default: /etc/quest1-update.conf REPO=, else nicolas-riera/Quest1-SteamOS)
#   --ref REF           branch, tag or commit (default: REF= in the same file, else main)
#   --src DIR           a local copy of the repository instead of a download (offline: copied from the PC)
#   --native MODE       our binaries: auto (default: the prebuilt branch when it was built from the same commit,
#                       else built here), build, prebuilt, skip, or the path of a tools/build-native.sh archive
#   --no-reboot         do not reboot at the end (the update is then checked at the next boot)
#   --yes               do not ask before starting
#
# What an update does, as the PC installer's build does it (installer/build_image.py, steps setup, frame, native,
# ours), on the live system: Holo packages missing from device/packages.txt, device/native-setup.sh, our SteamVR
# edits (device/holo-steamvr.sh), our binaries (tools/build-native.sh's archive), device/install-image.sh, the
# repository in /usr/lib/quest1/repo. Units are only enabled, never started: the reboot starts the new version.
# Kept as they were: units the user disabled, the Steam setup already done, /etc/quest1-* choices (the scripts
# only write those when they are missing).
#
# Rollback: before anything changes, the trees an update writes (/etc, /usr/local, /opt/hybris, /opt/monado,
# /opt/quest1-steamvr, our files in /usr/lib/quest1, the SteamVR files we edit) are saved with the list of their
# files in /home/q1-update/backup. Rollback deletes what the update added there and restores the rest. A failed
# step rolls back at once; after the reboot, q1-update-verify.service waits for Monado, SteamVR and Steam (those
# enabled) and rolls back and reboots if they are not up within 5 minutes, or if the system did not get that far
# twice. Packages pacman added stay (they are only additions).
#
# Needs: a network for downloads (Wi-Fi), unless --src and --native FILE|skip are given. Building our binaries
# here takes a long time (Monado, the layer...): Steam and SteamVR are stopped while it runs (memory).
set -eEo pipefail
V=/var/lib/q1-update
H=/home/q1-update
B=$H/backup
CONF=/etc/quest1-update.conf
SELF=/usr/local/sbin/q1-update
TREES="etc usr/local opt/hybris opt/monado opt/quest1-steamvr usr/lib/quest1 usr/lib/quest1-native.json"
# what holo-steamvr.sh edits in Valve's SteamVR (it keeps .orig copies itself; these are its results)
STEAMVR_FILES="opt/steamvr/bin/linuxarm64/vrcompositor-launcher.sh opt/steamvr/bin/vrwebhelper/linuxarm64/vrwebhelper.sh
opt/steamvr/resources/safe_mode_driver_whitelist.json"
EXCLUDE="usr/lib/quest1/meta usr/lib/quest1/hands-v72"   # Meta's files: never written by an update, large
CHECK_UNITS="monado.service quest1-steamvr.service steam.service"

say() { echo "q1-update: $*"; }
die() { echo "q1-update: $*" >&2; exit 1; }
need_root() { [ "$(id -u)" = 0 ] || die "run as root"; }

full_install() { # the root file system is the userdata partition (the PC installer), not the development image
	local src; src=$(findmnt -no SOURCE / 2>/dev/null) || return 1
	[ -b "$src" ] && grep -q '^PARTNAME=userdata$' "/sys/class/block/$(basename "$(readlink -f "$src")")/uevent" 2>/dev/null
}

conf() { if [ -f $CONF ]; then sed -n "s/^$1=//p" $CONF | tail -1; fi; }  # always 0: set -e would end the script on an assignment
installed() { python3 -c 'import json; print(json.load(open("/usr/lib/quest1/version")).get("repo") or "unknown")' 2>/dev/null || echo unknown; }

latest() { # repo ref -> commit sha
	curl -fsSL --retry 3 -H 'Accept: application/vnd.github.sha' "https://api.github.com/repos/$1/commits/$2"
}

# The update downloads packages (holo-wifi.sh and others call pacman): wait for the Wi-Fi, and bring NetworkManager back
# when it is down. The 2026-12-10 run 4 lost the Wi-Fi in the middle of install-image.sh and rolled back.
need_net() { # [seconds]
	local i n=${1:-90}
	for i in $(seq 1 "$n"); do
		curl -fsS -m 4 -o /dev/null https://api.github.com && return 0
		[ "$i" = 5 ] && systemctl is-active --quiet NetworkManager || systemctl start NetworkManager 2>/dev/null || true
		sleep 1
	done
	return 1
}

stop_stack() {
	say "stopping SteamVR, Steam and Monado"
	command -v quest1-frame >/dev/null && quest1-frame stop || true
	systemctl stop steam.service monado.service 2>/dev/null || true
	sleep 2
}

# --- backup and rollback -----------------------------------------------------------------------------------
backup() {
	rm -rf $B.new; mkdir -p $B.new
	local t list=$B.new/files ex=()
	for t in $EXCLUDE; do ex+=(-path "./$t" -prune -o); done
	: > "$list"
	cd /
	for t in $TREES; do [ -e "$t" ] && find "./$t" "${ex[@]}" -print >> "$list"; done
	for t in $STEAMVR_FILES; do [ -e "$t" ] && echo "./$t" >> "$list"; done
	# directories are listed for the rollback's "what was added" and not archived themselves (their files are)
	grep -v -x -F -f <(for t in $TREES; do [ -d "$t" ] && find "./$t" "${ex[@]}" -type d -print; done) "$list" \
		| tar -cpf - --numeric-owner --no-recursion -T - | zstd -3 -T0 -q -o $B.new/files.tar.zst
	systemctl list-unit-files --no-legend --state=disabled,masked 2>/dev/null | awk '{ print $1, $2 }' > $B.new/units
	[ -f /usr/lib/quest1/version ] && cp /usr/lib/quest1/version $B.new/version
	rm -rf $B; mv $B.new $B
	say "backup: $(du -sh $B | cut -f1) in $B"
}

rollback() {
	[ -f $B/files.tar.zst ] || die "no backup in $B"
	say "rolling back to $(python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get("repo"))' $B/version 2>/dev/null || echo 'the previous version')"
	local t ex=()
	for t in $EXCLUDE; do ex+=(-path "./$t" -prune -o); done
	cd /
	# files the update added: removed (directories last, only when empty)
	for t in $TREES; do [ -e "$t" ] && find "./$t" "${ex[@]}" -print; done | grep -v -x -F -f $B/files | sort -r |
		while IFS= read -r f; do if [ -d "$f" ] && [ ! -L "$f" ]; then rmdir "$f" 2>/dev/null || true; else rm -f "$f"; fi; done
	zstd -dc $B/files.tar.zst | tar -C / -xp --numeric-owner
	ldconfig
	systemctl daemon-reload 2>/dev/null || true
	systemctl is-active --quiet NetworkManager || systemctl start NetworkManager 2>/dev/null || true
	echo "rolled-back $(date -Is)" >> $V/history
}

# --- the update ------------------------------------------------------------------------------------------------
shim() { # systemctl that only enables (like install-image.sh in a chroot): the reboot starts the new version
	mkdir -p /run/q1-update-shim
	cat > /run/q1-update-shim/systemctl <<'EOF'
#!/bin/sh
case "$1" in
daemon-reload | daemon-reexec | start | stop | restart | reload | try-restart | reload-or-restart | kill) exit 0 ;;
is-active) exit 1 ;;
esac
args=
for a; do [ "$a" = --now ] || args="$args $a"; done
exec /usr/bin/systemctl $args
EOF
	chmod 755 /run/q1-update-shim/systemctl
	export PATH=/run/q1-update-shim:$PATH
}

get_native() { # mode src commit -> path of the archive ("" for skip)
	local mode=$1 src=$2 commit=$3 out=$H/native-arm64.tar.zst
	case "$mode" in
	skip) echo ""; return ;;
	auto | prebuilt)
		local base="https://raw.githubusercontent.com/$REPO/prebuilt/" man pc sum
		if man=$(curl -fsSL --retry 3 "${base}manifest.json" 2>/dev/null); then
			pc=$(echo "$man" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("commit",""))')
			sum=$(echo "$man" | python3 -c 'import json,sys; print(json.load(sys.stdin)["files"]["native-arm64.tar.zst"]["sha256"])' 2>/dev/null || true)
			if [ -n "$sum" ] && { [ "$mode" = prebuilt ] || [ "$pc" = "$commit" ]; }; then
				say "binaries: the prebuilt branch (built from ${pc:0:12})" >&2
				curl -fL --retry 3 -o $out.part "${base}native-arm64.tar.zst" >&2
				echo "$sum  $out.part" | sha256sum -c --quiet >&2 || die "prebuilt archive: wrong sha256"
				mv $out.part $out; echo $out; return
			fi
			[ "$mode" = prebuilt ] && die "the prebuilt branch has no native archive"
			say "binaries: the prebuilt branch is from ${pc:0:12}, not ${commit:0:12}: building them here" >&2
		else
			[ "$mode" = prebuilt ] && die "no prebuilt branch in $REPO"
		fi ;&
	build)
		say "binaries: building them (tools/build-native.sh; this takes a while)" >&2
		W=$H/build bash "$src/tools/build-native.sh" "$src" $out >&2 || die "tools/build-native.sh failed"
		echo $out ;;
	*)
		[ -f "$mode" ] || die "no archive $mode"
		echo "$(readlink -f "$mode")" ;;
	esac
}

run_update() {
	local src="" native=auto reboot=1 yes=""
	REPO=$(conf REPO); REPO=${REPO:-nicolas-riera/Quest1-SteamOS}
	REF=$(conf REF); REF=${REF:-main}
	while [ $# -gt 0 ]; do
		case "$1" in
		--repo) REPO=$2; shift ;;
		--ref) REF=$2; shift ;;
		--src) src=$(readlink -f "$2"); shift ;;
		--native) native=$2; shift ;;
		--no-reboot) reboot="" ;;
		--yes | -y) yes=1 ;;
		*) die "unknown option $1 (q1-update help)" ;;
		esac
		shift
	done
	full_install || die "this is not a flashed install (the development image is updated from the repository by hand)"
	[ -e /run/q1-user-testing ] && die "someone is wearing the headset (/run/q1-user-testing)"
	[ -f $V/pending ] && die "the last update was not checked yet: reboot first (or q1-update rollback)"
	mkdir -p $V $H

	local commit dl=""
	if [ -n "$src" ]; then
		[ -f "$src/device/install-image.sh" ] || die "$src is not a copy of this repository"
		commit=$(git -c safe.directory='*' -C "$src" rev-parse HEAD 2>/dev/null || echo "local-$(date +%Y%m%d%H%M)")
	else
		commit=$(latest "$REPO" "$REF") || die "cannot reach GitHub for $REPO $REF (Wi-Fi?)"
	fi
	say "installed: $(installed)"
	say "new:       $commit ($REPO $REF${src:+, from $src})"
	if [ "$commit" = "$(installed)" ] && [ -z "$yes" ]; then
		read -r -p "Already up to date. Update anyway? [y/N] " a; case "$a" in [yY]*) ;; *) exit 0 ;; esac
	fi
	# room: the backup, the download, a build
	local free; free=$(df -Pk /home | awk 'NR == 2 { print $4 }')
	[ "$free" -gt $((8 << 20)) ] || die "less than 8 GB free on /home"
	if [ -z "$yes" ]; then
		read -r -p "Steam and SteamVR stop now, and the headset restarts at the end. Go on? [y/N] " a
		case "$a" in [yY]*) ;; *) exit 0 ;; esac
	fi

	if [ -z "$src" ]; then
		say "downloading $REPO at ${commit:0:12}"
		rm -rf $H/src; mkdir -p $H/src
		curl -fsSL --retry 3 "https://codeload.github.com/$REPO/tar.gz/$commit" | tar -xz -C $H/src --strip-components=1 \
			|| die "download failed"
		src=$H/src; dl=1
	fi
	# packages first: an addition that needs the network, before anything of ours changes
	need_net 60 || die "no network (the update downloads packages): connect the Wi-Fi first (nothing was changed)"
	local pkgs; pkgs=$(sed 's/#.*//' "$src/device/packages.txt" | tr -s ' \n' ' ')
	local missing; missing=$(pacman -T $pkgs 2>/dev/null || true)
	if [ -n "$missing" ]; then
		say "Holo packages to add: $missing"
		pacman -Sy --needed --noconfirm $missing || die "pacman failed (nothing of ours was changed)"
	fi

	stop_stack
	backup
	trap 'echo; say "a step failed: rolling back"; rollback; say "rolled back: reboot to be safe (systemctl reboot)"; exit 1' ERR
	local arc; arc=$(get_native "$native" "$src" "$commit")
	local oobe=""; [ -e /etc/steamos-oobe-image ] && oobe=1
	shim
	say "base setup (device/native-setup.sh)"
	QUEST1_LAYOUT=full bash "$src/device/native-setup.sh"
	if [ -x /opt/steamvr/bin/linuxarm64/vrserver ]; then
		say "SteamVR edits (device/holo-steamvr.sh)"
		sh "$src/device/holo-steamvr.sh" install /opt/steamvr
	fi
	if [ -n "$arc" ]; then
		say "our binaries ($(basename "$arc"))"
		zstd -dc "$arc" | tar -C / -xp --numeric-owner --no-overwrite-dir
		ldconfig
	fi
	say "our units and settings (device/install-image.sh)"
	need_net 90 || die "the network is gone"
	rm -rf /root/q1src; mkdir -p /root/q1src
	cp -a "$src/device" "$src/tools" /root/q1src/
	# the install scripts also read ../src/<area>/ (holo-qam.sh: q1qam, holo-steamvr.sh: steamvr-quest1's render model
	# script...): the update's first runs stopped at "cannot stat /root/q1src/device/../src/..." (2026-12-10)
	cp -a "$src/src" /root/q1src/
	sh -e /root/q1src/device/install-image.sh
	rm -rf /root/q1src
	# the Steam setup is not shown again, and units the user turned off stay off
	[ -z "$oobe" ] && rm -f /etc/steamos-oobe-image
	while read -r u st; do
		[ "$st" = disabled ] && [ "$(/usr/bin/systemctl is-enabled "$u" 2>/dev/null)" = enabled ] && /usr/bin/systemctl disable "$u" 2>/dev/null || true
	done < $B/units
	say "the repository in /usr/lib/quest1/repo"
	rm -rf /usr/lib/quest1/repo.new; mkdir -p /usr/lib/quest1/repo.new
	(cd "$src" && tar -cf - --exclude=.git .) | tar -C /usr/lib/quest1/repo.new -xf -
	rm -rf /usr/lib/quest1/repo; mv /usr/lib/quest1/repo.new /usr/lib/quest1/repo
	printf '{"repo": "%s", "built": "%s", "updated_from": "%s"}\n' "$commit" "$(date +%Y-%m-%dT%H:%M:%S)" \
		"$(python3 -c 'import json; print(json.load(open("'$B'/version")).get("repo"))' 2>/dev/null || echo unknown)" \
		> /usr/lib/quest1/version
	# this script itself, from the new version when it has one
	if [ -f "$src/device/q1-update.sh" ]; then bash "$src/device/q1-update.sh" install; else install_self; fi
	trap - ERR
	echo 0 > $V/pending
	echo "updated $(date -Is) $commit" >> $V/history
	[ -n "$dl" ] && rm -rf $H/src
	rm -f $H/native-arm64.tar.zst
	sync
	if [ -n "$reboot" ]; then
		say "done: restarting into the new version (it is checked after the reboot)"
		systemctl reboot
	else
		say "done: reboot to start the new version (it is checked after the reboot)"
	fi
}

# --- the check after the reboot --------------------------------------------------------------------------------
verify() {
	[ -f $V/pending ] || exit 0
	local n; n=$(($(cat $V/pending 2>/dev/null || echo 0) + 1))
	echo $n > $V/pending; sync
	if [ $n -gt 2 ]; then # two boots without getting to the end of this check
		say "the new version did not boot far enough twice: rolling back"
		rm -f $V/pending; rollback; sync; systemctl reboot; exit 0
	fi
	local units="" u
	for u in $CHECK_UNITS; do [ "$(systemctl is-enabled "$u" 2>/dev/null)" = enabled ] && units="$units $u"; done
	local end=$(($(date +%s) + 300)) bad
	while :; do
		bad=""
		for u in $units; do systemctl is-active -q "$u" || bad="$bad $u"; done
		[ -z "$bad" ] && break
		[ "$(date +%s)" -ge $end ] && break
		sleep 10
	done
	if [ -z "$bad" ]; then
		say "the new version is up ($units ): update kept"
		rm -f $V/pending; echo "verified $(date -Is)" >> $V/history
		exit 0
	fi
	say "not up after 5 minutes:$bad: rolling back"
	for u in $bad; do journalctl -b -u "$u" -n 30 --no-pager > "$V/failed-${u%.service}.log" 2>&1 || true; done
	rm -f $V/pending; rollback; sync
	systemctl reboot
}

install_self() {
	install -Dm755 "$0" $SELF
	cat > /etc/systemd/system/q1-update-verify.service <<'EOF'
[Unit]
Description=Check the system after a q1-update, roll back if it does not come up
After=multi-user.target
ConditionPathExists=/var/lib/q1-update/pending

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/q1-update verify
TimeoutStartSec=10min

[Install]
WantedBy=multi-user.target
EOF
	systemctl daemon-reload 2>/dev/null || true
	systemctl enable q1-update-verify.service
}

case "$1" in
check)
	REPO=$(conf REPO); REPO=${REPO:-nicolas-riera/Quest1-SteamOS}; REF=$(conf REF); REF=${REF:-main}
	i=$(installed); l=$(latest "$REPO" "$REF") || die "cannot reach GitHub (Wi-Fi?)"
	echo "installed: $i"; echo "latest:    $l ($REPO $REF)"
	[ "$i" = "$l" ] && echo "up to date" || echo "an update is available: q1-update run" ;;
run) need_root; shift; run_update "$@" ;;
rollback) need_root; rm -f $V/pending; stop_stack; rollback; say "done: reboot now (systemctl reboot)" ;;
verify) need_root; verify ;;
status)
	echo "installed: $(installed)"
	if [ -f $V/pending ]; then echo "an update is waiting for its check (boot $(cat $V/pending))"; fi
	if [ -f $B/version ]; then echo "backup:    $(python3 -c 'import json,sys; print(json.load(open(sys.argv[1])).get("repo"))' $B/version 2>/dev/null)"; fi
	if [ -f $V/history ]; then echo "history:"; tail -5 $V/history; fi ;;
install) need_root; install_self ;;
*) sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac
