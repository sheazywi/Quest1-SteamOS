//! q1-memguard: when the headset runs out of memory, end the biggest app before everything freezes.
//!
//! Replaces src/memguard/q1_memguard.c while preserving the exact thresholds, `mlockall` +
//! `SCHED_FIFO` real-time scheduling, `/dev/kmsg` logging, and app-only victim policy.

use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};

const LOW_MB: i64 = 80;
const LOW_S: f64 = 2.0;
const THRASH_MB: i64 = 200;
const THRASH_FAULTS: f64 = 2000.0;
const THRASH_S: f64 = 3.0;
const VICTIM_MIN_MB: i64 = 100;
const POLL_MS: u64 = 500;
const COOLDOWN_S: f64 = 10.0;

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

fn read_into<'a>(path: &Path, buf: &'a mut Vec<u8>, cap: usize) -> Option<&'a str> {
    buf.clear();
    let f = File::open(path).ok()?;
    f.take(cap as u64).read_to_end(buf).ok()?;
    if buf.is_empty() {
        return None;
    }
    std::str::from_utf8(buf).ok()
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
fn biggest_app(proc_root: &Path, children: bool, status_buf: &mut Vec<u8>) -> Option<(i32, i64, String)> {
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

#[derive(Default)]
struct PressureState {
    low_since: Option<f64>,
    thrash_since: Option<f64>,
    quiet_until: f64,
    last_t: f64,
    last_faults: Option<i64>,
}

impl PressureState {
    fn new(now: f64) -> Self {
        Self {
            last_t: now,
            ..Default::default()
        }
    }

    /// Update with a new sample and return `(should_act, fault_rate_per_s)`.
    fn update(&mut self, t: f64, avail_mb: i64, faults: i64) -> (bool, f64) {
        let rate = match self.last_faults {
            Some(prev) if t > self.last_t => (faults - prev) as f64 / (t - self.last_t),
            _ => 0.0,
        };
        self.last_faults = Some(faults);
        self.last_t = t;

        self.low_since = if avail_mb < LOW_MB {
            Some(self.low_since.unwrap_or(t))
        } else {
            None
        };
        self.thrash_since = if avail_mb < THRASH_MB && rate >= THRASH_FAULTS {
            Some(self.thrash_since.unwrap_or(t))
        } else {
            None
        };

        let low = self.low_since.is_some_and(|s| t - s >= LOW_S);
        let thrash = self.thrash_since.is_some_and(|s| t - s >= THRASH_S);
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
        "watching: MemAvailable under {LOW_MB} MB for {LOW_S:.0} s, or under {THRASH_MB} MB with {THRASH_FAULTS:.0} major faults/s for {THRASH_S:.0} s"
    ));

    let start = Instant::now();
    let mut state = PressureState::new(0.0);
    let mut meminfo = Vec::with_capacity(4096);
    let mut vmstat = Vec::with_capacity(16384);
    let mut status_buf = Vec::with_capacity(4096);
    let mut nothing_logged = false;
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
        let faults = field(vs, "\npgmajfault ");
        let t = start.elapsed().as_secs_f64();

        let (act, rate) = state.update(t, avail_mb, faults);
        if !act {
            continue;
        }

        let victim = biggest_app(proc_root, true, &mut status_buf)
            .or_else(|| biggest_app(proc_root, false, &mut status_buf));

        let Some((pid, mb, comm)) = victim else {
            if !nothing_logged {
                nothing_logged = true;
                log.say(&format!(
                    "{avail_mb} MB available, {rate:.0} major faults/s: no app of {VICTIM_MIN_MB} MB or more to end"
                ));
            }
            state.note_no_victim(t);
            continue;
        };

        nothing_logged = false;
        // SAFETY: pid is a positive process ID read from /proc.
        if unsafe { libc::kill(pid, libc::SIGKILL) } == 0 {
            log.say(&format!(
                "{avail_mb} MB available, {rate:.0} major faults/s: ended {comm} (pid {pid}, {mb} MB resident)"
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
        assert!(is_app_exe(Path::new("/home/steamos/.local/share/Steam/steamapps/common/Game/game")));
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
        // Thrashing under THRASH_MB with >= 2000 major faults/s for 3 s triggers after cooldown.
        assert!(!st.update(13.0, 150, 1000).0);
        assert!(!st.update(14.0, 150, 3500).0);
        assert!(!st.update(15.0, 150, 6000).0);
        assert!(!st.update(16.0, 150, 8500).0);
        assert!(st.update(17.0, 150, 11000).0);
    }

    #[test]
    fn victim_prefers_app_children_and_ignores_system() {
        let dir = std::env::temp_dir().join(format!("q1-memguard-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        // System process (huge RSS, must never be picked).
        fs::create_dir_all(dir.join("100")).unwrap();
        fs::write(dir.join("100/status"), "Name:\tmonado-service\nPPid:\t1\nVmRSS:\t900000 kB\n").unwrap();
        symlink("/opt/monado/bin/monado-service", dir.join("100/exe")).unwrap();
        // Browser parent (300 MB).
        fs::create_dir_all(dir.join("200")).unwrap();
        fs::write(dir.join("200/status"), "Name:\tchrome\nPPid:\t1\nVmRSS:\t307200 kB\n").unwrap();
        symlink("/app/bin/chrome", dir.join("200/exe")).unwrap();
        // Browser tab child (150 MB, should be picked before parent when children=true).
        fs::create_dir_all(dir.join("201")).unwrap();
        fs::write(dir.join("201/status"), "Name:\tchrome-tab\nPPid:\t200\nVmRSS:\t153600 kB\n").unwrap();
        symlink("/app/bin/chrome", dir.join("201/exe")).unwrap();

        let mut buf = Vec::with_capacity(4096);
        let child = biggest_app(&dir, true, &mut buf);
        assert_eq!(child, Some((201, 150, "chrome-tab".into())));
        let any = biggest_app(&dir, false, &mut buf);
        assert_eq!(any, Some((200, 300, "chrome".into())));
        let _ = fs::remove_dir_all(&dir);
    }
}
