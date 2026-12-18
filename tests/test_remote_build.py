"""installer/remote_build.py: the PC-side upload of this PC's public key (2026-12-17).

stage_pc_pub sends ~/.ssh/quest1/id_ed25519.pub as stage/pc.pub before the build, so the image
trusts the PC's key (native-setup.sh's hook) and a flashed headset connects to the controller over
Wi-Fi with no USB pairing first. The upload function is replaced here, so nothing needs a headset
or network; the real upload over the USB network is what only the headset can check.
"""
import importlib.util
import os

from conftest import ROOT

_spec = importlib.util.spec_from_file_location(
    "remote_build", os.path.join(ROOT, "installer", "remote_build.py"))
rb = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(rb)


def test_stage_pc_pub_uploads_the_key(tmp_path, monkeypatch):
    home = tmp_path / "home"
    (home / ".ssh" / "quest1").mkdir(parents=True)
    key = b"ssh-ed25519 AAAATEST remote key\n"
    (home / ".ssh" / "quest1" / "id_ed25519.pub").write_bytes(key)
    monkeypatch.setattr(rb.os.path, "expanduser", lambda _: str(home))
    sent = []
    monkeypatch.setattr(rb, "upload_one", lambda ag, rel, p, size, h, prog: sent.append((rel, p, size)))
    rb.stage_pc_pub(object())
    assert sent == [("pc.pub", str(home / ".ssh" / "quest1" / "id_ed25519.pub"), len(key))]


def test_stage_pc_pub_skips_without_a_key(tmp_path, monkeypatch):
    home = tmp_path / "home"
    home.mkdir()
    monkeypatch.setattr(rb.os.path, "expanduser", lambda _: str(home))
    sent = []
    monkeypatch.setattr(rb, "upload_one", lambda *args: sent.append(args))
    rb.stage_pc_pub(object())
    assert sent == []


def test_stage_pc_pub_tolerates_a_failed_upload(tmp_path, monkeypatch):
    home = tmp_path / "home"
    (home / ".ssh" / "quest1").mkdir(parents=True)
    (home / ".ssh" / "quest1" / "id_ed25519.pub").write_bytes(b"ssh-ed25519 AAAATEST\n")
    monkeypatch.setattr(rb.os.path, "expanduser", lambda _: str(home))

    def fail(*args):
        raise OSError("connection refused")

    monkeypatch.setattr(rb, "upload_one", fail)
    rb.stage_pc_pub(object())  # must not raise: the build proceeds, USB pairing stays the fallback
