//! q1-control's headset side: every request is one invocation of the repository's `tools/qsh.py`
//! (pinned Ed25519 key, USB telnet rescue, the mDNS address cache), so this binary carries no SSH
//! library, no daemon and no credentials of its own. qsh.py and the headset scripts it reads are
//! embedded and unpacked into a temporary folder at startup; the status, health and update probes
//! are small read-only shell scripts piped over SSH (`qsh.py -`), and the parses below are pure so
//! they are unit-tested off the headset.

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The units the health panel tracks, in the order health.sh lists them (quest.py's UNITS).
pub const UNITS: [&str; 4] = ["quest1-home", "q1-qam", "steam", "monado"];
/// Only these two can be restarted from the controller while unworn (quest.py's UNITS[:2]).
pub const RESTARTABLE: usize = 2;

const QSH_PY: &str = include_str!("../../../tools/qsh.py");
const DISCOVERY_SH: &str = include_str!("../../../device/q1-discovery.sh");
const RECOVERY_SH: &str = include_str!("../../../device/orbit-recovery.sh");
const STATUS_SH: &str = include_str!("../scripts/status.sh");
const HEALTH_SH: &str = include_str!("../scripts/health.sh");
const UPDATE_INFO_SH: &str = include_str!("../scripts/update-info.sh");

/// One qsh.py invocation's result: its exit status and its standard output and error.
pub struct Reply {
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// The unpacked bundle: `<dir>/tools/qsh.py` plus the `device/` scripts qsh.py reads beside it
/// (its `--enable-discovery` resolves `parents[1]/device/q1-discovery.sh`).
///
/// 2026-12-17: the folder is removed when the last clone is dropped, not when any one is. The
/// window clones the bundle per request (the polling loop, the startup pairing probe, every
/// action), and each clone used to remove the folder on its drop: the startup probe's clone
/// finished first and deleted /tmp/q1-control-<pid>, so every later qsh.py call failed with
/// "can't open file .../tools/qsh.py". The refcount keeps the folder while any handle lives.
#[derive(Clone)]
pub struct Bundle(std::sync::Arc<Folder>);

struct Folder {
    dir: PathBuf,
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Bundle {
    /// The folder's path; valid while this handle (or any clone) is alive.
    pub fn path(&self) -> &Path {
        &self.0.dir
    }
}

/// Unpacks qsh.py and the scripts into a per-process temporary folder. Called once at startup.
pub fn prepare() -> std::io::Result<Bundle> {
    let dir = std::env::temp_dir().join(format!("q1-control-{}", std::process::id()));
    fs::create_dir_all(dir.join("tools"))?;
    fs::create_dir_all(dir.join("device"))?;
    fs::write(dir.join("tools").join("qsh.py"), QSH_PY)?;
    fs::write(dir.join("device").join("q1-discovery.sh"), DISCOVERY_SH)?;
    fs::write(dir.join("device").join("orbit-recovery.sh"), RECOVERY_SH)?;
    Ok(Bundle(std::sync::Arc::new(Folder { dir })))
}

/// Runs `python3 -I -B <bundle>/tools/qsh.py` with the given arguments, feeding an optional stdin
/// script (qsh.py's `-` mode). There is no wall-clock timeout here: qsh.py's own SSH options bound
/// every connection (ConnectTimeout 5, ServerAlive 10 x 3), so a vanished headset surfaces in
/// about half a minute rather than hanging the caller.
pub fn qsh(bundle: &Path, args: &[&str], stdin: Option<&str>) -> std::io::Result<Reply> {
    let script = bundle.join("tools").join("qsh.py");
    let mut child = Command::new("python3")
        .arg("-I")
        .arg("-B")
        .arg(&script)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    {
        let mut sink = child.stdin.take().expect("piped stdin");
        if let Some(text) = stdin {
            sink.write_all(text.as_bytes())?;
        }
        // dropping the sink closes it: that is how qsh.py's "-" mode sees the whole script
    }
    let stdout = std::thread::spawn({
        let mut pipe = child.stdout.take().expect("piped stdout");
        move || {
            let mut text = String::new();
            pipe.read_to_string(&mut text).ok();
            text
        }
    });
    let stderr = std::thread::spawn({
        let mut pipe = child.stderr.take().expect("piped stderr");
        move || {
            let mut text = String::new();
            pipe.read_to_string(&mut text).ok();
            text
        }
    });
    let code = child.wait()?.code().unwrap_or(-1);
    Ok(Reply {
        code,
        out: stdout.join().unwrap_or_default(),
        err: stderr.join().unwrap_or_default(),
    })
}

// --- status -------------------------------------------------------------------------

/// One headset sample, as the window shows it. `None` is "not read".
#[derive(Default, Clone, PartialEq)]
pub struct Stats {
    pub battery: Option<u32>,
    pub charging: bool,
    /// Memory in use and the total, in MiB.
    pub ram_used: Option<u32>,
    pub ram_total: Option<u32>,
    pub gpu: Option<f64>,
    /// The hottest tsens sensor, in degrees C (the sensors report tenths of a degree).
    pub soc_c: Option<f64>,
    pub fps: Option<f64>,
    pub cpu: Option<f64>,
    pub panels_off: bool,
}

/// Splits "key=value" lines into a map; later duplicates win, other lines are ignored.
fn parse_kv(text: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in text.lines() {
        if let Some((key, value)) = line.split_once('=') {
            map.insert(key.trim().to_owned(), value.trim().to_owned());
        }
    }
    map
}

fn number(map: &HashMap<String, String>, key: &str) -> Option<f64> {
    map.get(key).and_then(|v| v.split_whitespace().next()).and_then(|v| v.parse().ok())
}

fn integer(map: &HashMap<String, String>, key: &str) -> Option<u64> {
    number(map, key).and_then(|v| (v >= 0.0).then(|| v as u64))
}

/// The CPU load percent between two /proc/stat samples, with checked arithmetic (the dashboard's
/// formula): None until a second sample exists; 0 when the counters did not move. Returns the
/// new "previous" either way.
fn cpu_load(previous: Option<(u64, u64)>, total: u64, idle: u64) -> (Option<f64>, (u64, u64)) {
    let load = previous.and_then(|(t, i)| {
        let dt = total.checked_sub(t)?;
        let busy = dt.checked_sub(idle.checked_sub(i)?)?;
        // the counters did not move between samples: the load is 0, not a division by zero
        Some(if dt == 0 { 0.0 } else { busy as f64 * 100.0 / dt as f64 })
    });
    (load, (total, idle))
}

/// Builds the sample from the status script's output. Pure: tested without a headset.
fn stats_from(text: &str, previous: Option<(u64, u64)>) -> (Stats, Option<(u64, u64)>) {
    let map = parse_kv(text);
    let (total, idle) = match (integer(&map, "cpu_total"), integer(&map, "cpu_idle")) {
        (Some(t), Some(i)) => (t, i),
        _ => (0, 0),
    };
    let (cpu, next) = if total == 0 && idle == 0 {
        // the script did not report the counters: keep the previous pair, no load this round
        (None, previous)
    } else {
        let (load, pair) = cpu_load(previous, total, idle);
        (load, Some(pair))
    };
    let mem = (integer(&map, "mem_total"), integer(&map, "mem_avail"));
    let stats = Stats {
        battery: integer(&map, "battery").map(|v| v as u32),
        charging: map.get("charging").map(|v| v == "1").unwrap_or(false),
        ram_used: match mem {
            (Some(t), Some(a)) => t.checked_sub(a).map(|v| (v / 1024) as u32),
            _ => None,
        },
        ram_total: mem.0.map(|v| (v / 1024) as u32),
        gpu: number(&map, "gpu"),
        soc_c: number(&map, "soc").map(|v| v / 10.0),
        fps: number(&map, "fps"),
        cpu,
        panels_off: map.contains_key("panels"),
    };
    (stats, next)
}

/// Polls the headset's status. The first sample has no CPU load (it needs two counters).
pub fn sample(bundle: &Path, previous: &mut Option<(u64, u64)>) -> std::io::Result<Stats> {
    let reply = qsh(bundle, &["-"], Some(STATUS_SH))?;
    if reply.code != 0 {
        return Err(std::io::Error::other(format!("status failed (exit {})", reply.code)));
    }
    let (stats, next) = stats_from(&reply.out, *previous);
    *previous = next;
    Ok(stats)
}

// --- actions ---------------------------------------------------------------------

/// One tracked systemd unit's health.
#[derive(Default, Clone, PartialEq)]
pub struct Unit {
    pub name: String,
    pub state: String,
    pub restarts: u32,
    pub mib: Option<u32>,
    pub policy: String,
}

/// Parses health.sh's output: "=== <unit>" blocks of `systemctl show` key=value lines.
fn parse_units(text: &str) -> Vec<Unit> {
    let mut units = Vec::new();
    let mut current: Option<Unit> = None;
    for line in text.lines() {
        if let Some(name) = line.strip_prefix("=== ") {
            if let Some(u) = current.take() {
                units.push(u);
            }
            current = Some(Unit { name: name.trim().to_owned(), ..Default::default() });
            continue;
        }
        let Some(unit) = current.as_mut() else { continue };
        if let Some((key, value)) = line.split_once('=') {
            match key.trim() {
                "ActiveState" => unit.state = value.trim().to_owned(),
                "NRestarts" => unit.restarts = value.trim().parse().unwrap_or(0),
                "MemoryCurrent" => {
                    unit.mib = value.trim().parse::<u64>().ok().map(|v| (v / 1_048_576) as u32)
                }
                "Restart" => unit.policy = value.trim().to_owned(),
                _ => {}
            }
        }
    }
    if let Some(u) = current.take() {
        units.push(u);
    }
    units
}

pub fn health(bundle: &Path) -> std::io::Result<Vec<Unit>> {
    let reply = qsh(bundle, &["-"], Some(HEALTH_SH))?;
    if reply.code != 0 {
        return Err(std::io::Error::other(format!("health failed (exit {})", reply.code)));
    }
    Ok(parse_units(&reply.out))
}

/// The idle gate the headset actions share (quest.py's idle()): unworn flag present, no testing
/// or quiet lock, no stream, and the battery and memory floors met.
const IDLE_SH: &str = "\
[ -e /tmp/quest1-unworn ] || { echo 'Take the headset off first (no unworn flag)'; exit 1; }
[ ! -e /run/q1-user-testing ] || { echo 'The testing lock is held'; exit 1; }
[ ! -e /run/q1-quiet ] || { echo 'Another worker holds the quiet lock'; exit 1; }
pidof vrlink >/dev/null && { echo 'Stop the stream first'; exit 1; }
b=$(cat /sys/class/power_supply/battery/capacity 2>/dev/null || echo 0)
[ -z \"$b\" ] && b=0
case \"$b\" in *[!0-9]*) b=0;; esac
[ \"$b\" -ge 30 ] || { echo 'Charge to at least 30% first'; exit 1; }
a=$(awk '/^MemAvailable:/{print $2}' /proc/meminfo 2>/dev/null || echo 0)
[ \"$a\" -ge 716800 ] || { echo 'Needs 700 MiB of available memory'; exit 1; }
";

/// Restarts one unit through the shared lock and verifies it came back (quest.py's recover).
pub fn recover(bundle: &Path, unit: &str) -> std::io::Result<Reply> {
    let script = format!(
        "{IDLE_SH}timeout 25 sh /root/q1restart.sh q1-control recover systemctl restart {unit}.service\n\
sleep 2\nsystemctl is-active --quiet {unit}.service || {{ echo 'The service did not return to active'; exit 1; }}\
echo 'Service restarted and verified'\n"
    );
    qsh(bundle, &["-"], Some(&script))
}

/// Enables the crash reports (quest.py's reports op: orbit-recovery.sh under a hard time limit).
pub fn reports(bundle: &Path) -> std::io::Result<Reply> {
    let script = format!("timeout 20 sh -s <<'Q1REOF'\n{}\nQ1REOF\n", RECOVERY_SH);
    qsh(bundle, &["-"], Some(&script))
}

/// The update state the Updates panel shows.
#[derive(Default, Clone, PartialEq)]
pub struct Update {
    pub full: bool,
    pub status: String,
    pub backup: bool,
    pub pending: bool,
    pub job: String,
}

fn parse_update(text: &str) -> Update {
    let map = parse_kv(text);
    Update {
        full: map.get("full").map(|v| v == "1").unwrap_or(false),
        status: map.get("status").cloned().unwrap_or_default(),
        backup: map.get("backup").map(|v| v == "1").unwrap_or(false),
        pending: map.get("pending").map(|v| v == "1").unwrap_or(false),
        job: map.get("job").cloned().unwrap_or_else(|| "unknown".into()),
    }
}

pub fn update_info(bundle: &Path) -> std::io::Result<Update> {
    let reply = qsh(bundle, &["-"], Some(UPDATE_INFO_SH))?;
    if reply.code != 0 {
        return Err(std::io::Error::other(format!("update status failed (exit {})", reply.code)));
    }
    Ok(parse_update(&reply.out))
}

/// Runs the updater through the shared lock: `update` installs and reboots, `rollback` restores
/// the saved system and reboots (quest.py's update/rollback ops). Both need a full install, the
/// idle gate and 50% battery; the rollback also needs a backup.
pub fn update_run(bundle: &Path, rollback: bool) -> std::io::Result<Reply> {
    let cmd = if rollback {
        "sh -ec '/usr/local/sbin/q1-update rollback && systemctl reboot'"
    } else {
        "/usr/local/sbin/q1-update run --yes"
    };
    let script = format!(
        "{IDLE_SH}b=$(cat /sys/class/power_supply/battery/capacity 2>/dev/null || echo 0)\n\
[ \"$b\" -ge 50 ] || {{ echo 'Charge to at least 50% before updating'; exit 1; }}\
systemd-run --collect --unit=orbit-update sh /root/q1restart.sh q1-control system-update {cmd}\n\
echo 'Started on the headset. Reconnect after it reboots and check the status.'\n"
    );
    qsh(bundle, &["-"], Some(&script))
}

/// Checks the repository (quest.py's check op).
pub fn update_check(bundle: &Path) -> std::io::Result<Reply> {
    qsh(bundle, &["timeout 45 /usr/local/sbin/q1-update check"], None)
}

// --- wireless management --------------------------------------------------------

/// Pairs this PC over USB (qsh.py --pair): installs the public key and verifies Wi-Fi.
pub fn pair(bundle: &Path) -> std::io::Result<Reply> {
    qsh(bundle, &["--pair"], None)
}

/// Verifies the paired Wi-Fi connection (qsh.py --status).
pub fn connection(bundle: &Path) -> std::io::Result<Reply> {
    qsh(bundle, &["--status"], None)
}

/// Sets up mDNS on the paired headset (qsh.py --enable-discovery).
pub fn discovery(bundle: &Path) -> std::io::Result<Reply> {
    qsh(bundle, &["--enable-discovery"], None)
}

/// Revokes this PC's key over Wi-Fi (qsh.py --unpair).
pub fn unpair(bundle: &Path) -> std::io::Result<Reply> {
    qsh(bundle, &["--unpair"], None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_key_value_lines() {
        let map = parse_kv("battery=42\ngpu=13.5\nignored line\nempty=\n");
        assert_eq!(map.get("battery").map(|s| s.as_str()), Some("42"));
        assert_eq!(map.get("gpu").map(|s| s.as_str()), Some("13.5"));
        assert_eq!(map.get("empty").map(|s| s.as_str()), Some(""));
        assert!(!map.contains_key("ignored"));
    }

    #[test]
    fn cpu_load_needs_two_samples_and_moves() {
        let (first, prev) = cpu_load(None, 1000, 800);
        assert_eq!(first, None);
        assert_eq!(prev, (1000, 800));
        // total grew 500, idle grew 200: busy 300 of 500 = 60%
        let (load, _) = cpu_load(Some((1000, 800)), 1500, 1000);
        assert_eq!(load, Some(60.0));
        // counters did not move: 0
        let (zero, _) = cpu_load(Some((1000, 800)), 1000, 800);
        assert_eq!(zero, Some(0.0));
        // idle regrew past total (counter wrap or a bad reading): None, not a panic
        let (bad, _) = cpu_load(Some((1000, 800)), 900, 950);
        assert_eq!(bad, None);
    }

    #[test]
    fn stats_come_from_the_status_script() {
        let text = "cpu_total=1000\ncpu_idle=800\nmem_total=4000000\nmem_avail=1500000\n\
battery=61\ncharging=1\ngpu=12.5\nsoc=352\nfps=72.0\npanels=off\n";
        let (stats, next) = stats_from(text, None);
        assert_eq!(stats.battery, Some(61));
        assert!(stats.charging);
        assert_eq!(stats.ram_used, Some((4000000 - 1500000) / 1024));
        assert_eq!(stats.ram_total, Some(4000000 / 1024));
        assert_eq!(stats.gpu, Some(12.5));
        assert_eq!(stats.soc_c, Some(35.2));
        assert_eq!(stats.fps, Some(72.0));
        assert!(stats.panels_off);
        assert_eq!(stats.cpu, None); // first sample has no load
        assert_eq!(next, Some((1000, 800)));
        // the second sample computes the load
        let (again, _) = stats_from(text, Some((1000, 800)));
        assert_eq!(again.cpu, Some(0.0));
    }

    #[test]
    fn missing_keys_are_none_not_zero() {
        let (stats, _) = stats_from("cpu_total=10\ncpu_idle=5\n", None);
        assert_eq!(stats.battery, None);
        assert_eq!(stats.gpu, None);
        assert_eq!(stats.soc_c, None);
        assert!(!stats.charging);
        assert!(!stats.panels_off);
    }

    #[test]
    fn health_blocks_parse() {
        let text = "=== quest1-home\nActiveState=active\nNRestarts=2\nMemoryCurrent=104857600\nRestart=always\n\
=== q1-qam\nActiveState=inactive\nNRestarts=0\nMemoryCurrent=\nRestart=no\n";
        let units = parse_units(text);
        assert_eq!(units.len(), 2);
        assert_eq!(units[0].name, "quest1-home");
        assert_eq!(units[0].state, "active");
        assert_eq!(units[0].restarts, 2);
        assert_eq!(units[0].mib, Some(100));
        assert_eq!(units[0].policy, "always");
        assert_eq!(units[1].state, "inactive");
        assert_eq!(units[1].mib, None);
    }

    #[test]
    fn update_state_parses() {
        let text = "full=1\nstatus=up to date  backup: v2\nbackup=1\npending=0\njob=inactive\n";
        let u = parse_update(text);
        assert!(u.full);
        assert!(u.backup);
        assert!(!u.pending);
        assert_eq!(u.job, "inactive");
    }

    // 2026-12-17: the bundle's folder was removed by every clone's drop, so the startup
    // pairing probe's clone deleted /tmp/q1-control-<pid> and every later qsh.py call failed
    // with "can't open file". The folder must survive while any clone lives and go only with
    // the last one. Fails without the Arc fix: the first drop would remove the folder.
    #[test]
    fn bundle_keeps_the_folder_while_any_clone_holds_it() {
        let bundle = prepare().unwrap();
        let dir = bundle.path().to_path_buf();
        assert!(dir.join("tools").join("qsh.py").is_file());
        let clone = bundle.clone();
        drop(clone);
        assert!(
            dir.join("tools").join("qsh.py").is_file(),
            "the folder must survive one clone's drop"
        );
        drop(bundle);
        assert!(!dir.exists(), "the folder goes when the last clone is dropped");
    }
}