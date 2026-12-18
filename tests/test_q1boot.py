"""q1boot: the native ARM64 bootloader that runs before Linux.

Boot policy: every boot currently takes the fast path and hands straight to the kernel
without touching MMIO. The menu policy and its drawing/key code are present for the host
tests and future hardware work, but the menu is not called until the pm8998 key reads are
validated on the headset (a speculative SPMI read on the fast path hung it at the Meta logo,
2026-12-18).

The policy and the Image handoff live in the crate's pure Rust code and are covered by its own
suite (src/q1boot/tests/handoff.rs). This host-side test builds the crate and runs that suite,
so a regression in the loader fails here before it ever reaches the headset. Nothing here needs
the device, adb or fastboot.
"""
import os
import shutil
import subprocess

import pytest

from conftest import ROOT

Q1BOOT = os.path.join(ROOT, "src", "q1boot")


def exe(name):
    found = shutil.which(name)
    if not found:
        pytest.skip("no %s on this machine" % name)
    return found


def test_menu_policy_wired_into_the_loader():
    """The fast path and the menu are both present and connected in the bare-metal entry."""
    boot = open(os.path.join(Q1BOOT, "src", "boot.rs"), encoding="utf-8").read()
    menu = open(os.path.join(Q1BOOT, "src", "menu.rs"), encoding="utf-8").read()
    lib = open(os.path.join(Q1BOOT, "src", "lib.rs"), encoding="utf-8").read()
    # menu module is part of the shipped crate
    assert "pub mod menu;" in lib
    # the menu code stays in the loader for the host tests and future hardware work
    assert "run_menu" in boot
    # the ten-second auto-start and the two navigation/commit keys are defined
    assert "MENU_TIMEOUT_TICKS" in menu and "move_selection" in menu
    assert "vol_up" in menu and "vol_down" in menu and "power" in menu
    # regression (2026-12-18): the fast path must not touch buttons or PMIC MMIO;
    # an earlier SPMI read on it hung the headset at the Meta logo.
    select = boot.split("fn select", 1)[1].split("fn run_menu", 1)[0]
    assert "hw::" not in select
    assert "spmi_read" not in boot.lower() and "spmi_keys" not in boot.lower()
    # the corrected msm8998 TLMM block layout: WEST + 0x1000*GPIO + 0x4
    assert "0x100000 + 0x1000 * 6 + 0x4" in boot


def test_loader_builds_and_the_handoff_suite_passes(tmp_path):
    """Build the flat ARM64 loader and run the crate's own tests (placement, handoff, menu)."""
    cargo = exe("cargo")
    build = subprocess.run(
        [shutil.which("sh") or "/bin/sh", os.path.join(Q1BOOT, "build.sh"), str(tmp_path)],
        capture_output=True, text=True, timeout=600,
    )
    assert build.returncode == 0, build.stdout + build.stderr
    bin_path = tmp_path / "q1boot.bin"
    assert bin_path.exists(), "build.sh produced no q1boot.bin"
    # the flat loader must carry the Q1BOOT tag the packer looks for
    blob = bin_path.read_bytes()
    assert b"Q1BOOT\x01\x00" in blob, "the loader binary is missing the Q1BOOT tag"

    test = subprocess.run(
        [cargo, "test", "--test", "handoff"], cwd=Q1BOOT,
        capture_output=True, text=True, timeout=600,
    )
    assert test.returncode == 0, test.stdout + test.stderr
    assert "test result: ok" in test.stdout