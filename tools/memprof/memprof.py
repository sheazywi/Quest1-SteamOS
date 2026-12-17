#!/usr/bin/env python3
"""memprof: where the headset's RAM goes, per process and per app group, over time. Read-only on the headset.

  PC side (Windows or Linux, needs only Python 3 and the headset's debug shell, tools/qsh.py):
    memprof.py capture [--label NAME] [--seconds 60] [--interval 2]   run a capture on the headset, fetch it
    memprof.py start   --label NAME --seconds 300                      start it in the background on the headset
    memprof.py fetch   --label NAME                                    bring its CSV back
    memprof.py report  a.csv [b.csv ...] -o report.html                an HTML report: chart, top processes, mappings
  Headset side (what `capture`/`start` run there):
    memprof.py sample OUT.csv SECONDS INTERVAL

How to use it for "why does this app eat my RAM": `capture --label idle`, then `start --label open-app --seconds 120`,
open the app on the headset, `fetch --label open-app`; the same for a Steam Link VR stream. `report` takes any number of
captures (their charts are stacked one under the other).

What it reads: /proc/meminfo, /proc/<pid>/{comm,cmdline,statm,smaps}. Linux 4.4 has no smaps_rollup, so smaps is read
and summed (a process with 1 GB mapped costs ~50-100 ms): processes under 8 MB resident are counted from statm only,
the sampler runs at nice 10 and the interval is 2 s by default. It writes one file in /tmp of the headset (tmpfs,
volatile) and nothing else; it never touches debugfs or any device node (AGENTS.md section 2).

CSV columns: t (seconds since the start), kind, group, pid, comm, rss_kb, pss_kb, anon_kb, shared_kb, swap_kb, name
  kind proc: one process (pss = proportional set size: shared pages split among the processes that map them; anon =
             private dirty + private clean anonymous memory; shared = shared clean + dirty; name = command line start)
  kind sys:  a /proc/meminfo field (comm = its name, rss_kb = its value)
  kind map:  the biggest mappings of a process by PSS, at the first and last sample (comm = the mapping's path)
Memory that is in no process (kernel, GPU buffers, ION, page tables, slab) shows as the gap between used memory and
the processes' PSS sum in the report ("not in any process").
"""
import argparse
import csv
import io
import json
import os
import re
import subprocess
import sys
import time

GROUPS = [  # (group, regex on "comm cmdline"), first match wins
    ("Steam UI (steamwebhelper)", r"steamwebhelper"),
    ("Steam client", r"steamrtarm64/steam\b|/ubuntu12_32/steam|\bsteam\b.*-gamepadui|steamerrorreporter|srt-"),
    ("SteamVR web (vrwebhelper)", r"vrwebhelper"),
    ("SteamVR", r"vrcompositor|vrserver|vrdashboard|vrmonitor|vrstartup|vrcmd|vrdash|vrlink|steamvr|vrpathreg"),
    ("Steam Link VR / streaming", r"streaming_client|vrlink|rpspectator|screencast"),
    ("Monado", r"monado"),
    ("Meta tracking", r"trackingservice|q1trackd|q1handsd|q1anchord|sensors@|ovrstub|calibration|runtimeipc|"
                      r"cameramux|syncboss|hwservicemanager|vrfocus|telemetry|power@|adsprpc|ashmemd|iad"),
    ("Passthrough / our VR tools", r"q1-|ptprovider|camoverlay|q1desktop|q1apps|q1qam|q1perf|handviz|memguard|"
                                    r"hangwatch|q1led"),
    ("Desktop apps", r"plasma|kwin|konsole|dolphin|vlc|chromium|chrome|flatpak|xvfb|Xvfb|x11vnc|kded|krunner|"
                     r"systemsettings|discover|kdeconnect|xdg-|polkit|baloo"),
    ("Audio", r"pipewire|wireplumber|pulse"),
    ("System (systemd, network, ssh)", r"systemd|journald|udevd|dbus|NetworkManager|wpa_supplicant|sshd|bluetoothd|"
                                        r"upowerd|networkd|agetty|busybox|telnetd|udhcpd|login|bash|sh$"),
]
GROUPS = [(g, re.compile(r, re.I)) for g, r in GROUPS]
SYS_FIELDS = ("MemTotal", "MemFree", "MemAvailable", "Buffers", "Cached", "SwapCached", "Active(anon)", "Inactive(anon)",
              "Active(file)", "Inactive(file)", "Mapped", "Shmem", "Slab", "SReclaimable", "SUnreclaim", "KernelStack",
              "PageTables", "SwapTotal", "SwapFree", "Dirty", "Writeback", "AnonPages", "VmallocUsed", "CmaTotal", "CmaFree",
              "Unevictable", "Mlocked")
