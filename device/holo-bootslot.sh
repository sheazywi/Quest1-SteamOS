#!/bin/sh
# Mark the booted A/B slot successful, as Android's boot_control HAL does at each boot (update_verifier, then
# `bootctl mark-successful`). Only for a full install (the PC installer: SteamOS is the root on userdata).
#
# Why: `fastboot set_active` (the installer's last step) leaves the slot "not successful" with a retry count. The
# Qualcomm bootloader takes one retry off at each boot of a slot that is not successful, marks it unbootable at
# zero and falls back to the other slot. Nothing in native SteamOS ever marked the slot, so a flashed headset
# booted a few times and then fell back: to the other slot's Android (its system is erased: the bootloader, i.e.
# fastboot mode) or, on a QuestStack-unlocked headset, to the v29 firmware QuestStack left there.
#
# The mark is qbootctl (github.com/linux-msm/qbootctl, AOSP's Qualcomm bootctrl HAL for Linux, as postmarketOS
# runs it on Qualcomm A/B phones; built by tools/build-native.sh): `-m` sets the successful bit of boot_<slot>'s
# GPT attributes (both GPT copies of that LUN). It does not change the active slot or the UFS boot LUN.
# It runs 2 minutes after boot (a timer), once the system had time to show it boots for real, never on a
# development boot (`fastboot boot` of the dual-boot layout: nothing is written to the headset's partitions there,
# AGENTS.md section 2), and only when the slot is not already marked.
# Usage: holo-bootslot.sh install|uninstall|mark|status
set -e
Q=/usr/local/sbin/qbootctl
U=/etc/systemd/system

full_install() { # the root file system is the userdata partition itself (initrd/init, "full install")
	src=$(findmnt -no SOURCE / 2>/dev/null) || return 1
	[ -b "$src" ] || return 1
	grep -q '^PARTNAME=userdata$' "/sys/class/block/$(basename "$(readlink -f "$src")")/uevent" 2>/dev/null
}

slot() { sed -n 's/.*androidboot\.slot_suffix=_\([ab]\).*/\1/p' /proc/cmdline; }

case "$1" in
install)
	install -Dm755 "$0" /usr/local/sbin/holo-bootslot
	cat > $U/quest1-boot-success.service <<'UNIT'
[Unit]
Description=Mark this A/B slot as booted successfully (full install only)
After=multi-user.target

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/holo-bootslot mark
UNIT
	cat > $U/quest1-boot-success.timer <<'UNIT'
[Unit]
Description=Mark this A/B slot successful once the system has been up for 2 minutes

[Timer]
OnBootSec=2min
AccuracySec=10s

[Install]
WantedBy=timers.target
UNIT
	systemctl daemon-reload
	systemctl enable quest1-boot-success.timer
	;;
uninstall)
	systemctl disable --now quest1-boot-success.timer 2>/dev/null || true
	rm -f $U/quest1-boot-success.service $U/quest1-boot-success.timer /usr/local/sbin/holo-bootslot
	systemctl daemon-reload
	;;
mark)
	if ! full_install; then
		echo "holo-bootslot: not a full install (development boot): nothing to mark"
		exit 0
	fi
	s=$(slot)
	[ -n "$s" ] || { echo "holo-bootslot: no androidboot.slot_suffix on the command line" >&2; exit 1; }
	[ -x $Q ] || { echo "holo-bootslot: $Q missing (tools/build-native.sh)" >&2; exit 1; }
	if $Q -n "$s" 2>/dev/null | grep -q 'is marked successful'; then
		echo "holo-bootslot: slot $s already marked successful"
		exit 0
	fi
	$Q -m "$s"
	echo "holo-bootslot: slot $s marked successful"
	;;
status)
	echo "booted slot: $(slot)"
	full_install && echo "layout: full install" || echo "layout: development (dual boot)"
	[ -x $Q ] && $Q || echo "$Q missing"
	;;
*) echo "usage: $0 install|uninstall|mark|status" >&2; exit 2 ;;
esac
