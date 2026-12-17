//! q1-anchord: keeps the tracking map safe across tracking-engine restarts.
//!
//! It follows the tracking engine's log, asks Meta's TrackingEnvironment service (through `binder.rs`)
//! to persist a world anchor once the map has settled, copies the map database to `/data` while it is
//! idle (`storage.rs`), and publishes the map and frame state for the rest of the system.
mod binder;
mod engine;
mod storage;
use engine::{Engine, Tail};
use std::{
    collections::HashSet,
    fs,
    io::{self, Write},
    path::Path,
    process::Command,
    thread::sleep,
    time::{Duration, Instant, SystemTime},
};
use storage::{atomic, signature, Signature, BAK, DB};

const LOG: &str = "/var/log/quest1-map.log";
const MAP: &str = "/data/misc/tracking/world-map.uuid";
const ANCHOR: &str = "/data/misc/tracking/world-anchor.uuid";
const ROOM: &str = "/data/misc/tracking/room-anchors.uuid";
const REFS: &str = "/data/misc/tracking/room-anchors.bin";
const CLEAR: &str = "/tmp/quest1-clear-map";
const OFF: &str = "/tmp/quest1-panels-off";
const FRAME: &str = "/run/q1track/frame-state";
const STATE: &str = "/run/q1track/map-state";
const OFFSET: &str = "/run/q1track/utc-offset";
const CHAP: &str = "/home/steamos/.local/share/Steam/config/chaperone_info.vrchap";

/// Time between ticks of the main loop.
const TICK: Duration = Duration::from_secs(3);
/// A map database with no files for this long is forgotten.
const EMPTY_MAP_GRACE_MS: u64 = 30_000;
/// How often the map database summary is written to the log.
const STAT_LOG_INTERVAL_MS: u64 = 60_000;
/// Waits before persisting an anchor after a playspace change and after it is quiet.
const URGENT_ANCHOR_MS: u64 = 120_000;
const URGENT_PERSIST_MS: u64 = 300_000;
/// How long after the map settles before the database is copied to `/data`.
const BACKUP_QUIET_MS: u64 = 5_000;
const BACKUP_SETTLED_MS: u64 = 60_000;
/// Wear time before persisting a first map; and between room-anchor reads.
const WORN_BEFORE_PERSIST_MS: u64 = 45_000;
const PLACE_INTERVAL_MS: u64 = 10_000;

