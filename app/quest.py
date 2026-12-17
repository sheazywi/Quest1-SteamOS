"""One request per SSH session. No daemon, home directory or Python packages needed."""
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import select
import socket
import subprocess as sp
import sys
import time

UNITS = ["quest1-home", "q1-qam", "steam", "monado"]
BAT = Path("/sys/class/power_supply/battery")
GPU = Path("/sys/class/kgsl/kgsl-3d0")
OFF = Path("/tmp/quest1-panels-off")
LOCK = "/root/q1restart.sh"
UPDATE = "/usr/local/sbin/q1-update"


def output(obj):
    print(json.dumps(obj, separators=(",", ":")), flush=True)


def run(*args, timeout=6):
    result = sp.run(args, stdin=sp.DEVNULL, capture_output=True, timeout=timeout)
    if result.returncode:
        raise RuntimeError(Path(args[0]).name + " failed (exit %d)" % result.returncode)
    return result.stdout.decode(errors="replace").strip()


def read(path):
    try:
        return Path(path).read_text().strip()
    except OSError:
        return ""


def number(path, scale=1):
    try:
        return round(float(read(path).split()[0]) / scale, 2)
    except (ValueError, IndexError):
        return None


def memory():
    m = dict(re.findall(r"^(MemTotal|MemAvailable):\s+(\d+)", read("/proc/meminfo"), re.M))
    return [round(int(m[k])/1024) for k in ("MemTotal", "MemAvailable")]


def cpu():
    v = list(map(int, read("/proc/stat").splitlines()[0].split()[1:9]))
    return sum(v), v[3]+v[4]


def metrics():
    sensors = [d/"temp" for d in Path("/sys/class/thermal").glob("thermal_zone*")
               if read(d/"type").startswith("tsens_tz")]
    total, idle = cpu()
    while True:
        time.sleep(1)
        n, i = cpu()
        ram, avail = memory()
        hz = None if OFF.exists() else number("/sys/class/graphics/fb0/measured_fps")
        output(dict(t=int(time.time()), cpu=round(100*(1-(i-idle)/max(1,n-total)),1),
                    gpu=number(GPU/"gpu_busy_percentage"), ram=ram-avail, total=ram,
                    temp=max((number(p,10) or 0 for p in sensors),default=0) or None,
                    battery=number(BAT/"capacity"), fps=hz, interval=round(1000/hz,2) if hz else None))
        total, idle = n, i
        if select.select([sys.stdin], [], [], 0)[0]:
            break


def mirror():
    # Only the Rust panel can supply pixels. Never fall back to the compositor.
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(4)
        s.connect("/run/user/1000/orbit-view.sock")
        with s.makefile("rb") as r:
            last = None
            while not select.select([sys.stdin], [], [], 0)[0]:
                tag = r.read(1)
                if tag == b"\x02":
                    data = r.read(512*304*4)
                    if len(data) != 512*304*4:
                        break
                    output({"pixels":base64.b64encode(data).decode()})
                elif tag == b"\0":
                    if tag != last:
                        output({"waiting":True})
                elif tag != b"\x01":
                    break
                last = tag


def service(name):
    fields = "ActiveState,NRestarts,Result,Restart,MemoryCurrent"
    v = dict(l.split("=",1) for l in run("systemctl","show",name+".service","-p",fields).splitlines())
    return dict(name=name, state=v["ActiveState"], result=v["Result"], policy=v["Restart"],
                restarts=int(v["NRestarts"]), mib=round(int(v["MemoryCurrent"])/1048576,1)
                if v["MemoryCurrent"].isdigit() else None)


def devices():
    keys = []
    for line in read("/root/.ssh/authorized_keys").splitlines():
        m = re.fullmatch(r"restrict,pty ssh-ed25519 (\S+) qsh",line)
        if m:
            keys.append(hashlib.sha256(m[1].encode()).hexdigest()[:16])
    # Keep network addresses and SSH command lines out of the PC telemetry.
    active = len(run("ss","-Htn","state","established","sport","=" ,":22").splitlines())
    return dict(keys=keys, connections=active)


