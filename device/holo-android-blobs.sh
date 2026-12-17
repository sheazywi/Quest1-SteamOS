#!/bin/sh
# Make Meta's Android blobs usable from native Holo (libhybris), without running Android.
# Everything is read-only or in RAM: system and modem (partitions or bundled images) are mounted ro, overrides in tmpfs.
# Installed as /usr/local/sbin/holo-android-blobs, run by holo-android-blobs.service.
set -e
part() { echo /dev/$(grep -l "PARTNAME=$1\$" /sys/class/block/sd*/uevent | head -1 | cut -d/ -f5); }
# Meta's files bundled in the SteamOS image (full install from the PC installer: no Android partitions left;
# installer/build_image.py takes them from Meta's OTA: system as a directory without what native Holo never uses,
# installer/meta-exclude.txt, and the modem image), else the headset's own partitions (dual boot)
M=/usr/lib/quest1/meta
# The slot the bootloader booted (it appends androidboot.slot_suffix to the command line, also for `fastboot boot`).
# It was hard-coded to _a, which is wrong on a headset whose live slot is b: QuestStack (the usual way to unlock a
# Quest 1) downgrades the *inactive* slot to v29 to run its exploit, then switches back to the original slot and
# leaves the v29 images on the other one. On such a headset system_a/modem_a are the old v29 build and Meta's
# tracking stack from build 49845030443200410 does not match them. Kept in /run for the other units.
SLOT=$(sed -n 's/.*androidboot\.slot_suffix=\(_[ab]\).*/\1/p' /proc/cmdline)
case "$SLOT" in _a | _b) ;; *) SLOT=_a ;; esac
echo "$SLOT" > /run/quest1-slot-suffix
src() { if [ -f "$M/$1.img" ]; then echo "-o loop $M/$1.img"; else echo "$(part ${1}${SLOT})"; fi; }

# /android = system of the booted slot (system-as-root); /system, /vendor, /apex like on Android
# /system too: a fresh image has none (the development image got it from device/enter.sh, so this went unseen)
mkdir -p /android /system /firmware /apex
if [ -d $M/system/system ]; then
	mountpoint -q /android || { mount --bind $M/system /android && mount -o remount,bind,ro /android; }
else
	mountpoint -q /android || mount -t ext4 -o ro,noload $(src system) /android
fi
mountpoint -q /system || mount --bind /android/system /system
# /vendor as on a Quest 1 (no vendor partition: a link into system): libhybris's library path and Android's
# linker config look there first. The development image got it from device/enter.sh, a fresh image has none.
[ -L /vendor ] || [ -e /vendor ] || ln -s /system/vendor /vendor
mountpoint -q /apex || mount -t tmpfs -o mode=755 tmpfs /apex
for a in /android/system/apex/*; do
	n=$(basename "$a"); n=${n%.release}
	mkdir -p "/apex/$n"; mountpoint -q "/apex/$n" || mount --bind "$a" "/apex/$n"
done

# /firmware = modem of the booted slot (NON-HLOS vfat: GPU zap shader, ADSP, venus, wlan...)
# Android's options (fstab.monterey): world-readable, the modem's tftp_server (uid vendor_rfs) reads wlanmdsp.mbn
mountpoint -q /firmware || mount -t vfat -o ro,shortname=lower,uid=1000,gid=1000,dmask=222,fmask=333 $(src modem) /firmware
mountpoint -q /system/vendor/firmware_mnt || mount --bind /firmware /system/vendor/firmware_mnt

# one directory for the kernel firmware loader (it takes a single path)
mkdir -p /run/fw
for f in /system/vendor/firmware/* /firmware/image/*; do ln -sf "$f" /run/fw/; done
echo -n /run/fw > /sys/module/firmware_class/parameters/path
echo 2 > /sys/class/firmware/timeout   # no ueventd to answer the user-helper fallback

# HAL selection normally comes from ro.hardware/ro.board.platform: point the defaults at the Qualcomm HALs
H=/system/vendor/lib64/hw
mkdir -p /run/hwov/up /run/hwov/work
mountpoint -q $H || mount -t overlay overlay -o lowerdir=$H,upperdir=/run/hwov/up,workdir=/run/hwov/work $H
ln -sf vulkan.msm8998.so $H/vulkan.default.so
ln -sf gralloc.msm8998.so $H/gralloc.default.so

# bionic system property area (single "pre-split" file). Written to a new file and renamed:
# running bionic processes keep their mapping of the old inode (rewriting it in place could
# SIGBUS them). persist.ovr.skipctrlfwupdate=1: Meta's tracking stack must never start a
# controller firmware update (docs/tracking-6dof.md).
python3 /usr/local/lib/holo/mkproparea.py /dev/__properties__.new \
	-s ro.hardware=monterey -s ro.boot.hardware=monterey -s ro.board.platform=msm8998 \
	-s hwservicemanager.ready=true -s service.sf.present_timestamp=0 \
	-s ro.boot.slot_suffix=$SLOT \
	-s persist.ovr.skipctrlfwupdate=1 \
	/android/system/build.prop /android/system/vendor/build.prop /android/system/etc/prop.default /android/default.prop
chmod 0644 /dev/__properties__.new
mv -f /dev/__properties__.new /dev/__properties__
