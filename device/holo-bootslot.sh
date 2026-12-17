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

# boot_a / boot_b's A/B bits from the GPT of their disk, read only. The flag byte is byte 6 of the entry's 8
# attribute bytes (entry offset 54, as qbootctl's AB_FLAG_OFFSET): bits 0-1 priority, 2 active, 3-5 retry count,
# 6 successful, 7 unbootable (Android's A/B convention, the Qualcomm bootloader's).
gptflags() {
	python3 - <<'PY'
import glob, os, struct
def uevent(p):
    d = {}
    try:
        for l in open(p):
            k, _, v = l.strip().partition("=")
            d[k] = v
    except OSError:
        pass
    return d
for name in ("boot_a", "boot_b"):
    dev = None
    for u in glob.glob("/sys/class/block/sd*/uevent"):
        e = uevent(u)
        if e.get("PARTNAME") == name:
            dev = os.path.basename(os.path.dirname(u)); break
    if not dev:
        print("%s: no such partition" % name); continue
    disk = os.path.basename(os.path.dirname(os.path.realpath("/sys/class/block/" + dev)))
    try:
        bs = int(open("/sys/block/%s/queue/logical_block_size" % disk).read())
        f = open("/dev/" + disk, "rb")
        f.seek(bs); h = f.read(92)
        if h[:8] != b"EFI PART":
            print("%s: no GPT on /dev/%s" % (name, disk)); continue
        lba, n, size = struct.unpack_from("<QII", h, 72)
        f.seek(lba * bs); tab = f.read(n * size)
    except OSError as x:
        print("%s: cannot read /dev/%s: %s" % (name, disk, x)); continue
    for i in range(n):
        ent = tab[i * size:(i + 1) * size]
        if ent[56:128].decode("utf-16le", "replace").rstrip("\0") == name:
            b = ent[54]
            print("%s: active=%d retries=%d successful=%d unbootable=%d priority=%d (/dev/%s, flag byte 0x%02x)"
                  % (name, b >> 2 & 1, b >> 3 & 7, b >> 6 & 1, b >> 7 & 1, b & 3, disk, b))
            break
    else:
        print("%s: not in the GPT of /dev/%s" % (name, disk))
PY
}

case "$1" in
install)
	install -Dm755 "$0" /usr/local/sbin/holo-bootslot
	cat > $U/quest1-boot-success.service <<'UNIT'
[Unit]
Description=Mark this A/B slot as booted successfully (full install only)
After=multi-user.target
# a failed mark (qbootctl could not write the GPT yet) is tried again, not left until the next boot
StartLimitIntervalSec=1h
StartLimitBurst=5

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/holo-bootslot mark
Restart=on-failure
RestartSec=60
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
	# read it back: a mark that did not stick (a GPT copy not written) must not pass as done
	if $Q -n "$s" 2>/dev/null | grep -q 'is marked successful'; then
		echo "holo-bootslot: slot $s marked successful"
	else
		echo "holo-bootslot: slot $s still not marked successful after qbootctl -m" >&2
		exit 1
	fi
	;;
status)
	echo "booted slot: $(slot)"
	full_install && echo "layout: full install" || echo "layout: development (dual boot)"
	# the bootloader's own bookkeeping, read straight from the GPT (read-only; no qbootctl needed). A slot that is
	# not successful loses one retry at each boot and is unbootable at 0: "retries=0 successful=0" is a headset
	# that falls back to the other slot (its system erased: the bootloader) at its next boot.
	gptflags
	[ -x $Q ] && $Q || echo "$Q missing (it comes with tools/build-native.sh's archive)"
	;;
*) echo "usage: $0 install|uninstall|mark|status" >&2; exit 2 ;;
esac