def idle():
    if (not Path("/tmp/quest1-unworn").exists() or Path("/run/q1-user-testing").exists()
            or Path("/run/q1-quiet").exists() or not sp.call(["pidof","vrlink"],stdout=sp.DEVNULL)):
        raise RuntimeError("Take off the headset, stop streaming and wait for the testing lock to clear.")
    if (number(BAT/"capacity") or 0)<30 or memory()[1]<700:
        raise RuntimeError("Requires 30% battery and 700 MiB available memory.")


def full():
    path = Path(run("findmnt","-no","SOURCE","/")).resolve()
    return path.is_block_device() and "PARTNAME=userdata" in read(Path("/sys/class/block")/path.name/"uevent").splitlines()


def request(op, arg):
    if op=="monitor":
        return metrics()
    if op=="mirror":
        return mirror()
    if op=="status":
        return dict(battery=number(BAT/"capacity"),available=memory()[1],full=full(),
                    mirror=Path("/run/user/1000/orbit-view.sock").is_socket(),
                    discovery=sp.call(["systemctl","is-active","--quiet","avahi-daemon"])==0)
    if op=="devices":
        return devices()
    if op=="revoke" and arg in devices()["keys"]:
        run("/usr/local/sbin/orbit-devices","revoke",arg)
        return dict(message="Key revoked for future connections.")
    if op=="health":
        # Read only systemd's service events, never remote connection or application logs.
        reports=run("journalctl","-t","orbit-recovery","-n","12","--no-pager","-o","cat")
        return dict(units=[service(u) for u in UNITS],
                    events=[s for s in reports.splitlines() if re.fullmatch(r"[a-z0-9. =_-]{1,180}",s)])
    if op=="recover" and arg in UNITS[:2]:
        idle()
        run("timeout","25","sh",LOCK,"orbit","recover","systemctl","restart",arg+".service",timeout=30)
        time.sleep(2)
        if service(arg)["state"]!="active":
            raise RuntimeError("Service did not return to active state.")
        return dict(message="Service restarted and verified.")
    if op=="updates":
        if not Path(UPDATE).is_file():
            raise RuntimeError("System updater missing on this image.")
        status=run(UPDATE,"status")
        return dict(full=full(), status=status[:1200],backup="backup:" in status,
                    pending=Path("/var/lib/q1-update/pending").exists(),
                    job=run("systemctl","show","orbit-update.service","-p","ActiveState","--value"))
    if op=="check":
        return dict(message=run(UPDATE,"check",timeout=45))
    if op in ("update","rollback"):
        if not full():
            raise RuntimeError("Full SteamOS installation required.")
        idle()
        if (number(BAT/"capacity") or 0)<50:
            raise RuntimeError("Charge to at least 50% before updating.")
        if op=="rollback" and "backup:" not in run(UPDATE,"status"):
            raise RuntimeError("No system backup available.")
        cmd=[UPDATE,"run","--yes"] if op=="update" else ["sh","-ec",UPDATE+" rollback && systemctl reboot"]
        run("systemd-run","--collect","--unit=orbit-update","sh",LOCK,"orbit","system-update",*cmd)
        return dict(message="Started on the headset. Reconnect after it reboots and check status.")
    if op=="stage":
        idle()
        return dict(stage=run("mktemp","-d","/var/tmp/orbit.XXXXXXXX"))
    if op=="files":
        here=Path(arg).resolve(strict=True)
        here.relative_to("/home/steamos")
        items=[]
        with os.scandir(here) as entries:
            for e in entries:
                if e.name.startswith(".") or e.is_symlink():
                    continue
                try:
                    if e.is_dir() or e.is_file():
                        items.append([e.name,e.is_dir(),e.stat().st_size])
                except OSError:
                    continue
        return dict(path=str(here),items=sorted(items,key=lambda a:(not a[1],a[0].lower())))
    raise ValueError("Unknown request")


try:
    response=request(*json.loads(sys.argv[1]))
    if response is not None:
        output(response)
except Exception as exc:
    output({"error":str(exc)})
    sys.exit(1)
