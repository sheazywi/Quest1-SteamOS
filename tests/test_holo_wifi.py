"""device/holo-wifi.sh: both wait-online units off, so network-online does not gate boot.

2026-12-18: systemd-networkd-wait-online timed out at boot and after updates. systemd-networkd runs usb0
only (the static link to the PC, 192.168.77.1, no DHCP client, no gateway): a wireless boot leaves usb0
without carrier, so its wait-online never sees an online link and runs to its 120 s default timeout before
network-online.target, which steam.service waits for (After=). NetworkManager's wait-online was already
disabled (no 30 s stall when no Wi-Fi is around). The fix first disabled both in one statement, then (the
headset-verified one, #114) masks systemd-networkd's: mask cannot be re-enabled by a later unit, and a
flashed headset confirmed network-online.target and steam.service up at once, no stall at reboot. The
consumers wait for the Wi-Fi themselves (q1-fixed-name polls the address, q1-update has need_net) and Steam
starts offline.
What only the headset can check: which wait-online unit the Holo base enables, the timeout duration seen,
and usb0's wireless link state (networkctl).
"""
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

from conftest import ROOT

SOURCE = Path(ROOT) / "device" / "holo-wifi.sh"


def test_both_wait_online_units_off():
    """NetworkManager's wait-online disabled and systemd-networkd's masked: the mask cannot be re-enabled
    by a later unit (the headset-verified fix, #114)."""
    text = SOURCE.read_text(encoding="utf-8")
    assert re.search(r"^systemctl disable .*NetworkManager-wait-online\.service", text, re.MULTILINE), text
    assert re.search(r"^systemctl mask .*systemd-networkd-wait-online\.service", text, re.MULTILINE), text


def test_manager_split_unchanged():
    """The fix must not touch the manager split: NetworkManager enabled, wlan0 only, usb0 left to networkd."""
    text = SOURCE.read_text(encoding="utf-8")
    assert "systemctl enable NetworkManager.service" in text
    assert "unmanaged-devices=*,except:interface-name:wlan0" in text


def test_script_syntax():
    """The script keeps parsing (sh -n): it cannot run off the headset (pacman, /etc)."""
    sh = shutil.which("sh")
    if not sh or sys.platform == "win32":
        pytest.skip("no POSIX sh on this PC")
    r = subprocess.run([sh, "-n", str(SOURCE)], capture_output=True, text=True, timeout=30)
    assert r.returncode == 0, r.stderr