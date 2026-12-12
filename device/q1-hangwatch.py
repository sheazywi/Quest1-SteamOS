#!/usr/bin/python3
"""q1-hangwatch: log what blocks the headset, into the kernel log (kept across a reboot in pstore's console-ramoops,
which an Android `adb bugreport` shows as LAST KMSG).

The kernel has neither the hung task detector nor the lockup detector. On 2026-11-08 the headset stopped answering
SSH for 35 min while Monado and journald kept running, then froze when the panels came on, and nothing in the log said
why. Every 5 s this reads /proc and writes to /dev/kmsg only when something is wrong:
  - a user thread in uninterruptible sleep (D) in two samples in a row: its kernel stack (once per thread and
    minute; kernel threads are left out, many of them idle in D);
  - a real-time thread that used more than 80 % of a CPU over the last interval (a spinning RT thread starves the
    per-CPU kworkers of its CPU, and anything waiting for them hangs);
  - a heartbeat once a minute: load, available memory, swap in/out pages a second.
It runs SCHED_FIFO 1 (above every normal thread, below the display, tracking and audio threads: a scan takes 30-60 ms)
with its memory locked, so it still runs when normal threads starve it or the disk stalls; it costs
~1 % of a CPU.
"""
import ctypes, os, threading, time

INTERVAL = 5.0
HZ = os.sysconf("SC_CLK_TCK")
SCAN_SLICE = 0.004

libc = ctypes.CDLL(None, use_errno=True)
# Locked memory stays in RAM for good, so keep it small (2026-12-04: 48 MB locked, measured in /proc/<pid>/smaps): the
# stack readers' threads had glibc's 8 MB stacks (all locked by MCL_FUTURE, and glibc keeps a finished thread's stack
# for the next), and each thread its own malloc arena. One arena, and stacks of 256 KiB (a reader only reads a file).
libc.mallopt(-8, 1)  # M_ARENA_MAX
threading.stack_size(256 * 1024)
libc.mlockall(3)  # MCL_CURRENT | MCL_FUTURE
try:
    os.sched_setscheduler(0, os.SCHED_FIFO, os.sched_param(1))
except OSError:
    pass

kmsg = os.open("/dev/kmsg", os.O_WRONLY)


def log(msg):
    for line in msg.splitlines():
        try:
            os.write(kmsg, (("<4>q1hang: " + line)[:900] + "\n").encode())
        except OSError:
            pass


def read(path):
    try:
        with open(path, "rb") as f:
            return f.read().decode(errors="replace")
    except OSError:
        return ""


_stuck = []


def read_stack(path):
    """/proc/<pid>/task/<tid>/stack takes the task's exec lock: a task blocked in execve on a page from a stalled disk
    holds it, and a plain read would hang this loop too (2026-11-08). Read it in a helper thread, give up after 0.3 s."""
    global _stuck
    _stuck = [t for t in _stuck if t.is_alive()]
    if len(_stuck) >= 8:
        return "(not read: earlier reads still blocked)"
    box = []
    t = threading.Thread(target=lambda: box.append(read(path)), daemon=True)
    t.start()
    t.join(0.3)
    if box:
        return box[0]
    _stuck.append(t)
    return "(not readable: the task holds its exec lock)"


def threads():
    """The threads the checks look at: user threads in D, and real-time threads. A scan reads ~1070 stat files; kept
    as bytes, and only those threads parsed further (2026-12-05): 15.3 -> 11.7 ms of CPU a second with the headset idle
    (schedstat, 60 s each, same boot; 50 -> 28-31 ms a scan in a loop on a busy big core), time this
    real-time thread takes from everything else at once every INTERVAL."""
    out = {}
    # A FIFO task cannot yield to normal work with sched_yield(). Sleep briefly
    # between chunks instead. Keep every thread in the scan, including the
    # per-thread stat path for process leaders (the process total differs).
    deadline = time.monotonic() + SCAN_SLICE
    for pid in os.listdir("/proc"):
        if not pid.isdigit():
            continue
        base = "/proc/" + pid + "/task/"
        try:
            tids = os.listdir(base)
        except OSError:
            continue
        for tid in tids:
            if time.monotonic() >= deadline:
                # 2026-12-12: a 1 ms pause more than doubled scan CPU time
                # on the Quest at idle. A 50 us pause kept it near baseline.
                time.sleep(0.00005)
                deadline = time.monotonic() + SCAN_SLICE
            try:
                fd = os.open(base + tid + "/stat", os.O_RDONLY)
                try:
                    s = os.read(fd, 1024)
                finally:
                    os.close(fd)
            except OSError:
                continue
            r = s.rfind(b")")
            if r < 0:
                continue
            f = s[r + 2:].split()
            # f[0] = state (field 3); flags 9, utime 14, stime 15, processor 39, rt_priority 40, policy 41.
            # Kernel threads (PF_KTHREAD) are left out of the D check: many idle in uninterruptible sleep.
            state, rt = f[0], f[38] in (b"1", b"2")
            if state == b"D" and int(f[6]) & 0x00200000:
                state = b"S"
            if state != b"D" and not rt:
                continue
            out[int(tid)] = (s[s.find(b"(") + 1:r].decode(errors="replace"), state.decode(), int(f[11]) + int(f[12]),
                             int(f[36]), int(f[37]), int(f[38]), int(pid))
    return out


