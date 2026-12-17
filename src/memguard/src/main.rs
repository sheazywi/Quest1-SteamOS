//! q1-memguard: when the headset runs out of memory, end the biggest app before everything freezes.
//!
//! Replaces src/memguard/q1_memguard.c, and carries its 2026-12-12 changes: thrash is judged on storage faults
//! (major faults less zram's reads) averaged over `THRASH_S` seconds at `THRASH_FAULTS` = 700 a second, the biggest
//! Steam UI renderer is the last resort when no app is left to end, and a pressure line goes to the kernel log
//! while memory is short. `mlockall` + `SCHED_FIFO`, `/dev/kmsg` logging and the app-first victim policy as before.

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};

/// Available memory below which the headset is considered low after `LOW_S` seconds.
const LOW_MB: i64 = 80;
const LOW_S: f64 = 2.0;
/// Available memory below which heavy storage faulting counts as thrashing.
const THRASH_MB: i64 = 200;
const THRASH_FAULTS: f64 = 700.0;
const THRASH_S: f64 = 3.0;
/// Smallest process worth ending.
const VICTIM_MIN_MB: i64 = 100;
/// Chromium marks its renderers 300 and up (browser 0, GPU and utility processes 200).
const RENDERER_MIN_ADJ: i32 = 300;
/// Minimum gap between pressure lines in the kernel log.
const PRESSURE_LOG_S: f64 = 10.0;
const POLL_MS: u64 = 500;
/// Samples in the storage fault average.
const WINDOW: usize = (THRASH_S as u64 * 1000 / POLL_MS) as usize;
/// Quiet time after ending a process (or finding no victim), in seconds.
const COOLDOWN_S: f64 = 10.0;

/// Writes lines to the kernel log (`/dev/kmsg`), falling back to stderr.
struct Logger {
    kmsg: Option<File>,
}

impl Logger {
    fn open() -> Self {
        let kmsg = OpenOptions::new().write(true).open("/dev/kmsg").ok();
        Self { kmsg }
    }

    fn say(&mut self, msg: &str) {
        let line = format!("<4>q1-memguard: {msg}\n");
        let bytes = line.as_bytes();
        let trimmed = &bytes[..bytes.len().min(511)];
        let wrote = self
            .kmsg
            .as_mut()
            .is_some_and(|f| f.write_all(trimmed).is_ok());
        if !wrote {
            eprintln!("q1-memguard: {msg}");
        }
    }
}

/// Parse the integer value following `key` in a `/proc` text blob, or `-1` if missing.
fn field(text: &str, key: &str) -> i64 {
    let Some(pos) = text.find(key) else {
        return -1;
    };
    let rest = text[pos + key.len()..].trim_start_matches([' ', '\t']);
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse::<i64>().unwrap_or(-1)
}

/// Reads up to `cap` bytes of a `/proc` file into a reused buffer.
fn read_into<'a>(path: &Path, buf: &'a mut Vec<u8>, cap: usize) -> Option<&'a str> {
    buf.clear();
    let f = File::open(path).ok()?;
    f.take(cap as u64).read_to_end(buf).ok()?;
    if buf.is_empty() {
        return None;
    }
    std::str::from_utf8(buf).ok()
}

/// Major faults that went to storage: all of them less zram's reads (decompressed in memory, microseconds).
/// With vm.page-cluster 0 a swap fault is one zram read, so the subtraction is exact.
fn storage_faults(majfault: i64, zram_root: &Path) -> i64 {
    let mut buf = Vec::with_capacity(256);
    let mut zr = 0;
    for i in 0..4 {
        let p = zram_root.join(format!("zram{i}/stat"));
        if let Some(t) = read_into(&p, &mut buf, 256) {
            zr += field(t, "").max(0);
        }
    }
    majfault - zr
}

fn is_app_exe(exe: &Path) -> bool {
    let s = exe.to_string_lossy();
    s.starts_with("/app/") || s.contains("/steamapps/")
}

fn is_app(proc_root: &Path, pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    fs::read_link(proc_root.join(pid.to_string()).join("exe"))
        .map(|p| is_app_exe(&p))
        .unwrap_or(false)
}

fn parse_name(status: &str) -> String {
    let Some(pos) = status.find("Name:") else {
        return "?".into();
    };
    let rest = status[pos + 5..].trim_start_matches([' ', '\t']);
    let end = rest.find('\n').unwrap_or(rest.len());
    let name = &rest[..end];
    if name.is_empty() {
        "?".into()
    } else {
        name.chars().take(63).collect()
    }
}

