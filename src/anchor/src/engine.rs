//! Tracking state judged from the tracking engine's log (map tracking / relocalization events).
use super::LOG;
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    os::unix::fs::MetadataExt,
};

/// A follower on the tracking engine's log file, reopened if the file is replaced.
#[derive(Default)]
pub struct Tail(Option<File>);
impl Tail {
    pub fn open() -> Self {
        Self(File::open(LOG).ok().and_then(|mut f| {
            f.seek(SeekFrom::End(0)).ok()?;
            Some(f)
        }))
    }
    pub fn feed(&mut self, engine: &mut Engine, now: u64) -> io::Result<()> {
        let ino = std::fs::metadata(LOG)?.ino();
        if self
            .0
            .as_ref()
            .and_then(|f| f.metadata().ok())
            .is_none_or(|m| m.ino() != ino)
        {
            self.0 = Some(File::open(LOG)?);
        }
        let mut buf = Vec::new();
        self.0.as_mut().unwrap().read_to_end(&mut buf)?;
        for line in String::from_utf8_lossy(&buf)
            .lines()
            .filter(|s| !s.contains("q1anchord:"))
        {
            engine.event(now, line)
        }
        Ok(())
    }
}

/// How long "bad map tracking" reports count against the map.
const BAD_EVENT_WINDOW_MS: u64 = 10_000;
/// Beyond this the frame state falls back from "unknown" to "anchor".
const UNFOUND_LIMIT_MS: u64 = 120_000;

#[derive(Default)]
pub struct Engine {
    reloc: bool,
    lost: bool,
    bad: VecDeque<(u64, u64)>,
    last_bad: Option<u64>,
    good: Option<u64>,
    found: String,
    last: String,
    unfound: u64,
}
impl Engine {
    pub fn resume(previous: &str) -> Self {
        Self {
            lost: previous == "lost",
            ..Self::default()
        }
    }
    fn event(&mut self, now: u64, s: &str) {
        let any = |keys: &[&str]| keys.iter().any(|k| s.contains(k));
        if any(&["Bad map tracking", "All submaps have bad map tracking"]) {
            // The engine throttles repeat reports; the count hints at how many were folded in.
            let throttled = s
                .split_once("Throttled count=")
                .and_then(|(_, rest)| {
                    rest.split(|c: char| !c.is_ascii_digit())
                        .next()?
                        .parse::<u64>()
                        .ok()
                })
                .unwrap_or(0);
            self.bad.push_back((
                now,
                throttled.min(3) + 1 + if s.contains("All submaps") { 3 } else { 0 },
            ));
            self.last_bad = Some(now);
        } else if any(&[
            "Initializing a new Map Context",
            "isRelocalizing transitions false -> true",
            "Set isRelocalizing true",
        ]) {
            self.reloc = true
        } else if any(&[
            "isRelocalizing transitions true -> false",
            "Relocalization + ViT succeeded",
            "Switching Map Context",
        ]) {
            self.reloc = false;
            self.lost = false
        } else if any(&["Gained map tracking", "Starting map tracking on map"]) {
            self.lost = false
        } else if any(&["Map tracking lost", "to NoTracking"]) {
            self.lost = true
        }
    }
    pub fn status(
        &mut self,
        now: u64,
        elapsed: u64,
        worn: bool,
        saved: &str,
        cur: &str,
    ) -> (&'static str, &'static str) {
        self.bad.retain(|(t, _)| now - t < BAD_EVENT_WINDOW_MS);
        if !saved.is_empty() && saved == cur {
            self.found = saved.into();
            if self.last != saved {
                self.reloc = false
            }
        }
        if !saved.is_empty() && !cur.is_empty() && cur != saved && self.found != saved && worn {
            self.unfound += elapsed
        }
        let frame = if saved.is_empty() || self.found == saved {
            "static"
        } else if self.unfound > UNFOUND_LIMIT_MS {
            "anchor"
        } else {
            "unknown"
        };
        let map = if cur.is_empty() {
            "unknown"
        } else if self.lost {
            "lost"
        } else if !saved.is_empty() && (saved != cur || self.reloc) {
            "relocalizing"
        } else if self.bad.iter().map(|e| e.1).sum::<u64>() >= 3 {
            "bad"
        } else {
            "tracking"
        };
        self.last = cur.into();
        if map == "tracking" {
            self.good.get_or_insert(now);
        } else {
            self.good = None
        }
        (frame, map)
    }
    pub fn quiet(&self, now: u64) -> bool {
        self.good.is_some_and(|t| now - t > 20_000)
            && self.last_bad.is_none_or(|t| now - t > 20_000)
    }
}
#[test]
fn relocalization() {
    let mut resumed = Engine::resume("lost");
    assert_eq!(resumed.status(0, 0, false, "a", "b").1, "lost");
    resumed.event(1000, "Gained map tracking");
    assert_eq!(resumed.status(1000, 1000, true, "a", "a").1, "tracking");
    let mut e = Engine::default();
    assert_eq!(e.status(0, 0, false, "a", ""), ("unknown", "unknown"));
    assert_eq!(
        e.status(130000, 130000, false, "a", "b"),
        ("unknown", "relocalizing")
    );
    assert_eq!(
        e.status(251000, 121000, true, "a", "b"),
        ("anchor", "relocalizing")
    );
    assert_eq!(
        e.status(252000, 1000, true, "a", "a"),
        ("static", "tracking")
    );
    e.event(253000, "Map tracking lost");
    assert_eq!(e.status(253000, 1000, true, "a", "b"), ("static", "lost"));
    e.event(254000, "Gained map tracking");
    e.event(254000, "Bad map tracking [Throttled count=2]");
    assert_eq!(e.status(254000, 1000, true, "a", "a").1, "bad");
    assert_eq!(e.status(264000, 10000, true, "a", "a").1, "tracking");
    assert!(!e.quiet(284000));
    assert!(e.quiet(284001));
    e.event(285000, "isRelocalizing transitions false -> true");
    assert_eq!(e.status(285000, 1000, true, "a", "a").1, "relocalizing");
}