fn read(path: &str) -> io::Result<String> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(s.trim().to_owned()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e),
    }
}
fn log(msg: &str) {
    let mut tm = std::mem::MaybeUninit::uninit();
    let now = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let t = unsafe {
        if libc::localtime_r(&now, tm.as_mut_ptr()).is_null() {
            return;
        }
        tm.assume_init()
    };
    let _ = atomic(OFFSET, &t.tm_gmtoff.to_string());
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(LOG) {
        let _ = f.write_all(
            format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02} q1anchord: {msg}\n",
                t.tm_year + 1900,
                t.tm_mon + 1,
                t.tm_mday,
                t.tm_hour,
                t.tm_min,
                t.tm_sec
            )
            .as_bytes(),
        );
    }
}
fn engine_pid() -> io::Result<String> {
    let out = Command::new("pidof").arg("trackingservice").output()?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .into())
}
fn chaperone() -> Option<SystemTime> {
    fs::metadata(CHAP).ok()?.modified().ok()
}
fn persist() -> io::Result<()> {
    let id = binder::persist(binder::place()?)?;
    sleep(Duration::from_secs(2));
    let map = binder::current()?;
    if map.is_empty() {
        return Err(io::Error::other("no map"));
    }
    fs::create_dir_all("/data/misc/tracking")?;
    atomic(ANCHOR, &id)?;
    atomic(MAP, &map)?;
    log("persisted world anchor");
    Ok(())
}
#[derive(Default)]
struct Session {
    engine: Engine,
    tail: Tail,
    pid: String,
    chap: Option<SystemTime>,
    urgent: u64,
    urgent_persist: u64,
    last: u64,
    stat: Option<u64>,
    worn: Option<u64>,
    empty: Option<u64>,
    last_place: u64,
    handles: HashSet<[u32; 2]>,
    sig: Signature,
    since: u64,
    backed: Option<Signature>,
    frame: &'static str,
    state: &'static str,
}
impl Session {
    fn room_anchor(&mut self) -> io::Result<()> {
        let known = read(ROOM)?;
        if known.lines().count() >= 8 {
            return Ok(());
        }
        let h = binder::place()?;
        if self.handles.contains(&h) {
            return Ok(());
        }
        let id = binder::persist(h)?;
        if id != read(ANCHOR)? && !known.lines().any(|v| v == id) {
            let list = if known.is_empty() {
                id
            } else {
                format!("{known}\n{id}")
            };
            atomic(ROOM, &list)?;
            log("room anchor persisted");
        }
        self.handles.insert(h);
        Ok(())
    }
    fn tick(&mut self, now: u64) -> io::Result<()> {
        if Path::new(CLEAR).try_exists()? {
            fs::remove_file(CLEAR)?;
            binder::clear()?;
            storage::drop_saved()?;
            self.worn = None;
            self.urgent_persist = 0;
            self.engine = Engine::default();
            self.handles.clear();
            self.backed = None;
            log("maps cleared");
        }
        let pid = engine_pid()?;
        if pid != self.pid {
            self.pid = pid;
            self.engine = Engine::default();
            self.handles.clear();
            self.last_place = now;
            log("tracking engine changed");
        }
        if let Err(e) = self.tail.feed(&mut self.engine, now) {
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e);
            }
        }
        let chap = chaperone();
        if chap.is_some() && chap != self.chap {
            self.urgent = now + URGENT_ANCHOR_MS;
            self.urgent_persist = now + URGENT_PERSIST_MS;
            self.backed = None;
            log("playspace changed");
        }
        self.chap = chap;
        let mut saved = read(MAP)?;
        let cur = binder::current()?;
        let sig = match signature(Path::new(DB)) {
            Ok(s) => Some(s),
            Err(_) => {
                self.empty = None;
                None
            }
        };
        let worn = !Path::new(OFF).try_exists()?;
        if let Some(sig) = sig {
            if sig.is_empty() && !saved.is_empty() {
                if now - *self.empty.get_or_insert(now) > EMPTY_MAP_GRACE_MS {
                    storage::drop_saved()?;
                    saved.clear();
                    self.backed = None;
                    self.worn = None;
                    self.urgent_persist = 0;
                    log("map database stayed empty");
                }
            } else {
                self.empty = None
            }
            if sig != self.sig {
                self.sig = sig;
                self.since = now;
            }
        }
        let (frame, state) = self.engine.status(now, now - self.last, worn, &saved, &cur);
        self.last = now;
        if self.state != state || !Path::new(STATE).exists() {
            atomic(STATE, state)?;
            log(&format!("map state {state}"));
            self.state = state;
        } else {
            fs::File::open(STATE)?.set_modified(SystemTime::now())?;
        }
        if self.frame != frame || !Path::new(FRAME).exists() {
            atomic(FRAME, frame)?;
            log(&format!("frame state {frame}"));
            self.frame = frame;
        }
        if self.stat.is_none_or(|t| now - t > STAT_LOG_INTERVAL_MS) {
            self.stat = Some(now);
            log(&format!(
                "mapdb {} files, {} bytes",
                self.sig.len(),
                self.sig.iter().map(|v| v.1).sum::<u64>()
            ));
        }
        if worn {
            self.worn.get_or_insert(now);
        } else {
            self.worn = None;
        }
        if !saved.is_empty()
            && cur == saved
            && !self.sig.is_empty()
            && self.backed.as_ref() != Some(&self.sig)
            && now - self.since
                > if now < self.urgent {
                    BACKUP_QUIET_MS
                } else {
                    BACKUP_SETTLED_MS
                }
        {
            storage::backup(Path::new(DB), Path::new(BAK), &self.sig)?;
            self.backed = Some(self.sig.clone());
            log("map database copied");
        }
        if self.engine.quiet(now) && !cur.is_empty() {
            if saved.is_empty()
                && (now < self.urgent_persist
                    || self.worn.is_some_and(|t| now - t > WORN_BEFORE_PERSIST_MS))
            {
                persist()?;
            } else if saved == cur && worn && now - self.last_place > PLACE_INTERVAL_MS {
                self.last_place = now;
                self.room_anchor()?;
            }
        }
        Ok(())
    }
}
fn resume(pid: &str) -> Engine {
    let recent = || -> io::Result<bool> {
        let t = fs::metadata(STATE)?.modified()?;
        Ok(t.elapsed().is_ok_and(|dt| dt.as_secs() < 15)
            && !pid.is_empty()
            && fs::metadata(format!("/proc/{pid}"))?.modified()? <= t)
    };
    if recent().unwrap_or(false) {
        Engine::resume(&read(STATE).unwrap_or_default())
    } else {
        Engine::default()
    }
}
fn main() -> io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("restore") {
        if !read(MAP)?.is_empty() {
            storage::restore(Path::new(DB), Path::new(BAK))?;
        }
        return Ok(());
    }
    let pid = engine_pid()?;
    let mut session = Session {
        tail: Tail::open(),
        engine: resume(&pid),
        pid,
        chap: chaperone(),
        ..Default::default()
    };
    let start = Instant::now();
    loop {
        if let Err(e) = session.tick(start.elapsed().as_millis() as u64) {
            eprintln!("anchor update failed: {:?}", e.kind());
            let _ = atomic(STATE, "unknown");
            session.state = "unknown";
            session.engine = Engine::resume("lost");
            session.worn = None;
            session.empty = None;
        }
        sleep(TICK);
    }
}
#[test]
#[ignore]
fn live_read() {
    let saved = read(MAP).unwrap();
    let cur = binder::current().unwrap();
    let (frame, state) = resume(&engine_pid().unwrap()).status(0, 0, false, &saved, &cur);
    assert!(frame == read(FRAME).unwrap());
    assert!(state == read(STATE).unwrap());
    assert!(!engine_pid().unwrap().is_empty());
}
