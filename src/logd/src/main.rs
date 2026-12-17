//! q1-logd: small replacement for Android's logd socket (`/dev/socket/logdw`).
//!
//! The tracking engine logs to Android's log socket. This daemon binds `/dev/socket/logdw`,
//! publishes controller battery levels and link state under `/run/q1track/`, appends map and
//! tracking lines to `/var/log/quest1-map.log`, and forwards other messages to stderr with a
//! per-tag rate limit.

use regex::Regex;
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    os::unix::{fs::PermissionsExt, net::UnixDatagram},
    path::Path,
    sync::LazyLock,
    time::{Duration, Instant},
};

const RUN: &str = "/run/q1track";
const LOG: &str = "/var/log/quest1-map.log";
/// Android log priority letters by numeric priority minus 2 (VERBOSE..FATAL).
const PRIO: &str = "VDIWEF";
/// Tracking messages counted into a periodic summary: needle in the message, its label.
const SUMMARY: [(&str, &str); 3] = [
    ("Map tracking did not run", "map tracking did not run"),
    ("Performing big search", "big searches"),
    ("Perceptual HM", "3DoF fallback delays"),
];

macro_rules! pattern {
    ($s:literal) => {
        LazyLock::new(|| Regex::new($s).unwrap())
    };
}

static MAP: LazyLock<Regex> = pattern!(
    r"Map Context|map context|[Mm]ap tracking|promoted|demoted|[Rr]elocaliz|MapDB|placeAnchor|persistAnchor|loadMap|removeAllMaps|Anchor(Import|Export)|[Mm]ap ?[Ss]aver|Rejecting map|Skipping map building|Evicting|Submaps in Vio|[Pp]ose difference|Localization took|isRelocalizing|NoTracking|All submaps|Active map exists|no longer in the map|Cannot find .* anchor|Removing LRU|Saving current active map|Map valid|map building"
);
static CONTROL: LazyLock<Regex> = pattern!(
    r"Syncboss input|stateChangeNotifierFunc|preparePairedControllerInfo|ControllerTrackingGlue|handleDevice(Connected|Disconnected)"
);
static INPUT: LazyLock<Regex> =
    pattern!(r"Syncboss input ([0-9a-f]{16}) hardware type \d+, subtype ([12]), revision ?(\S*)");
static CACHE: LazyLock<Regex> =
    pattern!(r"(?s)id\s*:\s*([0-9a-f]{8})[0-9a-f]{8}\b.*?battery state\s*:\s*(\d+)%");
static CHANGE: LazyLock<Regex> =
    pattern!(r"Controller ([0-9a-f]{8})\w* battery level changed: \d+% -> (\d+)%");
static DEAD: LazyLock<Regex> =
    pattern!(r"\[[lr]con \(\s*\w+\) ([0-9a-f]{8})\w*\].*-> paired_dead_battery");
static COUNT: LazyLock<Regex> = pattern!(r"\[Throttled count=(\d+)\]");

/// Current local time as "YYYY-MM-DD HH:MM:SS".
fn stamp() -> String {
    let mut tm = std::mem::MaybeUninit::uninit();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let t = unsafe {
        if libc::localtime_r(&now, tm.as_mut_ptr()).is_null() {
            return String::new();
        }
        tm.assume_init()
    };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        1900 + t.tm_year,
        1 + t.tm_mon,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec
    )
}

/// Maximum log file size before it is rotated to `.log.1`.
const LOG_ROTATE_BYTES: u64 = 4 * 1024 * 1024;

fn append(path: &Path, line: &str) -> io::Result<()> {
    if fs::metadata(path).is_ok_and(|s| s.len() > LOG_ROTATE_BYTES) {
        let _ = fs::rename(path, path.with_extension("log.1"));
    }
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    f.write_all(format!("{} {line}\n", stamp()).as_bytes())
}

type Table = BTreeMap<String, String>;

/// Writes `id val` into the `name` table file atomically, if the value changed.
fn publish(root: &Path, name: &str, table: &mut Table, id: &str, val: String) -> io::Result<()> {
    if table.get(id) == Some(&val) {
        return Ok(());
    }
    fs::create_dir_all(root)?;
    let tmp = root.join(format!("{name}.tmp"));
    let mut out = String::new();
    for (k, v) in table.iter() {
        if k != id {
            out.push_str(&format!("{k} {v}\n"));
        }
    }
    out.push_str(&format!("{id} {val}\n"));
    fs::write(&tmp, out)?;
    fs::rename(tmp, root.join(name))?;
    table.insert(id.into(), val);
    Ok(())
}