/// Find the app process with the highest VmRSS (>= `VICTIM_MIN_MB`).
/// When `children` is true, only consider app processes whose parent is also an app process.
fn biggest_app(
    proc_root: &Path,
    children: bool,
    status_buf: &mut Vec<u8>,
) -> Option<(i32, i64, String)> {
    let entries = fs::read_dir(proc_root).ok()?;
    let mut best: Option<(i32, i64, String)> = None;
    let mut best_kb = VICTIM_MIN_MB << 10;

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else {
            continue;
        };
        if !s.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(pid) = s.parse::<i32>() else {
            continue;
        };
        let status_path = proc_root.join(s).join("status");
        let Some(status) = read_into(&status_path, status_buf, 4096) else {
            continue;
        };
        let kb = field(status, "VmRSS:");
        if kb <= best_kb || !is_app(proc_root, pid) {
            continue;
        }
        if children {
            let ppid = field(status, "PPid:") as i32;
            if !is_app(proc_root, ppid) {
                continue;
            }
        }
        best_kb = kb;
        best = Some((pid, kb >> 10, parse_name(status)));
    }
    best
}

/// The last resort: the biggest of Steam's UI renderers (a steamwebhelper that Chromium marks to be ended first),
/// >= `VICTIM_MIN_MB`. Steam loads it again by itself. Steam, SteamVR, Monado and the system are never ended.
fn biggest_renderer(proc_root: &Path, status_buf: &mut Vec<u8>) -> Option<(i32, i64, String)> {
    let entries = fs::read_dir(proc_root).ok()?;
    let mut best: Option<(i32, i64, String)> = None;
    let mut best_kb = VICTIM_MIN_MB << 10;
    let mut adj_buf = Vec::with_capacity(32);
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else {
            continue;
        };
        if !s.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(pid) = s.parse::<i32>() else {
            continue;
        };
        let Some(status) = read_into(&proc_root.join(s).join("status"), status_buf, 4096) else {
            continue;
        };
        if !status.starts_with("Name:\tsteamwebhelper\n") {
            continue;
        }
        let kb = field(status, "VmRSS:");
        if kb <= best_kb {
            continue;
        }
        let adj = read_into(&proc_root.join(s).join("oom_score_adj"), &mut adj_buf, 32)
            .and_then(|t| t.trim().parse::<i32>().ok())
            .unwrap_or(0);
        if adj < RENDERER_MIN_ADJ {
            continue;
        }
        best_kb = kb;
        best = Some((pid, kb >> 10, "steamwebhelper (Steam's UI renderer)".into()));
    }
    best
}

/// Memory pressure state: how long available memory has stayed low, how long it has been
/// thrashing, and the slide of storage-fault samples used to compute the fault rate.
#[derive(Default)]
struct PressureState {
    low_since: Option<f64>,
    thrash_since: Option<f64>,
    quiet_until: f64,
    /// (time, storage faults) of the last `WINDOW` samples, as a ring.
    window: Vec<(f64, i64)>,
    /// Total samples ever pushed (index into the ring is `n % WINDOW`).
    n: usize,
}

impl PressureState {
    fn new(_now: f64) -> Self {
        Self::default()
    }

    /// Storage faults a second over the last `THRASH_S` seconds (a thrash comes in bursts: 0.5 s samples dip).
    /// Zero until the window is full.
    fn push(&mut self, t: f64, faults: i64) -> f64 {
        if self.window.len() < WINDOW {
            self.window.push((t, 0));
        }
        let old = if self.n >= WINDOW { self.n % WINDOW } else { 0 };
        let rate = match self.window.get(old) {
            Some(&(t0, f0)) if self.n > 0 && t > t0 => (faults - f0) as f64 / (t - t0),
            _ => 0.0,
        };
        self.window[self.n % WINDOW] = (t, faults);
        self.n += 1;
        rate
    }

    /// Update with a new sample and return `(should_act, storage_fault_rate_per_s)`.
    fn update(&mut self, t: f64, avail_mb: i64, faults: i64) -> (bool, f64) {
        let rate = self.push(t, faults);

        self.low_since = if avail_mb < LOW_MB {
            Some(self.low_since.unwrap_or(t))
        } else {
            None
        };
        self.thrash_since = if avail_mb < THRASH_MB {
            Some(self.thrash_since.unwrap_or(t))
        } else {
            None
        };

        let low = self.low_since.is_some_and(|s| t - s >= LOW_S);
        let thrash = self.thrash_since.is_some_and(|s| t - s >= THRASH_S)
            && self.n >= WINDOW
            && rate >= THRASH_FAULTS;
        let act = (low || thrash) && t >= self.quiet_until;
        (act, rate)
    }

    fn note_kill(&mut self, t: f64) {
        self.low_since = None;
        self.thrash_since = None;
        self.quiet_until = t + COOLDOWN_S;
    }

    fn note_no_victim(&mut self, t: f64) {
        self.quiet_until = t + COOLDOWN_S;
    }
}

