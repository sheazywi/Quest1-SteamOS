"""tools/qsh.py: discovery and the first Wi-Fi connect, without a headset.

2026-12-17: qsh.py resolves the headset with no mDNS daemon on this PC: it asks the multicast
group itself, falls back to a rate-limited SSH sweep of the local /24, and can connect on first
use (auto_connect), pinning the headset's host key on first use. These tests check the packet
encoding and decoding, the resolution order, the rate limit and the first-use flow with fake
sockets and probes, so nothing here needs a headset or a network. The real Wi-Fi path
(pairing, status, discovery on the headset) is what only the headset can check; see
docs/controller.md and docs/wireless.md.
"""
import hashlib
import importlib.util
import os
import socket
import struct

import pytest

from conftest import ROOT

QSH = os.path.join(ROOT, "tools", "qsh.py")
_spec = importlib.util.spec_from_file_location("qsh", QSH)
qsh = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(qsh)


@pytest.fixture
def state(tmp_path, monkeypatch):
    """Every pairing file and folder of qsh, redirected into a temporary directory."""
    monkeypatch.setattr(qsh, "STATE", tmp_path)
    monkeypatch.setattr(qsh, "KEY", tmp_path / "id_ed25519")
    monkeypatch.setattr(qsh, "KNOWN", tmp_path / "known_hosts")
    monkeypatch.setattr(qsh, "ADDRESS", tmp_path / "address")
    return tmp_path


@pytest.fixture
def keygen(monkeypatch):
    """A fake subprocess module: records the ssh-keygen call auto_connect makes."""
    ran = []

    class FakeSubprocess:
        DEVNULL = -3  # subprocess.DEVNULL

        def run(self, cmd, **kwargs):
            ran.append(cmd)
            return 0

    monkeypatch.setattr(qsh, "subprocess", FakeSubprocess())
    return ran


def _mdns_response(name, answers):
    """A minimal mDNS response: one question, then the given answer records."""
    out = bytearray(struct.pack(">HHHHHH", 0x1234, 0x8180, 1, len(answers), 0, 0))
    out += qsh._encode_name(name)
    out += struct.pack(">HH", 1, 1)  # question: type A, class IN
    for rtype, rdata in answers:
        out += b"\xc0\x0c"  # compression pointer to the question name
        out += struct.pack(">HHIH", rtype, 1, 300, len(rdata)) + rdata
    return bytes(out)


class _FakeUDP:
    """A datagram socket: sendto is recorded, recvfrom replays canned responses, then times out."""

    def __init__(self, responses):
        self.responses = list(responses)
        self.sent = []

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False

    def settimeout(self, seconds):
        pass

    def sendto(self, data, addr):
        self.sent.append((data, addr))

    def recvfrom(self, size):
        if self.responses:
            return self.responses.pop(0), (qsh.MDNS_GROUP, qsh.MDNS_PORT)
        raise socket.timeout


class _Ctx:
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


def test_encode_name_splits_labels():
    assert qsh._encode_name("q1-test.local") == b"\x07q1-test\x05local\x00"


def test_parse_answers_reads_a_records_only():
    # one A, one AAAA (skipped), one more A, then a truncated tail
    data = _mdns_response("q1-test.local", [
        (1, bytes([192, 168, 2, 225])),
        (28, bytes(16)),
        (1, bytes([10, 0, 0, 5])),
    ]) + b"\x00"
    assert qsh._parse_answers(data) == ["192.168.2.225", "10.0.0.5"]
    assert qsh._parse_answers(b"\x00" * 8) == []  # shorter than the header


def test_mdns_query_asks_the_multicast_group(monkeypatch):
    fake = _FakeUDP([_mdns_response("q1-test.local", [(1, bytes([192, 168, 2, 225]))])])
    monkeypatch.setattr(qsh.socket, "socket", lambda family, kind: fake)
    ips = qsh.mdns_query("q1-test.local", timeout=0.2)
    assert ips == ["192.168.2.225"]
    assert len(fake.sent) == 1
    query, addr = fake.sent[0]
    assert addr == (qsh.MDNS_GROUP, qsh.MDNS_PORT)
    assert qsh._encode_name("q1-test.local") in query  # the question carries the name


def test_scan_finds_the_headset_and_rate_limits(monkeypatch, state):
    monkeypatch.setattr(qsh, "local_ip", lambda: "192.168.2.252")
    probed = []

    def probe(host, pair):
        probed.append((host, pair))
        return ("192.168.2.225", "quest1 ssh-ed25519 AAAATEST") if host == "192.168.2.225" else None

    monkeypatch.setattr(qsh, "_ssh_probe", probe)

    def connect(addr, timeout):
        if addr[0] == "192.168.2.225":
            return _Ctx()
        raise OSError

    monkeypatch.setattr(qsh.socket, "create_connection", connect)

    found = qsh.scan(pair=True, workers=8)
    assert found == ("192.168.2.225", "quest1 ssh-ed25519 AAAATEST")
    assert probed == [("192.168.2.225", True)]  # only the address whose ssh answered is probed
    assert (state / "last-scan").exists()
    # inside the rate window a second scan does not sweep the /24 again
    assert qsh.scan(pair=True, workers=8, rate=60.0) is None
    assert len(probed) == 1


def test_resolve_prefers_a_live_cached_address(monkeypatch, state):
    qsh.ADDRESS.write_text("192.168.2.225\n")
    monkeypatch.setattr(qsh, "reachable", lambda host: host == "192.168.2.225")
    queried = []
    monkeypatch.setattr(qsh, "mdns_query", lambda name, timeout=3.0: queried.append(name) or [])
    assert qsh.resolve() == "192.168.2.225"
    assert queried == []  # a live cached address is never re-queried


