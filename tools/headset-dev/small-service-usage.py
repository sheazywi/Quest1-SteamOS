"""Sample only the main processes of the six q1-small units on Linux 4.4."""
from pathlib import Path
import subprocess
import time

UNITS = ("quest1-battery", "q1-wifipower", "quest1-volkeys",
         "quest1-powerbutton", "quest1-jack", "quest1-aecgate")


def sample(unit):
    pid = int(subprocess.check_output(
        ["systemctl", "show", "-p", "MainPID", "--value", unit], timeout=2))
    if not pid:
        raise SystemExit(f"{unit} inactive")
    root = Path("/proc") / str(pid)
    with (root / "smaps").open() as maps:
        pss = sum(int(line.split()[1]) for line in maps if line.startswith("Pss:"))
    status = {line.split(":")[0]: int(line.split()[1])
              for line in (root / "status").read_text().splitlines()
              if line.startswith(("VmRSS:", "VmSwap:"))}
    cpu = int((root / "schedstat").read_text().split()[0])
    return pid, cpu, pss, status["VmRSS"], status["VmSwap"]


def main():
    start = {unit: sample(unit) for unit in UNITS}
    time.sleep(20)
    end = {unit: sample(unit) for unit in UNITS}
    rows = {}
    for unit, (pid, cpu, *memory) in end.items():
        if pid != start[unit][0]:
            raise SystemExit(f"{unit} restarted, discard sample")
        rows[unit] = (*memory, cpu - start[unit][1])
    rows["total"] = tuple(map(sum, zip(*rows.values())))
    print("unit PSS_KiB RSS_KiB swap_KiB CPU_ms")
    for unit, (pss, rss, swap, ns) in rows.items():
        print(unit, pss, rss, swap, f"{ns / 1e6:.2f}")


if __name__ == "__main__":
    main()