/// Memory is short enough to leave a line in the kernel log (pstore keeps it over a freeze).
fn pressure_worth_a_line(avail_mb: i64, rate: f64) -> bool {
    avail_mb < THRASH_MB * 3 / 4 || (avail_mb < 2 * THRASH_MB && rate >= THRASH_FAULTS / 2.0)
}

fn main() {
    let mut log = Logger::open();
    unsafe {
        if libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE) != 0 {
            log.say("mlockall failed, running anyway");
        }
        let sp = libc::sched_param { sched_priority: 1 };
        libc::sched_setscheduler(0, libc::SCHED_FIFO, &sp);
    }

    log.say(&format!(
        "watching: MemAvailable under {LOW_MB} MB for {LOW_S:.0} s, or under {THRASH_MB} MB with {THRASH_FAULTS:.0} storage faults/s for {THRASH_S:.0} s"
    ));

    let start = Instant::now();
    let mut state = PressureState::new(0.0);
    let mut meminfo = Vec::with_capacity(4096);
    let mut vmstat = Vec::with_capacity(16384);
    let mut status_buf = Vec::with_capacity(4096);
    let mut nothing_logged = false;
    let mut logged_at = f64::NEG_INFINITY;
    let proc_root = Path::new("/proc");

    loop {
        thread::sleep(Duration::from_millis(POLL_MS));
        let Some(mi) = read_into(Path::new("/proc/meminfo"), &mut meminfo, 4096) else {
            continue;
        };
        let avail_mb = field(mi, "MemAvailable:") >> 10;
        let Some(vs) = read_into(Path::new("/proc/vmstat"), &mut vmstat, 16384) else {
            continue;
        };
        let faults = storage_faults(field(vs, "\npgmajfault "), Path::new("/sys/block"));
        let t = start.elapsed().as_secs_f64();

        let (act, rate) = state.update(t, avail_mb, faults);
        if pressure_worth_a_line(avail_mb, rate) && t - logged_at >= PRESSURE_LOG_S {
            let used = field(mi, "SwapTotal:") - field(mi, "SwapFree:");
            log.say(&format!(
                "pressure: {avail_mb} MB available, swap {} MB used, {rate:.0} storage faults/s ({THRASH_S:.0} s average)",
                used >> 10
            ));
            logged_at = t;
        }
        if !act {
            continue;
        }

        let victim = biggest_app(proc_root, true, &mut status_buf)
            .or_else(|| biggest_app(proc_root, false, &mut status_buf))
            .or_else(|| biggest_renderer(proc_root, &mut status_buf));

        let Some((pid, mb, comm)) = victim else {
            if !nothing_logged {
                nothing_logged = true;
                log.say(&format!(
                    "{avail_mb} MB available, {rate:.0} storage faults/s: nothing of {VICTIM_MIN_MB} MB or more to end"
                ));
            }
            state.note_no_victim(t);
            continue;
        };

        nothing_logged = false;
        // SAFETY: pid is a positive process ID read from /proc.
        if unsafe { libc::kill(pid, libc::SIGKILL) } == 0 {
            log.say(&format!(
                "{avail_mb} MB available, {rate:.0} storage faults/s: ended {comm} (pid {pid}, {mb} MB resident)"
            ));
        }
        state.note_kill(t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn proc_field_parsing() {
        let mi = "MemTotal:        3800000 kB\nMemFree:          120000 kB\nMemAvailable:     262144 kB\n";
        assert_eq!(field(mi, "MemAvailable:") >> 10, 256);
        assert_eq!(field(mi, "Missing:"), -1);
        let vs = "pgfault 100\npgmajfault 4321\npgfree 9\n";
        assert_eq!(field(vs, "\npgmajfault "), 4321);
    }

    #[test]
    fn app_exe_classification() {
        assert!(is_app_exe(Path::new("/app/extra/chrome")));
        assert!(is_app_exe(Path::new(
            "/home/steamos/.local/share/Steam/steamapps/common/Game/game"
        )));
        assert!(!is_app_exe(Path::new("/usr/bin/steam")));
        assert!(!is_app_exe(Path::new("/opt/monado/bin/monado-service")));
    }

    #[test]
    fn pressure_triggers_and_cooldown() {
        let mut st = PressureState::new(0.0);
        // Sustained low memory for LOW_S (2 s) triggers.
        assert!(!st.update(0.5, 70, 100).0);
        assert!(!st.update(1.5, 70, 100).0);
        assert!(st.update(2.5, 70, 100).0);
        st.note_kill(2.5);
        // Cooldown suppresses kills for 10 s.
        assert!(!st.update(5.0, 40, 100).0);
        assert!(!st.update(8.0, 40, 100).0);
        // Thrashing: under THRASH_MB for THRASH_S with >= 700 storage faults/s averaged over THRASH_S.
        let mut st = PressureState::new(0.0);
        let mut f = 0;
        let mut acted_at = None;
        for i in 0..20 {
            let t = 20.0 + i as f64 * 0.5;
            f += 450; // 900 faults/s
            if st.update(t, 150, f).0 {
                acted_at = Some(t);
                break;
            }
        }
        // needs the full window (3 s) under THRASH_MB, so not before 3 s in
        assert!(
            acted_at.is_some_and(|t| t >= 23.0 && t <= 24.0),
            "{acted_at:?}"
        );
        // Plenty of memory: never, whatever the faults.
        let mut st = PressureState::new(0.0);
        let mut f = 0;
        for i in 0..40 {
            f += 5000;
            assert!(!st.update(i as f64 * 0.5, 400, f).0);
        }
        // Under THRASH_MB but quiet storage (600 faults/s): not a thrash.
        let mut st = PressureState::new(0.0);
        let mut f = 0;
        for i in 0..40 {
            f += 300;
            assert!(!st.update(i as f64 * 0.5, 150, f).0);
        }
    }

    #[test]
    fn zram_reads_are_not_storage_faults() {
        let dir = std::env::temp_dir().join(format!("q1-memguard-zram-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("zram0")).unwrap();
        fs::write(dir.join("zram0/stat"), "    1500        0    12000        0      200        0     1600        0        0        0        0\n").unwrap();
        assert_eq!(storage_faults(2000, &dir), 500);
        assert_eq!(storage_faults(2000, Path::new("/nonexistent")), 2000);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn renderer_last_resort_picks_only_marked_steamwebhelper() {
        let dir = std::env::temp_dir().join(format!("q1-memguard-rend-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (pid, name, kb, adj) in [
            (10, "steamwebhelper", 400_000, "0"), // the browser process: never
            (11, "steamwebhelper", 300_000, "300"), // a renderer
            (12, "steamwebhelper", 200_000, "300"), // a smaller renderer
            (13, "steam", 900_000, "300"),        // Steam itself: never
            (14, "steamwebhelper", 50_000, "300"), // too small
        ] {
            let d = dir.join(pid.to_string());
            fs::create_dir_all(&d).unwrap();
            fs::write(
                d.join("status"),
                format!("Name:\t{name}\nPPid:\t1\nVmRSS:\t{kb} kB\n"),
            )
            .unwrap();
            fs::write(d.join("oom_score_adj"), format!("{adj}\n")).unwrap();
        }
        let mut buf = Vec::with_capacity(4096);
        let v = biggest_renderer(&dir, &mut buf).unwrap();
        assert_eq!((v.0, v.1), (11, 292));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pressure_lines() {
        assert!(pressure_worth_a_line(140, 0.0));
        assert!(!pressure_worth_a_line(160, 0.0)); // a stream with the dashboard dips here, no line
        assert!(pressure_worth_a_line(300, 400.0));
        assert!(!pressure_worth_a_line(300, 100.0));
    }

    #[test]
    fn victim_prefers_app_children_and_ignores_system() {
        let dir = std::env::temp_dir().join(format!("q1-memguard-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        // System process (huge RSS, must never be picked).
        fs::create_dir_all(dir.join("100")).unwrap();
        fs::write(
            dir.join("100/status"),
            "Name:\tmonado-service\nPPid:\t1\nVmRSS:\t900000 kB\n",
        )
        .unwrap();
        symlink("/opt/monado/bin/monado-service", dir.join("100/exe")).unwrap();
        // Browser parent (300 MB).
        fs::create_dir_all(dir.join("200")).unwrap();
        fs::write(
            dir.join("200/status"),
            "Name:\tchrome\nPPid:\t1\nVmRSS:\t307200 kB\n",
        )
        .unwrap();
        symlink("/app/bin/chrome", dir.join("200/exe")).unwrap();
        // Browser tab child (150 MB, should be picked before parent when children=true).
        fs::create_dir_all(dir.join("201")).unwrap();
        fs::write(
            dir.join("201/status"),
            "Name:\tchrome-tab\nPPid:\t200\nVmRSS:\t153600 kB\n",
        )
        .unwrap();
        symlink("/app/bin/chrome", dir.join("201/exe")).unwrap();

        let mut buf = Vec::with_capacity(4096);
        let child = biggest_app(&dir, true, &mut buf);
        assert_eq!(child, Some((201, 150, "chrome-tab".into())));
        let any = biggest_app(&dir, false, &mut buf);
        assert_eq!(any, Some((200, 300, "chrome".into())));
        let _ = fs::remove_dir_all(&dir);
    }
}