KGSL = "/sys/class/kgsl/kgsl"
KGSL_TOTALS = ("page_alloc", "page_alloc_max", "mapped", "coherent", "secure", "vmalloc")
KGSL_PROC = ("kernel", "ion", "imported_mem", "gpumem_unmapped")
SMAPS_MIN_KB = 8192
MAP_MIN_PSS_KB = 8192


def group_of(comm, cmd):
    s = comm + " " + cmd
    for g, rx in GROUPS:
        if rx.search(s):
            return g
    return "Other"


# ---------------------------------------------------------------------------------------------- headset side
def read(path):
    try:
        with open(path, "rb") as f:
            return f.read().decode(errors="replace")
    except OSError:
        return ""


def smaps_sum(pid, want_maps):
    """Sums of one process's smaps (kB) and, if asked, its biggest mappings by PSS."""
    tot = dict(Rss=0, Pss=0, Shared=0, Private=0, Anonymous=0, Swap=0)
    maps, cur, curpss = [], None, 0
    for line in read("/proc/%s/smaps" % pid).splitlines():
        head = line.split(None, 5)
        if len(head) >= 5 and "-" in head[0] and not line.startswith(("Rss", "Pss", "Size", "Shared", "Private")):
            if cur is not None and curpss >= MAP_MIN_PSS_KB:
                maps.append((curpss, cur))
            cur = head[5].strip() if len(head) > 5 else "[anon]"
            curpss = 0
            continue
        k, _, v = line.partition(":")
        if k == "Rss":
            tot["Rss"] += int(v.split()[0])
        elif k == "Pss":
            n = int(v.split()[0])
            tot["Pss"] += n
            curpss = n
        elif k in ("Shared_Clean", "Shared_Dirty"):
            tot["Shared"] += int(v.split()[0])
        elif k in ("Private_Clean", "Private_Dirty"):
            tot["Private"] += int(v.split()[0])
        elif k == "Anonymous":
            tot["Anonymous"] += int(v.split()[0])
        elif k == "Swap":
            tot["Swap"] += int(v.split()[0])
    if cur is not None and curpss >= MAP_MIN_PSS_KB:
        maps.append((curpss, cur))
    maps.sort(reverse=True)
    return tot, (maps[:6] if want_maps else [])


CDP_EVERY = 5  # a CDP round (one websocket per page) every 5th sample


def _ws(path, port=8080):
    import base64
    import socket
    import struct
    s = socket.create_connection(("127.0.0.1", port), timeout=3)
    key = base64.b64encode(os.urandom(16)).decode()
    s.sendall(("GET %s HTTP/1.1\r\nHost: 127.0.0.1:%d\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
               "Sec-WebSocket-Key: %s\r\nSec-WebSocket-Version: 13\r\n\r\n" % (path, port, key)).encode())
    buf = b""
    while b"\r\n\r\n" not in buf:
        buf += s.recv(4096)
    buf = buf.split(b"\r\n\r\n", 1)[1]
    st = {"buf": buf}

    def recvn(n):
        while len(st["buf"]) < n:
            c = s.recv(1 << 20)
            if not c:
                raise EOFError
            st["buf"] += c
        r, st["buf"] = st["buf"][:n], st["buf"][n:]
        return r

    def call(i, method, params=None):
        d = json.dumps({"id": i, "method": method, "params": params or {}}).encode()
        m = os.urandom(4)
        n = len(d)
        h = bytes([0x81]) + (bytes([0x80 | n]) if n < 126 else bytes([0x80 | 126]) + struct.pack(">H", n))
        s.sendall(h + m + bytes(b ^ m[j % 4] for j, b in enumerate(d)))
        data = b""
        while True:
            b0, b1 = recvn(2)
            n = b1 & 0x7F
            if n == 126:
                n = struct.unpack(">H", recvn(2))[0]
            elif n == 127:
                n = struct.unpack(">Q", recvn(8))[0]
            data += recvn(n)
            if b0 & 0x80:
                r = json.loads(data)
                data = b""
                if r.get("id") == i:
                    return r.get("result", {})
    return s, call


