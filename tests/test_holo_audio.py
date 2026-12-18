"""holo-audio start (device/holo-audio.sh), with its ALSA and systemd commands replaced by stubs that log their calls.

quest1-standby runs `holo-audio start` again after each kernel suspend (the codec's mixer is reset). That call must
not restart PipeWire: Steam's web helper never reconnects its audio, and Steam stayed silent after the first real
suspend (2026-12-16). Only the call that makes the card (at boot) restarts PipeWire.
"""
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

from conftest import ROOT

SOURCE = Path(ROOT) / "device" / "holo-audio.sh"


def function(text, name):
    """The shell function `name() { ... }`, up to its closing brace at the start of a line."""
    return name + "() {" + text.split(f"\n{name}() {{", 1)[1].split("\n}\n", 1)[0] + "\n}\n"


def run_start(tmp_path):
    bash = shutil.which("bash")
    if not bash or sys.platform == "win32":  # Windows' bash may be WSL's, which sees other paths
        pytest.skip("no POSIX bash on this PC")
    text = SOURCE.read_text(encoding="utf-8")
    log = tmp_path / "calls"
    script = f"""
L={tmp_path}/run UCMDIR={tmp_path}/ucm
log() {{ echo "$*" >> {log}; }}
card_index() {{ echo 0; }}  # the card exists: the call after a resume
amixer() {{ log amixer "$@"; }}
alsaucm() {{ log alsaucm "$@"; }}
systemctl() {{ log systemctl "$@"; }}
pgrep() {{ :; }}
chrt() {{ :; }}
{function(text, "output")}
{function(text, "start")}
start
"""
    r = subprocess.run([bash, "-c", script], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=30)
    assert r.returncode == 0, r.stderr
    return log.read_text().splitlines()


def test_start_again_keeps_pipewire(tmp_path):
    calls = run_start(tmp_path)
    assert any(c.startswith("amixer") for c in calls)  # the mixer is set up again
    assert any(c.startswith("alsaucm") for c in calls)
    assert not [c for c in calls if "restart" in c], calls


def run_denoise(tmp_path, source=None):
    """install_denoise (device/holo-audio.sh) with its paths redirected into tmp_path. The
    quest1_denoise.so exists; `source` seeds a WirePlumber default-nodes file remembering that source
    (None leaves the file absent, as when WirePlumber is not running). Returns the run."""
    bash = shutil.which("bash")
    if not bash or sys.platform == "win32":  # Windows' bash may be WSL's, which sees other paths
        pytest.skip("no POSIX bash on this PC")
    text = SOURCE.read_text(encoding="utf-8")
    fn = function(text, "install_denoise")
    fn = fn.replace("/usr/local/lib/ladspa", f"{tmp_path}/ladspa")
    fn = fn.replace("/etc/pipewire", f"{tmp_path}/etc-pipewire")
    fn = fn.replace("/home/steamos/.local/state", f"{tmp_path}/state")
    wp = f"{tmp_path}/state/wireplumber"
    seed = (f"echo 'default.configured.audio.source={source}' > {wp}/default-nodes"
            if source else "")
    script = f"""
set -e
DNSRC=
{fn}
mkdir -p {tmp_path}/ladspa {tmp_path}/etc-pipewire/pipewire.conf.d {wp}
touch {tmp_path}/ladspa/quest1_denoise.so
{seed}
install_denoise
echo reached-end
"""
    return subprocess.run([bash, "-c", script], stdin=subprocess.DEVNULL,
                          capture_output=True, text=True, timeout=30)


def test_denoise_missing_default_nodes_does_not_abort(tmp_path):
    # WirePlumber rewrites default-nodes while it runs and leaves it absent when it is stopped (an image
    # build, or the update with the stack down). install_denoise's trailing loop is the function's last
    # command: it must leave status 0 when the file is missing, or the bare call under set -e aborts the
    # whole install (2026-12-17, the update to main rolled back here).
    r = run_denoise(tmp_path)
    assert r.returncode == 0, r.stderr
    assert "reached-end" in r.stdout


def test_denoise_rewrites_the_remembered_source(tmp_path):
    # With the file present the remembered source is still pointed at the denoised one.
    r = run_denoise(tmp_path, source="quest1-mic-aec")
    assert r.returncode == 0, r.stderr
    dn = (Path(tmp_path) / "state" / "wireplumber" / "default-nodes").read_text()
    assert "default.configured.audio.source=quest1-mic-clean" in dn
