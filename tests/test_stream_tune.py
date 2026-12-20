"""The PC stream tuner: the Python twin writes what the PowerShell script's presets say."""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools/pc"))
import quest1_stream_tune as t  # noqa: E402

PS1 = (Path(__file__).resolve().parents[1] / "tools/pc/quest1-stream-tune.ps1").read_text()


def run(tmp_path, monkeypatch, *args):
    (tmp_path / "config").mkdir(exist_ok=True)
    f = tmp_path / "config/steamvr.vrsettings"
    if not f.exists():
        f.write_text(json.dumps({"driver_vrlink": {"other": 1}, "steamvr": {"x": 2}}))
    monkeypatch.setattr(t, "steamvr_running", lambda: False)
    t.main(["--steam", str(tmp_path), *args])
    return json.loads(f.read_text())


def test_native_is_two_even_views_at_1344(tmp_path, monkeypatch):
    cfg = run(tmp_path, monkeypatch, "--preset", "native")
    v = cfg["driver_vrlink"]
    assert v["foveationMode"] == 1 and v["streamFormatWidth"] == 1344
    assert v["automaticStreamFormatWidth"] is False and v["automaticBandwidth"] is False
    assert v["sharpeningStrength"] == 0.3 and v["other"] == 1 and cfg["steamvr"]["x"] == 2


def test_restore_puts_the_backup_back(tmp_path, monkeypatch):
    run(tmp_path, monkeypatch, "--preset", "soft")
    cfg = run(tmp_path, monkeypatch, "--restore")
    assert cfg == {"driver_vrlink": {"other": 1}, "steamvr": {"x": 2}}


def test_presets_agree_with_the_powershell_script():
    for name, (vrlink, _) in t.PRESETS.items():
        block = re.search(rf"\b{name}\s*=\s*@\{{(.*?)\n    (?:\w+\s*=\s*@\{{|\}})", PS1, re.S)
        assert block, name
        for key in ("targetBandwidth", "sharpeningStrength", "foveationMode"):
            m = re.search(rf"{key}\s*=\s*([\d.]+)", block.group(1))
            assert (float(m.group(1)) if m else None) == (float(vrlink[key]) if key in vrlink else None), (name, key)


def test_width_above_1024_only_for_native(tmp_path, monkeypatch):
    import pytest
    with pytest.raises(SystemExit):
        run(tmp_path, monkeypatch, "--preset", "balanced", "--width", "1344")