/// Minimum seconds of one tag's message that are forwarded before repeats are dropped.
const WINDOW_SECS: u64 = 10;
/// Maximum messages forwarded per tag per window.
const WINDOW_MAX_LINES: u32 = 20;
/// Maximum number of tags tracked at once.
const MAX_TAGS: usize = 512;
/// Period after which the summary counters are written to the log and reset.
const SUMMARY_PERIOD_SECS: u64 = 60;

#[derive(Default)]
struct State {
    levels: Table,
    controls: Table,
    summary: BTreeMap<&'static str, u64>,
    since: Option<Instant>,
    /// Per tag: (window start, messages forwarded, messages dropped).
    windows: BTreeMap<String, (Instant, u32, u64)>,
    minimum: u8,
}

impl State {
    fn handle(&mut self, d: &[u8], now: Instant, root: &Path, log: &Path) {
        // Android logd datagram: 11 bytes of header, then priority, NUL-terminated tag,
        // NUL-terminated message.
        let Some((&priority, rest)) = d.get(11..).and_then(|d| d.split_first()) else {
            return;
        };
        if rest.is_empty() {
            return;
        }
        let mut fields = rest.split(|b| *b == 0);
        let tag = String::from_utf8_lossy(fields.next().unwrap_or_default());
        let msg = String::from_utf8_lossy(fields.next().unwrap_or_default());
        let message = msg.as_ref();
        if tag.starts_with("SyncBoss") && message.contains("batter") {
            if let Some(c) = CACHE
                .captures(message)
                .or_else(|| CHANGE.captures(message))
                .or_else(|| DEAD.captures(message))
            {
                let pct = c.get(2).map_or("0", |x| x.as_str());
                if let Ok(level @ 0..=100) = pct.parse::<u8>() {
                    let _ = publish(
                        root,
                        "ctlbattery",
                        &mut self.levels,
                        &c[1],
                        level.to_string(),
                    );
                }
            }
        }
        if message.contains("Syncboss input") {
            if let Some(c) = INPUT.captures(message) {
                let _ = publish(
                    root,
                    "controllers",
                    &mut self.controls,
                    &c[1],
                    format!("{} {}", &c[2], u8::from(!c[3].is_empty())),
                );
            }
        }
        if let Some(event) = CONTROL.find(message) {
            eprintln!("controller event: {}", event.as_str());
            return;
        }
        if self
            .since
            .is_some_and(|s| now.duration_since(s).as_secs() >= SUMMARY_PERIOD_SECS)
        {
            let text = self
                .summary
                .iter()
                .map(|(k, v)| format!("{k} {v}"))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = append(
                log,
                &format!(
                    "fakelogd: last {:.0} s: {text}",
                    now.duration_since(self.since.take().unwrap()).as_secs_f64()
                ),
            );
            self.summary.clear();
        }
        if let Some((_, label)) = SUMMARY.iter().find(|(k, _)| message.contains(k)) {
            self.since.get_or_insert(now);
            let n = COUNT
                .captures(message)
                .and_then(|c| c[1].parse::<u64>().ok())
                .unwrap_or(0);
            let v = self.summary.entry(label).or_default();
            *v = v.saturating_add(n.saturating_add(1));
            return;
        }
        let level_char = priority
            .checked_sub(2)
            .and_then(|i| PRIO.as_bytes().get(i as usize))
            .copied()
            .unwrap_or(b'?') as char;
        if MAP.is_match(message) {
            let _ = append(log, &format!("{level_char}/{tag}: {}", message.trim_end()));
            return;
        }
        if priority < self.minimum {
            return;
        }
        if self.windows.len() >= MAX_TAGS {
            self.windows
                .retain(|_, w| now.duration_since(w.0).as_secs() < WINDOW_SECS);
        }
        if self.windows.len() >= MAX_TAGS && !self.windows.contains_key(tag.as_ref()) {
            return;
        }
        if !self.windows.contains_key(tag.as_ref()) {
            self.windows.insert(tag.to_string(), (now, 0, 0));
        }
        let window = self.windows.get_mut(tag.as_ref()).unwrap();
        if now.duration_since(window.0).as_secs() >= WINDOW_SECS {
            if window.2 > 0 {
                eprintln!("fakelogd: {} lines dropped", window.2);
            }
            *window = (now, 0, 0);
        }
        if window.1 >= WINDOW_MAX_LINES {
            window.2 += 1;
            return;
        }
        window.1 += 1;
        eprintln!("{level_char}/{tag}: {}", message.trim_end());
    }
}

