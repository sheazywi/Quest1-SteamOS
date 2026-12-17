//! Power helpers written to `/run/vpower` for Steam's power management (battery gauge), and wifi
//! power-save toggle based on stream activity.
//!
//! `battery` publishes UPower-compatible text files; `wifi` turns wlan0 power saving on or off
//! according to whether a VR stream is using the link.
use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
    process::Command,
    thread,
    time::Duration,
};

/// Trimmed content of a file, or "" if missing.
fn text(path: &str) -> String {
    fs::read_to_string(path)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Reads one UPower battery estimate property (seconds) through `busctl`.
fn estimate(key: &str) -> u64 {
    let Ok(out) = Command::new("busctl")
        .args([
            "--timeout=1s",
            "get-property",
            "org.freedesktop.UPower",
            "/org/freedesktop/UPower/devices/battery_battery",
            "org.freedesktop.UPower.Device",
            key,
        ])
        .output()
    else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .strip_prefix("x ")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

/// Fallback seconds-to-empty from charge remaining and current draw (microampere and
/// microampere-hour units), or the bus estimate when available.
fn seconds(level: u8, discharging: bool, estimate: u64, full: u64, current: i64) -> u64 {
    let mut empty = estimate;
    if empty == 0 && level > 0 {
        // level is percent; *36/100 turns percent-hours into seconds: 3600/100 = 36.
        empty = full.saturating_mul(level as u64 * 36) / current.unsigned_abs().max(500_000);
    }
    // Steam powers down on zero. Only allow this on a truly empty, discharging battery.
    if level != 0 || !discharging {
        empty.max(60)
    } else {
        empty
    }
}

/// Writes `value` with a trailing newline unless the file already holds it, atomically.
fn put(dir: &Path, key: &str, value: &str) -> io::Result<()> {
    let file = dir.join(key);
    let line = format!("{value}\n");
    if fs::read_to_string(&file).ok().as_ref() != Some(&line) {
        let tmp = dir.join(format!(".{key}"));
        fs::write(&tmp, line)?;
        fs::rename(tmp, file)?;
    }
    Ok(())
}

fn publish(
    dir: &Path,
    read: impl Fn(&str) -> String,
    query: impl Fn(&str) -> u64,
) -> io::Result<()> {
    let Ok(level @ 0..=100) = read("battery/capacity").parse::<u8>() else {
        return Ok(());
    };
    let ac = read("usb/online") == "1" || read("dc/online") == "1";
    let status = match read("battery/status").as_str() {
        "Full" => "Full",
        "Charging" => "Charging",
        "Discharging" | "Not charging" if ac => "Charging",
        "Discharging" | "Not charging" => "Discharging",
        _ => return Ok(()),
    };
    let full = if status == "Charging" {
        query("TimeToFull")
    } else {
        0
    };
    let mut empty = if status == "Discharging" {
        query("TimeToEmpty")
    } else {
        0
    };
    if empty == 0 {
        empty = seconds(
            level,
            status == "Discharging",
            0,
            read("battery/charge_full").parse().unwrap_or(0),
            read("battery/current_now").parse().unwrap_or(0),
        );
    } else if level > 0 {
        empty = empty.max(60)
    }
    put(dir, "secs_until_shutdown_request", &empty.to_string())?;
    put(dir, "secs_until_battery_full", &full.to_string())?;
    put(dir, "battery_percent", &level.to_string())?;
    put(
        dir,
        "ac_status",
        if ac { "Connected" } else { "Disconnected" },
    )?;
    put(dir, "battery_status", status)
}

pub fn battery() -> io::Result<()> {
    let dir = Path::new("/run/vpower");
    fs::create_dir_all(dir)?;
    loop {
        publish(
            dir,
            |k| text(&format!("/sys/class/power_supply/{k}")),
            estimate,
        )?;
        thread::sleep(Duration::from_secs(5));
    }
}

/// Tracks whether a VR stream is busy on the wifi link: bytes transferred per tick and the
/// vrlink pose submit counter.
#[derive(Default)]
struct Link {
    last: Option<u64>,
    submit: u32,
    /// Consecutive ticks with little traffic.
    quiet: u32,
    busy: bool,
}

/// Bytes over one tick that count as stream traffic.
const BUSY_DELTA_BYTES: u64 = 524_288;
/// Bytes per tick below which the link is considered quiet.
const QUIET_DELTA_BYTES: u64 = 65_536;
/// Quiet ticks (0.5 s each) before power saving is turned back on.
const QUIET_TICKS: u32 = 60;

impl Link {
    /// Updates the busy state from the new counters; returns true when the link is quiet enough
    /// for wifi power saving.
    fn update(&mut self, bytes: Option<u64>, submit: u32) -> bool {
        let delta = bytes.zip(self.last).and_then(|(a, b)| a.checked_sub(b));
        if (submit != 0 && submit != self.submit) || delta.is_some_and(|d| d > BUSY_DELTA_BYTES) {
            self.busy = true;
            self.quiet = 0;
        } else if delta.is_some_and(|d| d < QUIET_DELTA_BYTES) {
            self.quiet = (self.quiet + 1).min(QUIET_TICKS);
            if self.quiet == QUIET_TICKS {
                self.busy = false;
            }
        } else {
            self.quiet = 0;
        }
        self.submit = submit;
        self.last = bytes;
        !self.busy
    }
}

pub fn wifi() -> io::Result<()> {
    let mut state = Link::default();
    let mut applied = None;
    let mut ticks = 0;
    loop {
        let count = |k| {
            text(&format!("/sys/class/net/wlan0/statistics/{k}_bytes"))
                .parse::<u64>()
                .ok()
        };
        let bytes = count("rx")
            .zip(count("tx"))
            .and_then(|(a, b)| a.checked_add(b));
        // Only the submit counter. No stored poses or connection identifiers.
        let mut word = [0; 4];
        let submit = File::open("/dev/shm/quest1-vrlink-poses")
            .and_then(|mut f| f.read_exact(&mut word))
            .map(|_| u32::from_ne_bytes(word))
            .unwrap_or(0);
        let save = state.update(bytes, submit);
        ticks += 1;
        if applied != Some(save) || ticks >= 60 {
            let mode = if save { "on" } else { "off" };
            if bytes.is_some()
                && super::run(2, "iw", &["dev", "wlan0", "set", "power_save", mode]).is_ok()
            {
                if applied != Some(save) {
                    eprintln!("q1-wifipower: power saving {mode}");
                }
                applied = Some(save);
            }
            ticks = 0;
        }
        thread::sleep(Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_period() {
        let mut link = Link::default();
        assert!(link.update(Some(0), 0));
        for n in 1..=90 {
            assert!(!link.update(Some(0), n));
        }
        for _ in 1..60 {
            assert!(!link.update(Some(0), 90));
        }
        assert!(link.update(Some(0), 90));
        assert!(!link.update(Some(800000), 90));
        assert!(!link.update(None, 0));
        assert!(!link.update(Some(10), 0));
        assert!(!link.update(Some(100010), 0));
    }
    #[test]
    fn gauge() {
        let dir = std::env::temp_dir().join(format!("q1-gauge-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        for (level, ac, want) in [
            ("50", "0", "5400"),
            ("bad", "0", "5400"),
            ("101", "0", "5400"),
            ("0", "1", "60"),
            ("0", "0", "0"),
        ] {
            publish(
                &dir,
                |k| {
                    match k {
                        "battery/capacity" => level,
                        "usb/online" => ac,
                        "battery/status" => "Discharging",
                        "battery/charge_full" => "3000000",
                        "battery/current_now" => "-1000000",
                        _ => "0",
                    }
                    .into()
                },
                |key| if key == "TimeToFull" { 450 } else { 0 },
            )
            .unwrap();
            assert_eq!(
                fs::read_to_string(dir.join("secs_until_shutdown_request"))
                    .unwrap()
                    .trim(),
                want
            );
            if ac == "1" {
                assert_eq!(
                    fs::read_to_string(dir.join("secs_until_battery_full")).unwrap(),
                    "450\n"
                );
            }
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
