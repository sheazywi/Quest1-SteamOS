#!/usr/bin/env python3
"""Linux host tests for the installed routing helpers. No audio devices are opened."""
from pathlib import Path
import subprocess
from unittest.mock import Mock, call

source = (Path(__file__).resolve().parents[1] / "device/holo-audio.sh").read_text()


def helper(name):
    program = source.split(f"cat > /usr/local/bin/quest1-{name} <<'EOF'\n")[1].split("\nEOF")[0]
    ns = {"__name__": "test"}
    exec(program, ns)
    ns["subprocess"] = Mock()
    return ns


def test_reference():
    gate = helper("aecgate")
    left, right = gate["REF"]
    mic = ("quest1-mic-aec:output_MONO", "client:input_MONO")
    other = ("other:output", "echo-cancel-sink:input_AUX")
    run = gate["subprocess"].run
    run.return_value.returncode = 0
    for graph, force, expected in [
        ([mic, left], False, [["pw-link", *right]]),
        ([mic, right], False, [["pw-link", *left]]),
        ([mic, left, right], False, []),
        ([left, other], False, [["pw-link", "-d", *left]]),
        ([right], True, [["pw-link", *left]]),
    ]:
        gate["links"] = lambda: graph
        run.reset_mock()
        assert gate["apply"](force)
        assert [c.args[0] for c in run.call_args_list] == expected

    # Retry a failed reference after a quiet second, without a second port event.
    gate["links"] = lambda: [mic, left]
    run.reset_mock()
    run.side_effect = [Mock(returncode=1), Mock(returncode=0)]
    gate["select"] = Mock()
    gate["select"].select.side_effect = [([], [], []), ([7], [], [])]
    gate["os"] = Mock()
    gate["os"].read.return_value = b""
    gate["monitor"](7)
    assert run.call_count == 2
    assert gate["select"].select.call_args_list == [call([7], [], [], 1), call([7], [], [], None)]
    print("PASS partial stereo, idle, shutdown and retry")


def test_jack():
    jack = helper("jack")
    jack.update(os=Mock(), fcntl=Mock(), find_device=lambda: "test")
    states = iter([0, 4])
    jack["fcntl"].ioctl.side_effect = lambda fd, cmd, sw: sw.__setitem__(0, next(states))
    events = [(0, 3, 0), (5, 2, 1), (5, 2, 0), (0, 0, 0), (5, 2, 0)]
    jack["os"].read.side_effect = [b"".join(jack["EVENT"].pack(0, 0, *e) for e in events), b""]
    run = jack["subprocess"].run
    run.return_value.stdout = ""
    assert jack["main"]() == 1
    assert [c.args[0][-1] for c in run.call_args_list] == ["speaker", "headphones", "speaker"]
    assert all(c.kwargs["check"] for c in run.call_args_list)
    body = source.split("\noutput() {")[1].split("\n}")[0]
    script = "card_index() { echo 0; }\nalsaucm() { return 1; }\noutput() {" + body + "\n}\noutput speaker"
    assert subprocess.run(["sh", "-c", script], capture_output=True, timeout=2).returncode == 1
    print("PASS dropped jack events, disconnect and mixer failure")


test_reference()
test_jack()
