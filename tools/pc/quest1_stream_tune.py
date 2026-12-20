#!/usr/bin/env python3
"""quest1_stream_tune.py: the Linux/macOS/Windows twin of quest1-stream-tune.ps1 (same presets).

Shows, and on request sets, the PC's Steam Link VR settings that decide how heavy the stream is for the Quest 1's
decoder (docs/streaming.md, "Settings on the PC" and "Two even views instead of four").

  python3 quest1_stream_tune.py                  show only, changes nothing
  python3 quest1_stream_tune.py --preset native  no inset: two even views (Ada/Ampere 1344, Turing 1280)
  python3 quest1_stream_tune.py --preset soft    balanced, less sharpening (blocky edges)
  python3 quest1_stream_tune.py --restore        puts the last backup back

SteamVR writes steamvr.vrsettings back when it exits, so presets are written only while it is closed. A copy is kept
next to the file (steamvr.vrsettings.quest1-<time>.bak) before each change; only the keys below are touched.
Presets: smooth, balanced, quality, sharp, soft, native, detail (see the PowerShell script for the reasons).
"""
import argparse
import json
import os
import shutil
import sys
import time

# Same values as quest1-stream-tune.ps1 (tests/test_stream_tune.py checks they agree).
PRESETS = {
    "detail": ({}, {"preferredFoveatedAngle": 16}),
    "smooth": ({"10bit": False, "targetBandwidth": 130, "useSharpening": True}, {"preferredFoveatedAngle": 0}),
    "balanced": ({"10bit": False, "targetBandwidth": 160, "useSharpening": True}, {"preferredFoveatedAngle": 0}),
    "quality": ({"10bit": True, "targetBandwidth": 180, "useSharpening": True}, {"preferredFoveatedAngle": 8}),
    "sharp": ({"10bit": False, "targetBandwidth": 160, "useSharpening": True, "sharpeningStrength": 0.6},
              {"preferredFoveatedAngle": 16}),
    "soft": ({"10bit": False, "targetBandwidth": 160, "useSharpening": True, "sharpeningStrength": 0.3},
             {"preferredFoveatedAngle": 0}),
    "native": ({"10bit": False, "targetBandwidth": 180, "useSharpening": True, "sharpeningStrength": 0.3,
                "foveationMode": 1}, {}),
}
SHOW_VRLINK = ["automaticStreamFormatWidth", "streamFormatWidth", "10bit", "automaticBandwidth", "targetBandwidth",
               "useSharpening", "sharpeningStrength", "maxVideoQueueLatencyUs", "foveationMode"]
SHOW_STEAMVR = ["preferredFoveatedAngle", "enableLinuxVulkanAsync", "motionSmoothing"]


def settings_file(steam=None):
    for base in ([steam] if steam else []) + [os.path.expanduser(p) for p in
            ("~/.steam/steam", "~/.local/share/Steam", "~/Library/Application Support/Steam", "C:/Program Files (x86)/Steam")]:
        f = os.path.join(base, "config", "steamvr.vrsettings")
        if os.path.isfile(f):
            return f
    sys.exit("No steamvr.vrsettings found: start SteamVR once on this PC, or give --steam FOLDER")


def steamvr_running():
    names = {"vrserver", "vrcompositor", "vrmonitor", "vrserver.exe", "vrcompositor.exe", "vrmonitor.exe"}
    if not os.path.isdir("/proc"):
        return False  # shortcut: no /proc here (macOS, Windows), the user closes SteamVR themselves
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            if open(f"/proc/{pid}/comm").read().strip() in names:
                return True
        except OSError:
            pass
    return False


def apply_preset(cfg, name, width):
    vrlink, steamvr = PRESETS[name]
    if vrlink:
        sec = cfg.setdefault("driver_vrlink", {})
        sec.update(vrlink, automaticStreamFormatWidth=False, streamFormatWidth=width, automaticBandwidth=False)
    if steamvr:
        cfg.setdefault("steamvr", {}).update(steamvr)
    return cfg


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--preset", choices=sorted(PRESETS))
    ap.add_argument("--width", type=int, choices=(960, 1024, 1280, 1344))
    ap.add_argument("--restore", action="store_true")
    ap.add_argument("--steam", help="Steam folder (the one holding config/)")
    a = ap.parse_args(argv)
    if a.restore and a.preset:
        sys.exit("Choose either --restore or --preset")
    if a.width and not a.preset:
        sys.exit("--width requires --preset")
    if a.preset == "detail" and a.width:
        sys.exit("detail preserves the stream width")
    width = a.width or (1344 if a.preset == "native" else 1024)
    if a.preset != "native" and width > 1024:
        sys.exit("--width above 1024 is for --preset native only (four views of 1280 are too slow for the headset)")
    f = settings_file(a.steam)
    if (a.preset or a.restore) and steamvr_running():
        sys.exit("SteamVR is running: close it first (it writes its settings back when it exits)")
    if a.restore:
        baks = sorted(b for b in os.listdir(os.path.dirname(f)) if b.startswith("steamvr.vrsettings.quest1-") and b.endswith(".bak"))
        if not baks:
            sys.exit("No backup made by this script was found")
        shutil.copyfile(os.path.join(os.path.dirname(f), baks[-1]), f)
        print("Restored", baks[-1])
    cfg = json.load(open(f, encoding="utf-8"))
    if a.preset:
        stamp = time.strftime("%Y%m%d-%H%M%S")
        bak = f"{f}.quest1-{stamp}.bak"
        shutil.copyfile(f, bak)
        apply_preset(cfg, a.preset, width)
        tmp = f + ".tmp"
        with open(tmp, "w", encoding="utf-8", newline="\n") as o:
            json.dump(cfg, o, indent="\t")
        os.replace(tmp, f)
        print(f"Profile '{a.preset}' written to {f} (backup: {os.path.basename(bak)})\n")
    print("Steam Link VR settings in", f)
    for title, keys in (("driver_vrlink", SHOW_VRLINK), ("steamvr", SHOW_STEAMVR)):
        print(f"[{title}]")
        for k in keys:
            print(f"  {k:<28} {cfg.get(title, {}).get(k, '(not set)')}")
    if cfg.get("driver_vrlink", {}).get("automaticStreamFormatWidth") is not False:
        print("\nNote: automaticStreamFormatWidth is not off. On an NVIDIA Turing or newer GPU the PC may then stream 1280"
              " per view, more than the Quest 1 decodes at 72 Hz with four views. Use --preset balanced (or native).")


if __name__ == "__main__":
    main()
