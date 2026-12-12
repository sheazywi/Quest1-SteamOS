"""Exercise the watchdog scan without privileges, the system journal or real process data."""
import ast
from pathlib import Path
from types import SimpleNamespace


def stat(state="S", flags=0, policy=0):
    fields = ["0"] * 39
    fields[0], fields[6] = state, str(flags)
    fields[11], fields[12] = "15", "21"
    fields[36:39] = ["3", "2", str(policy)]
    return ("1 (thread ) name) " + " ".join(fields)).encode()


def test_scan():
    # Only load the scan. The daemon itself locks memory and changes its scheduler.
    source = Path(__file__).resolve().parents[1] / "device/q1-hangwatch.py"
    tree = ast.parse(source.read_text(encoding="utf-8"))
    tree.body = [node for node in tree.body if
                 (isinstance(node, ast.FunctionDef) and node.name == "threads") or
                 (isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == "SCAN_SLICE"
                                                       for t in node.targets))]
    files = {"10": stat("D"), "11": stat("D", 0x00200000), "12": stat(policy=1),
             "13": stat("R", policy=2), "14": stat(), "15": stat("D", policy=1)}
    closed, sleeps = [], []
    ticks = iter(i * .001 for i in range(100))

    def open_stat(path, flags):
        assert path.startswith("/proc/10/task/") and path.endswith("/stat")
        tid = path.split("/")[-2]
        if tid not in files:
            raise FileNotFoundError
        return tid

    proc = SimpleNamespace(listdir=lambda path: ["self", "10"] if path == "/proc" else [*files, "16"],
                           open=open_stat, O_RDONLY=0, read=lambda fd, size: files[fd], close=closed.append)
    scope = {"os": proc, "time": SimpleNamespace(monotonic=lambda: next(ticks), sleep=sleeps.append)}
    exec(compile(tree, str(source), "exec"), scope)
    result = scope["threads"]()
    assert sleeps and all(0 < s < .001 for s in sleeps)
    assert closed == list(files)
    assert set(result) == {10, 12, 13, 15}
    assert result[10] == ("thread ) name", "D", 36, 3, 2, 0, 10)
    assert result[12][5] == 1 and result[13][5] == 2 and result[15][1] == "D"


if __name__ == "__main__":
    test_scan()
    print("PASS watchdog scan")