def test_resolve_follows_mdns_and_saves_the_new_address(monkeypatch, state):
    qsh.ADDRESS.write_text("192.168.2.99\n")  # stale: DHCP recycled the address
    qsh.KNOWN.write_text("quest1 ssh-ed25519 AAAATESTKEY\n")
    expected = "q1-" + hashlib.sha256(b"AAAATESTKEY").hexdigest()[:16] + ".local"
    monkeypatch.setattr(qsh, "reachable", lambda host: host == "192.168.2.225")
    queried = []

    def mdns(name, timeout=3.0):
        queried.append(name)
        return ["192.168.2.225"]

    monkeypatch.setattr(qsh, "mdns_query", mdns)
    assert qsh.resolve() == "192.168.2.225"
    assert queried == [expected]  # the name is derived from the pinned key, not the cache
    assert qsh.ADDRESS.read_text().strip() == "192.168.2.225"


def test_resolve_falls_back_to_the_scan_when_no_name_answers(monkeypatch, state):
    qsh.ADDRESS.write_text("192.168.2.99\n")
    qsh.KNOWN.write_text("quest1 ssh-ed25519 AAAATESTKEY\n")
    monkeypatch.setattr(qsh, "reachable", lambda host: False)
    monkeypatch.setattr(qsh, "mdns_query", lambda name, timeout=3.0: [])

    def no_resolver(name):
        raise socket.gaierror(name)

    monkeypatch.setattr(qsh.socket, "gethostbyname_ex", no_resolver)
    monkeypatch.setattr(qsh, "scan", lambda pair, **kwargs: ("192.168.2.225", None))
    assert qsh.resolve() == "192.168.2.225"
    assert qsh.ADDRESS.read_text().strip() == "192.168.2.225"


def test_resolve_raises_when_nothing_answers(monkeypatch, state):
    qsh.ADDRESS.write_text("192.168.2.99\n")
    qsh.KNOWN.write_text("quest1 ssh-ed25519 AAAATESTKEY\n")
    monkeypatch.setattr(qsh, "reachable", lambda host: False)
    monkeypatch.setattr(qsh, "mdns_query", lambda name, timeout=3.0: [])

    def no_resolver(name):
        raise socket.gaierror(name)

    monkeypatch.setattr(qsh.socket, "gethostbyname_ex", no_resolver)
    monkeypatch.setattr(qsh, "scan", lambda pair, **kwargs: None)
    with pytest.raises(RuntimeError):
        qsh.resolve()


def test_auto_connect_pins_the_key_on_first_use(monkeypatch, state, keygen):
    monkeypatch.setattr(qsh, "scan",
                        lambda pair, **kwargs: ("192.168.2.225", "quest1 ssh-ed25519 AAAATEST")
                        if pair is False else None)
    verified = []
    monkeypatch.setattr(qsh, "verify", lambda host: verified.append(host))
    discovered = []
    monkeypatch.setattr(qsh, "enable_discovery", lambda host: discovered.append(host))
    assert qsh.auto_connect() is True
    assert qsh.KNOWN.read_text().strip() == "quest1 ssh-ed25519 AAAATEST"
    assert qsh.ADDRESS.read_text().strip() == "192.168.2.225"
    assert verified == ["192.168.2.225"]
    assert discovered == ["192.168.2.225"]
    assert any("ssh-keygen" in cmd for cmd in keygen)  # no key yet: the first connect makes one


def test_auto_connect_tolerates_a_discovery_failure(monkeypatch, state, keygen):
    monkeypatch.setattr(qsh, "scan",
                        lambda pair, **kwargs: ("192.168.2.225", "quest1 ssh-ed25519 AAAATEST"))
    monkeypatch.setattr(qsh, "verify", lambda host: None)

    def fail(host):
        raise RuntimeError("mDNS setup failed")

    monkeypatch.setattr(qsh, "enable_discovery", fail)
    assert qsh.auto_connect() is True
    assert qsh.ADDRESS.read_text().strip() == "192.168.2.225"


def test_auto_connect_returns_false_when_no_headset_answers(monkeypatch, state, keygen):
    monkeypatch.setattr(qsh, "scan", lambda pair, **kwargs: None)
    verified = []
    monkeypatch.setattr(qsh, "verify", lambda host: verified.append(host))
    assert qsh.auto_connect() is False
    assert verified == []
    assert not qsh.KNOWN.exists()  # nothing pinned from a failed scan


def test_main_tries_auto_connect_before_the_usb_fallback(monkeypatch, state):
    monkeypatch.delenv("QHOST", raising=False)
    connected = []

    def auto():
        connected.append(True)
        qsh.KEY.write_bytes(b"")
        qsh.KNOWN.write_text("quest1 ssh-ed25519 AAAATEST\n")
        return True

    monkeypatch.setattr(qsh, "auto_connect", auto)
    monkeypatch.setattr(qsh, "resolve", lambda: "192.168.2.225")
    assert qsh.main(["--status"]) == 0
    assert connected == [True]


def test_main_falls_back_to_usb_when_auto_connect_finds_nothing(monkeypatch, state):
    monkeypatch.delenv("QHOST", raising=False)
    monkeypatch.setattr(qsh, "auto_connect", lambda: False)
    with pytest.raises(ValueError):
        qsh.main(["--status"])
