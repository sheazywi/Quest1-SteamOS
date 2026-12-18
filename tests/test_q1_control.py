"""q1-control (src/controller): the bundle the binary embeds, and the scripts it reads on the headset.

The PC controller carries no SSH library: it embeds tools/qsh.py, the device scripts beside it and
its own probes, unpacks them into a temporary folder at startup and runs them as subprocesses
(headset.rs). This test checks, off the headset, that every file the embed names exists and parses:
qsh.py compiles, every shell script passes sh -n. What only the headset can check is listed in
docs/controller.md (the SSH calls themselves, the wireless pairing and the actions).
"""
import os
import py_compile
import re
import shutil
import subprocess

import pytest

from conftest import ROOT

HEADSET_RS = os.path.join(ROOT, "src", "controller", "src", "headset.rs")


def embedded():
    """The files headset.rs embeds (include_str!), resolved relative to headset.rs."""
    with open(HEADSET_RS, encoding="utf-8") as f:
        text = f.read()
    found = re.findall(r'include_str!\("([^"]+)"\)', text)
    return [os.path.normpath(os.path.join(os.path.dirname(HEADSET_RS), m)) for m in found]


def test_every_embedded_file_exists():
    paths = embedded()
    assert paths, "headset.rs embeds no file"
    # the bundle must hold qsh.py and the device scripts beside it, or qsh.py's --enable-discovery
    # (parents[1]/device/q1-discovery.sh) and the USB rescue find nothing
    missing = [p for p in paths if not os.path.exists(p)]
    assert not missing, "headset.rs embeds a file that is not in the repository: %s" % missing


def test_qsh_compiles():
    path = os.path.join(ROOT, "tools", "qsh.py")
    py_compile.compile(path, doraise=True)


def test_shell_scripts_parse():
    sh = shutil.which("sh")
    if not sh:
        pytest.skip("no sh on this PC")
    scripts = [p for p in embedded() if p.endswith(".sh")]
    assert scripts, "headset.rs embeds no shell script"
    for path in scripts:
        r = subprocess.run([sh, "-n", path], capture_output=True, text=True, timeout=60)
        assert r.returncode == 0, "%s: %s" % (os.path.relpath(path, ROOT), r.stderr)