def cdp_rows(w, t):
    """Steam's UI pages (Steam's own CEF debug port, 127.0.0.1:8080, enabled by .cef-enable-remote-debugging): per page
    the JS heap, DOM nodes, documents and event listeners. Read-only queries (Runtime.getHeapUsage,
    Performance.getMetrics, Memory.getDOMCounters); a page that does not answer in 3 s is skipped.
    Row: kind cdp, rss_kb = JS heap used, pss_kb = JS heap total, anon_kb = DOM nodes, shared_kb = documents,
    swap_kb = event listeners, comm = page title, name = its url."""
    try:
        import urllib.request
        pages = json.load(urllib.request.urlopen("http://127.0.0.1:8080/json", timeout=3))
    except Exception:
        return
    for pg in pages:
        if pg.get("type") not in ("page", "iframe", "other") or not pg.get("webSocketDebuggerUrl"):
            continue
        try:
            s, call = _ws(pg["webSocketDebuggerUrl"].split("8080", 1)[1])
            h = call(1, "Runtime.getHeapUsage")
            d = call(2, "Memory.getDOMCounters")
            call(3, "Performance.enable")
            m = {x["name"]: x["value"] for x in call(4, "Performance.getMetrics").get("metrics", [])}
            call(5, "Performance.disable")
            s.close()
        except Exception:
            continue
        w.writerow(["%.1f" % t, "cdp", "Steam UI page", "", pg.get("title", "")[:60], int(h.get("usedSize", 0)) // 1024,
                    int(h.get("totalSize", 0)) // 1024, d.get("nodes", int(m.get("Nodes", 0))),
                    d.get("documents", int(m.get("Documents", 0))), d.get("jsEventListeners", int(m.get("JSEventListeners", 0))),
                    pg.get("url", "")[:100]])


