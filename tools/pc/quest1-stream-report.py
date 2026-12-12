"""Print aggregate Steam Link VR counters and decode timings without session IDs."""
import argparse
import csv
import json
import math
import os
from datetime import datetime
from pathlib import Path


def steam_logs():
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Valve\Steam") as key:
            return Path(winreg.QueryValueEx(key, "SteamPath")[0]) / "logs"
    except (ImportError, OSError):
        base = os.environ.get("ProgramFiles(x86)")
        return Path(base) / "Steam/logs" if base else None


def counters(path):
    with path.open(encoding="utf-8-sig") as source:
        data = json.load(source)
    frames = data["frames"]
    if not isinstance(frames, int) or frames <= 0:
        raise ValueError
    values = []
    for section, keys in (
        ("causes", ("AppSlow", "RenderGpuSlow", "DecodeSlow", "NetworkSlow", "ClientRxLoss")),
        ("outcomes", ("NotEncoded", "DegateSkipped", "NotDisplayed", "DisplayedLate")),
    ):
        for key in keys:
            count = data[section].get(key)
            values.append(f"{100 * count / frames:8.2f}" if isinstance(count, int) else "       -")
    return f"{frames:9d}" + "".join(values)


STAGES = ("App Submit", "Send Start", "Receive (remote)", "Decode End (remote)",
          "Submit Illumination (remote)")


def positive(value):
    try:
        return max(0, int(value))
    except (TypeError, ValueError):
        return 0


def gaps(path):
    # Compare a stage only with itself. The PC and headset clocks need not agree.
    totals = [0] * len(STAGES)
    first = [0] * len(STAGES)
    previous = None
    pairs = 0
    with path.open(encoding="utf-8-sig", newline="") as source:
        rows = csv.DictReader(source)
        if "Present ID" not in (rows.fieldnames or ()):
            raise ValueError
        for row in rows:
            pid = positive(row.get("Present ID"))
            times = [positive(row.get(key)) for key in STAGES]
            if previous and previous[0] and pid == previous[0] + 1:
                pairs += 1
                for i, (a, b) in enumerate(zip(previous[1], times)):
                    if not a or b <= a:
                        break  # Cannot identify a first gap through a missing or reordered stage.
                    totals[i] += 1
                    if (b - a) * 72 >= 2_000_000:
                        first[i] += 1
                        break
            previous = pid, times
    if not pairs or not totals[0]:
        raise ValueError
    ratios = [f"{n}/{total}" if total else "-" for n, total in zip(first, totals)]
    return f"{pairs:8d}" + "".join(f"{ratio:>13}" for ratio in ratios)


def timings(path):
    samples = []
    with path.open(encoding="utf-8-sig", newline="") as source:
        rows = csv.reader(source)
        header = next(rows, [])
        start, end = (header.index(k) for k in ("Decode Start", "Decode End"))
        for row in rows:
            try:
                a, b = int(row[start]), int(row[end])
            except (ValueError, IndexError):
                continue
            if 0 < a < b:
                samples.append(b - a)
    if not samples:
        raise ValueError
    samples.sort()
    n = len(samples)
    p50, p99 = (samples[math.ceil(n * p) - 1] / 1000 for p in (.50, .99))
    return f"{n:9d} {p50:9.2f} {p99:9.2f}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--logs", type=Path, help="Steam logs directory")
    parser.add_argument("--last", type=int, default=3, help="files per table")
    args = parser.parse_args()
    folder = args.logs or steam_logs()
    if not folder or not folder.is_dir() or args.last < 1:
        parser.error("Provide a readable --logs directory and a positive --last count")
    print("Local file times, newest first. Tables are independent. Match by test window.")
    for pattern, label, read in (
        ("vrlink_pa_*.json", "   Frames    App%    GPU% Decode%    Net% RxLoss%  NoEnc%   Skip% NoDisp%   Late%", counters),
        ("vrlink_aftm_*.csv", "  Samples    p50 ms    p99 ms", timings),
        ("vrlink_aftm_*.csv", "   Pairs          App         Send      Receive       Decode       Submit", gaps),
    ):
        if read is gaps:
            print("\nFirst gap of at least two 72 Hz periods / pairs reaching each stage with valid timing.")
        print("\nModified            " + label)
        files = sorted(folder.glob(pattern), key=lambda p: p.stat().st_mtime, reverse=True)
        if not files:
            print("No matching files")
        for path in files[:args.last]:
            try:
                result = read(path)
            except (OSError, ValueError, KeyError, TypeError, AttributeError, csv.Error):
                result = "No usable data"
            print(datetime.fromtimestamp(path.stat().st_mtime).strftime("%Y-%m-%d %H:%M:%S"), result)


if __name__ == "__main__":
    main()