fn load_table(name: &str, width: usize) -> Table {
    fs::read_to_string(Path::new(RUN).join(name))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(id, _)| id.len() == width && id.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|(id, value)| (id.to_string(), value.to_string()))
        .collect()
}

/// Maximum datagrams drained between sleeps.
const MAX_DATAGRAMS_PER_TICK: usize = 512;

fn main() -> io::Result<()> {
    let dir = Path::new("/dev/socket");
    fs::create_dir_all(dir)?;
    let path = dir.join("logdw.new");
    if path.exists() {
        fs::remove_file(&path)?
    }
    let sock = UnixDatagram::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o666))?;
    fs::rename(path, dir.join("logdw"))?;
    // FAKELOGD_LEVEL names the lowest priority forwarded (V..F); Android numeric priority
    // starts two higher (V=2).
    let minimum = std::env::var("FAKELOGD_LEVEL")
        .ok()
        .and_then(|s| s.chars().next())
        .and_then(|c| PRIO.find(c.to_ascii_uppercase()))
        .unwrap_or(3) as u8
        + 2;
    let mut state = State {
        minimum,
        levels: load_table("ctlbattery", 8),
        controls: load_table("controllers", 16),
        ..Default::default()
    };
    let mut buf = [0; 65536];
    loop {
        let n = sock.recv(&mut buf)?;
        let now = Instant::now();
        state.handle(&buf[..n], now, Path::new(RUN), Path::new(LOG));
        for _ in 1..MAX_DATAGRAMS_PER_TICK {
            let n = unsafe {
                libc::recv(
                    std::os::fd::AsRawFd::as_raw_fd(&sock),
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    libc::MSG_DONTWAIT,
                )
            };
            if n < 0 {
                break;
            }
            state.handle(&buf[..n as usize], now, Path::new(RUN), Path::new(LOG));
        }
        std::thread::sleep(Duration::from_millis(200))
    }
}

#[test]
fn datagrams() {
    let dir = std::env::temp_dir().join(format!("test-log-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let log = dir.join("map.log");
    let mut s = State {
        minimum: 5,
        ..Default::default()
    };
    let start = Instant::now();
    let mut send = |sec, pr, msg: &str| {
        let mut d = vec![0; 11];
        d.push(pr);
        d.extend_from_slice(b"SyncBoss\0");
        d.extend_from_slice(msg.as_bytes());
        d.push(0);
        s.handle(&d, start + Duration::from_secs(sec), &dir, &log);
    };
    let id = "0".repeat(16);
    send(
        0,
        4,
        &format!("Syncboss input {id} hardware type 1, subtype 2, revision 1"),
    );
    assert!(fs::read_to_string(dir.join("controllers"))
        .unwrap()
        .ends_with(" 2 1\n"));
    for (msg, want) in [
        (format!("id : {id}\nbattery state : 65%"), 65),
        (
            format!("Controller {id} battery level changed: 65% -> 40%"),
            40,
        ),
        (format!("[lcon ( 1) {id}] -> paired_dead_battery"), 0),
    ] {
        send(0, 4, &msg);
        assert!(fs::read_to_string(dir.join("ctlbattery"))
            .unwrap()
            .ends_with(&format!(" {want}\n")));
    }
    send(0, 4, "Map tracking did not run [Throttled count=8]");
    send(1, 4, "Map tracking did not run");
    send(60, 4, "Bad map tracking [Throttled count=3]");
    send(61, 4, "Switching from Tracking to NoTracking");
    for _ in 0..25 {
        send(62, 5, "test");
    }
    assert_eq!(s.windows["SyncBoss"].2, 5);
    let data = fs::read_to_string(log).unwrap();
    assert!(
        data.contains("map tracking did not run 10")
            && data.contains("Bad map tracking [Throttled count=3]")
            && data.contains("to NoTracking")
    );
    assert_eq!(data.lines().count(), 3);
    fs::remove_dir_all(dir).unwrap();
}
