#!/bin/sh
# Run as a transient unit under q1restart.sh. Never stop SteamVR for a panel update.
set -eu
cd "$1"
target=/usr/local/lib/q1-panel
backup=$target.orbit-previous
unit=quest1-home.service
safe() {
    test -e /tmp/quest1-unworn && test ! -e /run/q1-user-testing && test ! -e /run/q1-quiet &&
        ! pidof vrlink >/dev/null && test "$(cat /sys/class/power_supply/battery/capacity)" -ge 30 &&
        awk '/MemAvailable:/{exit ($2 < 700000)}' /proc/meminfo
}
safe || exit 2
systemctl is-active --quiet "$unit"
if [ "$2" = restore ]; then
    cp "$backup" ./candidate
else
    sha256sum -c checksums
    sed -i 's|"../../monado/src/xrt/compositor/main/quest1_refresh.h"|"quest1_refresh.h"|' bridge.cpp
    timeout 100 g++ -std=c++17 -O2 -s -Wl,--gc-sections \
        -I/opt/steamvr/tools/hellovr_vulkan_linux/src/openvr/headers \
        bridge.cpp libq1_panel.a -L/opt/steamvr/bin/linuxarm64 -Wl,-rpath,/opt/steamvr/bin/linuxarm64 \
        -l:libopenvr_api.so -lvulkan -l:libcairo.so.2 -l:libfreetype.so.6 -l:libturbojpeg.so.0 -lpthread -ldl -lm -o candidate
fi
safe || exit 2
if [ "$2" != restore ]; then sh ./orbit-access.sh; fi
cp -p "$target" "$backup.new"
mv -f "$backup.new" "$backup"
install -m755 candidate "$target.new"
rollback() {
    trap - EXIT
    install -m755 "$backup" "$target.new" && mv -f "$target.new" "$target"
    systemctl reset-failed "$unit" || :
    systemctl restart "$unit"
    echo "Restored previous panel"
}
trap rollback EXIT
mv -f "$target.new" "$target"
systemctl restart "$unit"
sleep 3
pid=$(pidof -s q1-panel)
sleep 5
systemctl is-active --quiet "$unit"
test "$pid" = "$(pidof -s q1-panel)"
if [ "$2" != restore ]; then test -S /run/user/1000/orbit-view.sock; fi
trap - EXIT
echo "Panel verified"