def sample(out, seconds, interval):
    try:
        os.nice(10)
    except OSError:
        pass
    page = os.sysconf("SC_PAGE_SIZE") // 1024
    t0 = time.monotonic()
    n = 0
    with open(out + ".part", "w", newline="") as f:
        w = csv.writer(f)
        w.writerow("t kind group pid comm rss_kb pss_kb anon_kb shared_kb swap_kb name".split())
        while True:
            t = time.monotonic() - t0
            last = t + interval > seconds
            for line in read("/proc/meminfo").splitlines():
                k, _, v = line.partition(":")
                if k in SYS_FIELDS:
                    w.writerow(["%.1f" % t, "sys", "", "", k, int(v.split()[0]), "", "", "", "", ""])
            for k in KGSL_TOTALS:  # the GPU driver's own pages, taken from system RAM (not in any process's PSS)
                v = read("%s/%s" % (KGSL, k)).strip()
                if v.isdigit():
                    w.writerow(["%.1f" % t, "sys", "", "", "kgsl_" + k, int(v) // 1024, "", "", "", "", ""])
            if n % CDP_EVERY == 0:
                cdp_rows(w, t)
            for pid in os.listdir("/proc"):
                if not pid.isdigit():
                    continue
                st = read("/proc/%s/statm" % pid).split()
                if len(st) < 2:
                    continue
                rss = int(st[1]) * page
                if rss == 0:
                    continue  # a kernel thread
                comm = read("/proc/%s/comm" % pid).strip()
                cmd = read("/proc/%s/cmdline" % pid).replace("\0", " ").strip()
                grp = group_of(comm, cmd)
                if rss >= SMAPS_MIN_KB:
                    tot, maps = smaps_sum(pid, n == 0 or last)
                    w.writerow(["%.1f" % t, "proc", grp, pid, comm, tot["Rss"], tot["Pss"], tot["Anonymous"],
                                tot["Shared"], tot["Swap"], cmd[:120]])
                    for pss, path in maps:
                        w.writerow(["%.1f" % t, "map", grp, pid, path, "", pss, "", "", "", comm])
                    g = [read("%s/proc/%s/%s" % (KGSL, pid, k)).strip() for k in KGSL_PROC]
                    if any(x.isdigit() and int(x) for x in g):  # per process GPU memory (kB): kernel, ion, imported
                        w.writerow(["%.1f" % t, "gpu", grp, pid, comm] + [int(x) // 1024 if x.isdigit() else ""
                                   for x in (g[0], g[1], g[2], g[3])] + [""])
                else:
                    w.writerow(["%.1f" % t, "proc", grp, pid, comm, rss, rss, "", "", "", cmd[:120]])
            f.flush()
            n += 1
            if last:
                break
            time.sleep(max(0.2, interval - ((time.monotonic() - t0) - t)))
    os.rename(out + ".part", out)


# ---------------------------------------------------------------------------------------------------- PC side
HERE = os.path.dirname(os.path.abspath(__file__))
QSH = os.path.join(HERE, "..", "qsh.py")


def qsh(cmd, stdin_script=False):
    env = dict(os.environ, PYTHONIOENCODING="utf-8")
    p = subprocess.run([sys.executable, QSH, "-" if stdin_script else cmd], input=cmd.encode() if stdin_script else None,
                       capture_output=True, env=env)
    return p.stdout.decode(errors="replace")


def push_script():
    src = open(os.path.abspath(__file__), "rb").read().decode()
    qsh("cat > /tmp/memprof.py <<'MEMPROF_EOF'\n%s\nMEMPROF_EOF\necho pushed" % src, stdin_script=True)


def start(label, seconds, interval):
    push_script()
    out = "/tmp/memprof-%s.csv" % label
    # a hard limit on the headset itself (AGENTS.md section 2): timeout, in the background, detached from the shell
    qsh("rm -f %s; nohup timeout %d python3 /tmp/memprof.py sample %s %d %s >/tmp/memprof-%s.log 2>&1 </dev/null &\n"
        "sleep 1; echo started" % (out, seconds + 60, out, seconds, interval, label), stdin_script=True)
    print("started on the headset: %s for %d s (fetch with: memprof.py fetch --label %s)" % (out, seconds, label))


def fetch(label, dest=None):
    out = "/tmp/memprof-%s.csv" % label
    text = qsh("[ -f %s ] && cat %s || echo NOFILE" % (out, out))
    if text.strip() == "NOFILE" or not text.strip():
        sys.exit("no %s on the headset yet (still running? the file appears when the capture ends)" % out)
    dest = dest or "memprof-%s.csv" % label
    with open(dest, "w", newline="", encoding="utf-8") as f:
        f.write(text)
    print("saved", dest)
    return dest


def load(path):
    rows = list(csv.DictReader(open(path, newline="", encoding="utf-8")))
    return rows


SHELL_GROUPS = ("Steam UI (steamwebhelper)", "Steam client", "SteamVR", "SteamVR web (vrwebhelper)",
                "Steam Link VR / streaming")


def slope(ts, ys):
    """Least squares slope (per second) and correlation of ys over ts."""
    n = len(ts)
    if n < 3:
        return 0.0, 0.0
    mt, my = sum(ts) / n, sum(ys) / n
    sxx = sum((t - mt) ** 2 for t in ts)
    syy = sum((y - my) ** 2 for y in ys)
    sxy = sum((t - mt) * (y - my) for t, y in zip(ts, ys))
    if sxx == 0 or syy == 0:
        return 0.0, 0.0
    return sxy / sxx, sxy / (sxx * syy) ** 0.5


def build_report(paths, out):
    caps = []
    for p in paths:
        rows = load(p)
        ts = sorted({float(r["t"]) for r in rows if r.get("t")})
        tl = ts[-1] if ts else 0
        by_t = {}
        for r in rows:
            by_t.setdefault(float(r["t"]), []).append(r)
        series, proc_series, sys_series, cdp_series = {}, {}, {}, {}
        for t in ts:
            tot = {}
            for r in by_t[t]:
                if r["kind"] == "proc":
                    tot[r["group"]] = tot.get(r["group"], 0) + int(r["pss_kb"] or 0)
                    proc_series.setdefault((r["pid"], r["comm"], r["group"]), []).append((t, int(r["pss_kb"] or 0)))
                elif r["kind"] == "sys":
                    sys_series.setdefault(r["comm"], {})[t] = int(r["rss_kb"])
                elif r["kind"] == "cdp":
                    cdp_series.setdefault(r["comm"], []).append((t, int(r["rss_kb"] or 0), int(r["pss_kb"] or 0),
                                                                 int(r["anon_kb"] or 0), r["name"]))
            for g, v in tot.items():
                series.setdefault(g, {})[t] = v
        last = by_t.get(tl, [])
        procs = sorted([r for r in last if r["kind"] == "proc"], key=lambda r: -int(r["pss_kb"] or 0))
        maps = [r for r in last if r["kind"] == "map"]
        gpu = sorted([r for r in last if r["kind"] == "gpu"], key=lambda r: -(int(r["rss_kb"] or 0) + int(r["pss_kb"] or 0)))
        mi = {k: v[max(v)] for k, v in sys_series.items()}
        gsum = {g: v[max(v)] for g, v in series.items()}
        pss_sum = sum(gsum.values())
        shell = sum(v for g, v in gsum.items() if g in SHELL_GROUPS)
        base_proc = pss_sum - shell
        small = mi.get("Slab", 0) + mi.get("KernelStack", 0) + mi.get("PageTables", 0)
        other_kernel = (mi.get("MemTotal", 0) - mi.get("MemFree", 0) - mi.get("Cached", 0) - mi.get("Buffers", 0)
                        - mi.get("AnonPages", 0) - mi.get("Shmem", 0) - small)
        base = {"physical_mb": 4096, "visible_mb": mi.get("MemTotal", 0) // 1024,
                "firmware_mb": max(0, 4096 - mi.get("MemTotal", 0) // 1024),
                "kernel_small_mb": small // 1024, "kgsl_mb": mi.get("kgsl_page_alloc", 0) // 1024,
                "kgsl_peak_mb": mi.get("kgsl_page_alloc_max", 0) // 1024,
                "cma_used_mb": (mi.get("CmaTotal", 0) - mi.get("CmaFree", 0)) // 1024,
                "other_kernel_mb": max(0, other_kernel) // 1024, "shmem_mb": mi.get("Shmem", 0) // 1024,
                "cache_mb": (mi.get("Cached", 0) + mi.get("Buffers", 0)) // 1024,
                "base_proc_mb": base_proc // 1024, "shell_mb": shell // 1024, "free_mb": mi.get("MemFree", 0) // 1024,
                "avail_mb": mi.get("MemAvailable", 0) // 1024, "groups": {g: v // 1024 for g, v in gsum.items()}}
        leaks = []
        span = tl - ts[0] if ts else 0
        for (pid, comm, grp), pts in proc_series.items():
            if len(pts) < 5 or span < 120:
                continue
            tt = [a for a, _ in pts]
            yy = [b for _, b in pts]
            sl, r = slope(tt, yy)
            per_h = sl * 3600 / 1024
            leaks.append(dict(pid=pid, comm=comm, group=grp, first=yy[0] // 1024, last=yy[-1] // 1024,
                              mb_per_h=round(per_h, 1), r=round(r, 2),
                              flag=bool(per_h > 20 and r > 0.8 and yy[-1] - yy[0] > 10240)))
        leaks.sort(key=lambda d: -d["mb_per_h"])
        cdp = []
        for title, pts in cdp_series.items():
            sl, r = slope([a for a, *_ in pts], [b for _, b, *_ in pts]) if span >= 120 else (0, 0)
            cdp.append(dict(title=title, used=pts[-1][1] // 1024, total=pts[-1][2] // 1024, nodes=pts[-1][3], url=pts[-1][4],
                            mb_per_h=round(sl * 3600 / 1024, 1)))
        cdp.sort(key=lambda d: -d["used"])
        caps.append(dict(
            name=os.path.basename(p), ts=ts, span=span, base=base,
            series={g: [s.get(t, 0) for t in ts] for g, s in series.items()},
            sys={k: [sys_series.get(k, {}).get(t, 0) for t in ts] for k in ("MemAvailable", "MemFree", "Cached")},
            meminfo=mi, pss_sum=pss_sum, leaks=leaks[:15], cdp=cdp[:25],
            gpu=[{k: r[k] for k in ("group", "pid", "comm")} | {"kernel": r["rss_kb"], "ion": r["pss_kb"],
                 "imported": r["anon_kb"], "unmapped": r["shared_kb"]} for r in gpu[:12]],
            procs=[{k: r[k] for k in ("group", "pid", "comm", "rss_kb", "pss_kb", "anon_kb", "shared_kb", "swap_kb", "name")}
                   for r in procs[:25]],
            maps=[{k: r[k] for k in ("group", "pid", "comm", "pss_kb", "name")} for r in maps]))
    with open(out, "w", encoding="utf-8") as f:
        f.write(HTML.replace("__DATA__", json.dumps(caps)))
    print("wrote", out)


HTML = """<!doctype html><meta charset=utf-8><title>Headset memory</title>
<style>body{font:14px system-ui;margin:20px;color:#222;max-width:1100px}h2{margin-top:34px}h3{margin:22px 0 4px}table{border-collapse:collapse;margin:8px 0}
td,th{padding:3px 10px;border-bottom:1px solid #ddd;text-align:right;font-variant-numeric:tabular-nums}td:first-child,th:first-child,td.l,th.l{text-align:left}
.k{display:inline-block;margin:2px 14px 2px 0}.k i{display:inline-block;width:11px;height:11px;margin-right:5px;vertical-align:-1px}
canvas{border:1px solid #ccc;display:block;margin:6px 0}small{color:#666}.bar{display:flex;height:26px;margin:6px 0;border:1px solid #ccc}
.bar div{overflow:hidden;font-size:11px;color:#fff;padding:5px 4px;white-space:nowrap}.flag{color:#c2271d;font-weight:600}</style>
<h1>Headset memory</h1>
<small>PSS = each shared page split among the processes that map it, so groups add up to the RAM the processes use. GPU and
kernel memory is in no process: it is shown on its own.</small><div id=o></div>
<script>
const D=__DATA__, C=['#1a9fff','#e5484d','#30a46c','#f5a623','#8e4ec6','#12a594','#d6409f','#6e56cf','#978365','#889096','#3e63dd','#ad7f58'];
const mb=k=>(k/1024).toFixed(0), esc=s=>String(s).replace(/[&<]/g,c=>({'&':'&amp;','<':'&lt;'}[c]));
D.forEach((c,ci)=>{
 const o=document.getElementById('o'), gs=Object.keys(c.series).sort((a,b)=>c.series[b].at(-1)-c.series[a].at(-1)), b=c.base;
 let h='<h2>'+esc(c.name)+' ('+Math.round(c.span)+' s)</h2>';
 const parts=[['Firmware/carveouts',b.firmware_mb,'#888'],['Kernel small (slab, stacks, page tables)',b.kernel_small_mb,'#6e56cf'],['GPU driver (kgsl)',b.kgsl_mb,'#d6409f'],
  ['Other kernel/DMA/ION',Math.max(0,b.other_kernel_mb-b.kgsl_mb),'#ad7f58'],['Shared memory (tmpfs)',b.shmem_mb,'#12a594'],['Base services (no Steam/SteamVR)',b.base_proc_mb,'#30a46c'],
  ['Steam + SteamVR shell',b.shell_mb,'#1a9fff'],['File cache',b.cache_mb,'#f5a623'],['Free',b.free_mb,'#ccc']];
 h+='<h3>Where the 4 GB goes</h3><div class=bar>'+parts.map(p=>'<div style="flex:'+Math.max(p[1],1)+';background:'+p[2]+'" title="'+p[0]+' '+p[1]+' MB">'+(p[1]>150?p[1]:'')+'</div>').join('')+'</div>';
 h+='<table>'+parts.map(p=>'<tr><td class=l><i style="display:inline-block;width:10px;height:10px;background:'+p[2]+'"></i> '+p[0]+'<td>'+p[1]+' MB').join('')+'</table>';
 h+='<p><b>Base OS with nothing of Valve\\'s running</b> (kernel + firmware + services): about <b>'+(b.firmware_mb+b.kernel_small_mb+Math.max(b.other_kernel_mb,b.kgsl_mb)+b.shmem_mb+b.base_proc_mb)+' MB</b>; the Steam client, its web UI and SteamVR add <b>'+b.shell_mb+' MB</b> of process memory on top (and most of the GPU memory). Available now: '+b.avail_mb+' MB. GPU driver pages: '+b.kgsl_mb+' MB now, '+b.kgsl_peak_mb+' MB at the peak; CMA in use: '+b.cma_used_mb+' MB.</p>';
 h+='<h3>Process groups over time (PSS)</h3><div>'+gs.map((g,i)=>'<span class=k><i style="background:'+C[i%C.length]+'"></i>'+g+' '+mb(c.series[g].at(-1))+' MB</span>').join('')+'</div><canvas id=cv'+ci+' width=1000 height=300></canvas>';
 if(c.leaks.length) h+='<h3>Growth over the capture (leak check)</h3><small>Slope of each process\\'s PSS; flagged when it grows more than 20 MB/hour in a straight line (r &gt; 0.8). Needs a capture of several minutes; hours for slow leaks.</small><table><tr><th class=l>process<th>group<th>pid<th>first MB<th>last MB<th>MB/hour<th>r<th></tr>'+c.leaks.map(l=>'<tr><td class=l>'+esc(l.comm)+'<td class=l>'+l.group+'<td>'+l.pid+'<td>'+l.first+'<td>'+l.last+'<td>'+l.mb_per_h+'<td>'+l.r+'<td class=flag>'+(l.flag?'GROWING':'')).join('')+'</table>';
 h+='<h3>Biggest processes (end of the capture)</h3><table><tr><th class=l>process<th class=l>group<th>pid<th>PSS MB<th>RSS MB<th>anon MB<th>shared MB<th>swap MB<th class=l>command</tr>'+c.procs.map(p=>'<tr><td class=l>'+esc(p.comm)+'<td class=l>'+p.group+'<td>'+p.pid+'<td>'+mb(p.pss_kb)+'<td>'+mb(p.rss_kb)+'<td>'+(p.anon_kb?mb(p.anon_kb):'')+'<td>'+(p.shared_kb?mb(p.shared_kb):'')+'<td>'+(p.swap_kb?mb(p.swap_kb):'')+'<td class=l><small>'+esc(p.name.slice(0,60))+'</small>').join('')+'</table>';
 if(c.gpu.length) h+='<h3>GPU memory per process (kgsl, MB; the categories overlap, so they do not add up)</h3><table><tr><th class=l>process<th>pid<th>kernel pages<th>ION<th>imported<th>unmapped</tr>'+c.gpu.map(g=>'<tr><td class=l>'+esc(g.comm)+'<td>'+g.pid+'<td>'+mb(g.kernel*1024)+'<td>'+mb(g.ion*1024)+'<td>'+mb(g.imported*1024)+'<td>'+mb(g.unmapped*1024)).join('')+'</table>';
 if(c.cdp.length) h+='<h3>Inside Steam\\'s UI: JS heap per page (Chromium DevTools protocol)</h3><table><tr><th class=l>page<th>JS heap used MB<th>total MB<th>DOM nodes<th>MB/hour<th class=l>url</tr>'+c.cdp.map(p=>'<tr><td class=l>'+esc(p.title||'(untitled)')+'<td>'+p.used+'<td>'+p.total+'<td>'+p.nodes+'<td>'+p.mb_per_h+'<td class=l><small>'+esc(p.url.slice(0,60))+'</small>').join('')+'</table>';
 if(c.maps.length) h+='<h3>Biggest mappings of the big processes (PSS)</h3><table><tr><th class=l>mapping<th>process<th>pid<th>MB</tr>'+c.maps.sort((a,b)=>b.pss_kb-a.pss_kb).slice(0,25).map(m=>'<tr><td class=l>'+esc(m.comm)+'<td>'+esc(m.name)+'<td>'+m.pid+'<td>'+mb(m.pss_kb)).join('')+'</table>';
 o.insertAdjacentHTML('beforeend',h);
 const cv=document.getElementById('cv'+ci), x=cv.getContext('2d'), W=cv.width, H=cv.height, n=c.ts.length;
 const top=Math.max(1,Math.max(...c.ts.map((t,i)=>gs.reduce((s,g)=>s+c.series[g][i],0))))*1.05, X=i=>40+(W-50)*(n>1?i/(n-1):0), Y=v=>H-20-(H-30)*v/top;
 let acc=new Array(n).fill(0);
 gs.forEach((g,gi)=>{x.fillStyle=C[gi%C.length];x.beginPath();c.ts.forEach((t,i)=>x[i?'lineTo':'moveTo'](X(i),Y(acc[i]+c.series[g][i])));
  for(let i=n-1;i>=0;i--)x.lineTo(X(i),Y(acc[i]));x.fill();c.ts.forEach((t,i)=>acc[i]+=c.series[g][i]);});
 x.fillStyle='#444';x.font='11px system-ui';for(let k=0;k<=4;k++){const v=top*k/4;x.fillText(mb(v)+' MB',2,Y(v)+3);}
 x.fillText('0 s',40,H-5);x.fillText(Math.round(c.ts.at(-1))+' s',W-50,H-5);
});
</script>"""


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("sample")
    s.add_argument("out")
    s.add_argument("seconds", type=int)
    s.add_argument("interval", type=float)
    for name in ("capture", "start"):
        c = sub.add_parser(name)
        c.add_argument("--label", default="capture")
        c.add_argument("--seconds", type=int, default=60)
        c.add_argument("--interval", type=float, default=2)
        c.add_argument("--report", default="")
    f = sub.add_parser("fetch")
    f.add_argument("--label", default="capture")
    r = sub.add_parser("report")
    r.add_argument("csv", nargs="+")
    r.add_argument("-o", "--out", default="memprof-report.html")
    a = ap.parse_args()
    if a.cmd == "sample":
        sample(a.out, a.seconds, a.interval)
    elif a.cmd == "start":
        start(a.label, a.seconds, a.interval)
    elif a.cmd == "capture":
        start(a.label, a.seconds, a.interval)
        time.sleep(a.seconds + 5)
        for _ in range(20):
            try:
                dest = fetch(a.label)
                break
            except SystemExit:
                time.sleep(3)
        else:
            sys.exit("the capture did not finish")
        build_report([dest], a.report or "memprof-%s.html" % a.label)
    elif a.cmd == "fetch":
        fetch(a.label)
    else:
        build_report(a.csv, a.out)


if __name__ == "__main__":
    main()