def vm():
    v = {}
    for line in read("/proc/vmstat").splitlines():
        k, _, n = line.partition(" ")
        if k in ("pswpin", "pswpout"):
            v[k] = int(n)
    for line in read("/proc/meminfo").splitlines():
        if line.startswith("MemAvailable:"):
            v["avail"] = int(line.split()[1]) // 1024
    return v


def meminfo():
    """The few /proc/meminfo fields that tell a memory freeze's story, in MB."""
    m = {}
    for line in read("/proc/meminfo").splitlines():
        k, _, rest = line.partition(":")
        if k in ("MemAvailable", "MemFree", "Cached", "Dirty", "Writeback", "Shmem", "SwapTotal", "SwapFree"):
            m[k] = int(rest.split()[0]) // 1024
    return m


def top_rss(n=4):
    """The n processes with the most resident memory (pages from /proc/<pid>/statm; names from comm)."""
    page = os.sysconf("SC_PAGE_SIZE")
    big = []
    for pid in os.listdir("/proc"):
        if not pid.isdigit():
            continue
        f = read("/proc/%s/statm" % pid).split()
        if len(f) >= 2:
            big.append((int(f[1]) * page // 1048576, pid))
    big.sort(reverse=True)
    return ", ".join("%s %d MB" % (read("/proc/%s/comm" % p).strip(), mb) for mb, p in big[:n])


# Below this much available memory the one-minute heartbeat is too slow to tell how a freeze came (2026-12-08: Steam
# staging 1.1 GB of a compatibility tool and a game's download, the headset went down within minutes and nothing
# survived to say which process grew): every beat then, with the numbers that matter and the biggest processes.
PRESSURE_MB = 500

next_scan = time.monotonic() + INTERVAL
prev, prev_t, prev_vm = threads(), time.monotonic(), vm()
reported = {}
last_beat = 0.0
log("started")
while True:
    time.sleep(max(0, next_scan - time.monotonic()))
    next_scan = time.monotonic() + INTERVAL
    cur, now = threads(), time.monotonic()
    dt = now - prev_t
    for tid, (comm, state, ticks, cpu, rtprio, policy, pid) in cur.items():
        p = prev.get(tid)
        if not p:
            continue
        if state == "D" and p[1] == "D" and now - reported.get(tid, -1e9) > 60:
            reported[tid] = now
            stack = read_stack("/proc/%d/task/%d/stack" % (pid, tid)).replace("\n", " | ")
            log("D for >%.0f s: %s pid %d tid %d wchan %s: %s" %
                (dt, comm, pid, tid, read("/proc/%d/task/%d/wchan" % (pid, tid)), stack))
        if policy in (1, 2):
            use = (ticks - p[2]) / HZ / dt
            if use > 0.8:
                log("RT thread %s pid %d tid %d (%s %d, cpu %d) ran %.0f %% of a CPU over %.0f s" %
                    (comm, pid, tid, "FIFO" if policy == 1 else "RR", rtprio, cpu, use * 100, dt))
    if now - last_beat >= 60:
        v = vm()
        log("load %s, available %d MB, swap in %.0f out %.0f pages/s" %
            (" ".join(read("/proc/loadavg").split()[:3]), v.get("avail", 0),
             (v.get("pswpin", 0) - prev_vm.get("pswpin", 0)) / max(now - last_beat, 1),
             (v.get("pswpout", 0) - prev_vm.get("pswpout", 0)) / max(now - last_beat, 1)) if last_beat else
            "load %s, available %d MB" % (" ".join(read("/proc/loadavg").split()[:3]), v.get("avail", 0)))
        prev_vm, last_beat = v, now
    m = meminfo()
    # One check per scan. Comparing completion times to INTERVAL skipped every
    # other sample when a scan finished even slightly sooner than its predecessor.
    if m.get("MemAvailable", 1 << 30) < PRESSURE_MB:
        log("MEMORY avail %d MB free %d cached %d dirty %d writeback %d shmem %d swap used %d MB | %s" %
            (m.get("MemAvailable", 0), m.get("MemFree", 0), m.get("Cached", 0), m.get("Dirty", 0),
             m.get("Writeback", 0), m.get("Shmem", 0), m.get("SwapTotal", 0) - m.get("SwapFree", 0), top_rss()))
    reported = {t: r for t, r in reported.items() if t in cur}
    prev, prev_t = cur, now
