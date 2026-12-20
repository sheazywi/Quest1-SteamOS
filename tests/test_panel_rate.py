"""The panel rate rule of quest1_refresh.h, checked on any PC (tools/headset-dev/check-panel-rate.c).

The rate a boot chose is the device tree's framerate byte confirmed by the DSI bit clock: the rate when
dynamic_bitclk is within 1 % of what that rate implies (638 426 880 Hz at 72 Hz, scaled by rate / 72), else
72. The 1 % band is the one the 90 Hz rule was verified with (790-806 MHz around 798 033 600); 104 Hz implies
922 172 160 Hz, measured on the headset (2026-12-19). The tool also prints the rate this machine's boot chose.
"""
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

from conftest import ROOT

TOOL = Path(ROOT) / "tools" / "headset-dev" / "check-panel-rate.c"


@pytest.mark.skipif(not sys.platform.startswith("linux"), reason="the check tool compiles with the host cc")
def test_panel_rate_rule(tmp_path):
    """72, 90 and 104 each confirm only their own bit clock; a wrong clock falls back to 72."""
    cc = shutil.which("cc")
    if not cc:
        pytest.skip("no cc on this PC")
    binary = tmp_path / "check-panel-rate"
    r = subprocess.run([cc, "-Wall", "-Wextra", "-o", str(binary), str(TOOL)],
                       capture_output=True, text=True, timeout=60)
    assert r.returncode == 0, r.stderr
    r = subprocess.run([str(binary)], capture_output=True, text=True, timeout=30)
    assert r.returncode == 0, "the rate rule failed:\n%s" % r.stderr


def test_monado_build_uses_same_rate_header():
    base = Path(ROOT) / "src/monado"
    patch = (base / "quest1-monado.patch").read_bytes()
    header = "src/xrt/compositor/main/quest1_refresh.h"
    block = patch.split(("+++ b/" + header + "\n").encode(), 1)[1].split(b"diff --git ", 1)[0]
    added = b"".join(line[1:] for line in block.splitlines(keepends=True) if line.startswith(b"+"))
    assert added == (base / header).read_bytes()


@pytest.mark.parametrize("rate,clock,want", [(104, 922172160, 104), (90, 798033600, 90),
                                             (104, 638426880, 72), (72, 638426880, 72),
                                             (104, "unknown", 72)])
def test_steam_link_rate(rate, clock, want):
    import io
    source = (Path(ROOT) / "device/holo-frame-mode.sh").read_text()
    block = source[source.index("def stream_rate():"):source.index("def main():")]
    ns = {"open": lambda path, mode="r": io.BytesIO(rate.to_bytes(4, "big"))
          if mode == "rb" else io.StringIO(str(clock))}
    exec(block, ns)
    assert ns["stream_rate"]() == want
    assert 'd.setdefault("vrlink.client", {})["preferredRefreshRate"] = stream_rate()' in source
