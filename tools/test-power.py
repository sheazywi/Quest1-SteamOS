#!/usr/bin/env python3
"""Linux tests for the installed power helpers using temporary files and simulated events."""
from pathlib import Path
import os
import subprocess
import tempfile
from unittest.mock import Mock, patch

device = Path(__file__).resolve().parents[1] / "device"


def helper(area, name):
    source = (device / f"holo-{area}.sh").read_text()
    return source.split(f"cat > /usr/local/sbin/{name} <<", 1)[1].split("\n", 1)[1].split("\nEOF", 1)[0]


def shell(code):
    subprocess.run(["bash", "-c", code], cwd=root, check=True, timeout=8)


def battery():
    code = helper("battery", "q1-battery").split("trap 'exit")[0]
    shell(code + r"""
set -u
P=$PWD/sys V=$PWD/values
mkdir -p "$P/battery" "$P/usb" "$V"
busctl() { echo "x $estimate"; }
echo 0 > sys/usb/online
echo 3000000 > sys/battery/charge_full
echo -1000000 > sys/battery/current_now
echo Discharging > sys/battery/status
echo 50 > sys/battery/capacity
estimate=1234
publish
[[ $(<values/secs_until_shutdown_request) == 1234 ]] || exit 1
estimate=unavailable
publish
[[ $(<values/secs_until_shutdown_request) == 5400 ]] || exit 2
echo bad > sys/battery/capacity
publish && exit 3
[[ $(<values/battery_percent) == 50 ]] || exit 4
echo 0 > sys/battery/capacity
echo 1 > sys/usb/online
publish
[[ $(<values/secs_until_shutdown_request) == 60 ]] || exit 5
echo 0 > sys/usb/online
publish
[[ $(<values/secs_until_shutdown_request) == 0 ]] || exit 6
echo Charging > sys/battery/status
echo 1 > sys/usb/online
estimate=456
publish
[[ $(<values/secs_until_battery_full) == 456 && $(<values/secs_until_shutdown_request) == 60 ]]
""")


def wifi():
    code = helper("wifi", "q1-wifipower")
    code = code.replace("/sys/class/net", "$PWD/net").replace("/dev/shm/", "$PWD/")
    shell(r"""
mkdir -p net/wlan0/statistics
echo 0 > net/wlan0/statistics/rx_bytes
echo 0 > net/wlan0/statistics/tx_bytes
iw() { echo "$step $5" >> events; }
step=0
sleep() {
    step=$((step+1))
    case $step in
        1|31) printf '%04d' "$step" > "$P" ;;
        92) echo 2000000 > "$S/tx_bytes" ;;
        153) exit 0 ;;
    esac
}
""" + code)
    assert (root / "events").read_text().splitlines() == [
        "0 on", "1 off", "61 off", "91 on", "92 off", "152 on"
    ]


def buttons():
    ns = {"__name__": "test"}
    exec(helper("frame-mode", "quest1-powerbutton"), ns)
    ns.update(STANDBY=str(root / "flag"), devices=lambda: ["button"])
    for seconds, standby, expected in [(0.2, False, "short"), (2, False, "long"), (0.2, True, None)]:
        if standby:
            (root / "flag-wake").write_text("9.9")
        ns["steam"] = Mock()
        ns["time"] = Mock()
        ns["time"].monotonic.side_effect = [10, 10, 10 + seconds]
        ns["select"] = Mock()
        ns["select"].select.side_effect = [([1], [], [])] + (
            [([], [], [])] if seconds > 1 else []) + [([1], [], []), ([1], [], [])]
        events = [ns["EVENT"].pack(0, 0, 1, 116, value) for value in (1, 0)]
        with patch.object(os, "open", return_value=1), patch.object(os, "read", side_effect=events + [b""]):
            ns["main"]()
        assert ns["select"].select.call_args_list[0].args[-1] is None
        if expected:
            ns["steam"].assert_called_once_with(f"steam://{expected}powerpress")
        else:
            ns["steam"].assert_not_called()


def standby():
    ns = {"__name__": "test"}
    exec(helper("frame-mode", "quest1-standby"), ns)
    ns.update(FLAG=str(root / "flag"), devices=lambda: [], tracking=Mock())
    assert ns["main"]() == 1
    ns["tracking"].assert_not_called()
    ns.update(devices=lambda: ["button"], power_pressed=lambda *args: True, deep_sleep=lambda: False)
    with patch.object(os, "open", return_value=1):
        assert ns["main"]() == 0
    assert [c.args[0] for c in ns["tracking"].call_args_list] == ["SIGUSR2", "SIGUSR1"]
    assert not (root / "flag").exists()


for test in (battery, wifi, buttons, standby):
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        test()
        print("PASS", test.__name__)
