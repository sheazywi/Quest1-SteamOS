//! Shared headset interface for both dashboards (`dashboard/src/main.rs` and
//! `dashboard/vr/src/lib.rs`): samples status from `/proc`, `/sys` and runtime files, reads the
//! installed Steam library, and performs actions over Steam, wpctl, systemctl and the
//! quest1-ui helper.
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{Read, Write},
    net::TcpStream,
    path::Path,
    process::Command,
    time::Duration,
};

/// One snapshot of the headset's status strings and booleans, as shown on the flat dashboard.
#[derive(Default, Clone, PartialEq)]
pub struct Stats {
    pub battery: String,
    pub charging: String,
    pub ram: String,
    pub gpu: String,
    pub cpu: String,
    pub hands: String,
    pub wifi: String,
    pub room: bool,
    pub tracking: String,
    pub link: bool,
    pub fps: String,
    pub refresh: String,
    pub detail: Detail,
}
/// The numbers behind the Performance page's graphs and its detail list (2026-12-17). `None` is "not read".
#[derive(Default, Clone, PartialEq)]
pub struct Detail {
    pub cpu: Option<f32>,
    pub gpu: Option<f32>,
    /// Memory in use, percent of the total, and the free and total amounts in MiB.
    pub ram_used: Option<f32>,
    pub ram_free: Option<u32>,
    pub ram_total: Option<u32>,
    pub swap_used: Option<u32>,
    pub fps: Option<f32>,
    pub hz: Option<f32>,
    /// The hottest of the SoC's sensors, and the battery's, in degrees C.
    pub soc_c: Option<f32>,
    pub battery_c: Option<f32>,
    pub gpu_mhz: Option<u32>,
    pub gpu_max_mhz: Option<u32>,
    /// The little and big cores' clocks.
    pub cpu_mhz: Option<(u32, u32)>,
    /// What the battery takes (+) or gives (-), in watts.
    pub watts: Option<f32>,
    /// The Wi-Fi's signal in dBm, its send rate in Mbit/s and its band in GHz (`wifi_link`).
    pub wifi_dbm: Option<i32>,
    pub wifi_mbps: Option<u32>,
    pub wifi_ghz: Option<f32>,
    /// SteamVR's own frame counters over the last sample (bridge.cpp `perf_stats`, the same numbers q1-perfhud
    /// shows): the application's and the compositor's GPU milliseconds per frame, the reprojected share (%) and the
    /// frames dropped.
    pub gpu_app_ms: Option<f32>,
    pub gpu_cmp_ms: Option<f32>,
    pub reproj: Option<f32>,
    pub drops: Option<u32>,
}
/// Reads a text file, trimmed; empty when missing.
fn read(path: &str) -> String {
    fs::read_to_string(path)
        .unwrap_or_default()
        .trim()
        .to_string()
}
/// The panels' rate chosen at boot, by the rule of quest1_refresh.h: the device tree's framerate rate when
/// the DSI bit clock is within 1 % of what that rate implies (638 426 880 Hz at 72 Hz, scaled by rate / 72),
/// else 72.
pub fn panel_rate() -> u32 {
    static RATE: std::sync::OnceLock<u32> = std::sync::OnceLock::new(); // fixed for the boot
    *RATE.get_or_init(read_panel_rate)
}
/// Uncached panel rate check, the rule of quest1_refresh.h: the device-tree rate confirmed by the bit clock.
fn read_panel_rate() -> u32 {
    let rate = fs::read(
        "/proc/device-tree/soc/qcom,mdss_mdp@c900000/qcom,mdss_dsi_sdc_lightman_video/qcom,mdss-dsi-panel-framerate",
    )
    .ok()
    .filter(|b| b.len() == 4 && b[0] == 0 && b[1] == 0 && b[2] == 0 && b[3] > 0)
    .map(|b| b[3] as u32)
    .unwrap_or(0);
    if rate == 0 {
        return 72;
    }
    let clock = match number(&read("/sys/class/graphics/fb0/dynamic_bitclk")) {
        Some(hz) => hz,
        None => return 72,
    };
    let expected = 638_426_880 * u64::from(rate) / 72;
    if clock >= expected - expected / 100 && clock <= expected + expected / 100 {
        return rate;
    }
    eprintln!(
        "q1-dashboard: WARNING: the device tree says {rate} Hz but the DSI bit clock is {clock} Hz, \
         not {} MHz within 1 %: pacing at 72 Hz",
        expected / 1_000_000
    );
    72
}
/// Reads `iw dev wlan0 link`: signal, send rate, band. Run only while a page that shows it is open.
pub fn wifi_link() -> (Option<i32>, Option<u32>, Option<f32>) {
    let Ok(out) = Command::new("/usr/bin/iw")
        .args(["dev", "wlan0", "link"])
        .output()
    else {
        return (None, None, None);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let find = |key: &str| {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(key).map(str::trim))
    };
    (
        find("signal:").and_then(|v| v.split_whitespace().next()?.parse().ok()),
        find("tx bitrate:")
            .and_then(|v| v.split_whitespace().next()?.parse::<f32>().ok())
            .map(|v| v.round() as u32),
        find("freq:")
            .and_then(|v| v.split_whitespace().next()?.parse::<f32>().ok())
            .map(|v| v / 1000.),
    )
}
/// Builds the Performance page's detailed readings from the CPU load, free memory and the
/// already-read `/proc/meminfo`, frame-rate and measured-Hz strings.
fn detail(load: Option<u64>, free: Option<u64>, mem: &str, fps: &str, hz: Option<f64>) -> Detail {
    let kib = |key: &str| {
        mem.lines()
            .find_map(|l| number(l.strip_prefix(key)?.strip_prefix(':')?))
    };
    let (total, swap_total, swap_free) = (kib("MemTotal"), kib("SwapTotal"), kib("SwapFree"));
    let hottest = (0..40)
        .filter_map(|i| {
            let dir = format!("/sys/class/thermal/thermal_zone{i}");
            read(&format!("{dir}/type"))
                .starts_with("tsens_tz")
                .then(|| number(&read(&format!("{dir}/temp"))))?
        })
        .max()
        // the sensors report tenths of a degree
        .map(|t| t as f32 / 10.);
    let khz = |cpu: u32| {
        number(&read(&format!(
            "/sys/devices/system/cpu/cpu{cpu}/cpufreq/scaling_cur_freq"
        )))
        .map(|v| (v / 1000) as u32)
    };
    let hz_of = |s: &str| number(s).map(|v| v as u32 / 1_000_000);
    let battery = |key: &str| {
        read(&format!("/sys/class/power_supply/battery/{key}"))
            .parse::<i64>()
            .ok()
    };
    Detail {
        cpu: load.map(|v| v as f32),
        gpu: number(&read("/sys/class/kgsl/kgsl-3d0/gpu_busy_percentage")).map(|v| v as f32),
        ram_used: total
            .zip(free)
            .map(|(t, f)| 100. - f as f32 * 1024. * 100. / t as f32),
        ram_free: free.map(|v| v as u32),
        ram_total: total.map(|v| (v / 1024) as u32),
        swap_used: swap_total
            .zip(swap_free)
            .map(|(t, f)| (t.saturating_sub(f) / 1024) as u32),
        fps: fps.split_whitespace().next().and_then(|v| v.parse().ok()),
        hz: hz.map(|v| v as f32),
        soc_c: hottest,
        battery_c: battery("temp").map(|t| t as f32 / 10.),
        gpu_mhz: hz_of(&read("/sys/class/kgsl/kgsl-3d0/gpuclk")),
        gpu_max_mhz: hz_of(&read("/sys/class/kgsl/kgsl-3d0/max_gpuclk")),
        cpu_mhz: khz(0).zip(khz(4)),
        // microamps x microvolts; positive while charging
        watts: battery("current_now")
            .zip(battery("voltage_now"))
            .map(|(i, v)| (i as f64 * v as f64 / 1e12) as f32),
        ..Default::default()
    }
}
/// First whitespace-separated integer on a line.
fn number(text: &str) -> Option<u64> {
    text.split_whitespace().next()?.parse().ok()
}
/// Formats an optional number with `unit`, or an em dash when unavailable.
fn display(n: Option<u64>, unit: &str) -> String {
    n.map(|v| format!("{v}{unit}"))
        .unwrap_or_else(|| "—".into())
}
/// `(total, idle)` jiffies from the aggregate line of `/proc/stat`.
fn cpu() -> Option<(u64, u64)> {
    let text = read("/proc/stat");
    let vals: Vec<u64> = text
        .lines()
        .next()?
        .split_whitespace()
        .skip(1)
        .take(8)
        .filter_map(|n| n.parse().ok())
        .collect();
    Some((vals.iter().sum(), vals.get(3)? + vals.get(4)?))
}
/// The compositor's latest fps from the tail of its log, "Idle" while the panels are off and
/// "—" when the log is stale or missing.
fn frame_rate() -> String {
    if Path::new("/tmp/quest1-panels-off").exists() {
        return "Idle".into();
    }
    let Ok(mut file) = fs::File::open("/tmp/quest1-compat-vrcompositor.log") else {
        return "—".into();
    };
    use std::io::{Seek, SeekFrom};
    let Ok(meta) = file.metadata() else {
        return "—".into();
    };
    if !meta
        .modified()
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|dt| dt.as_secs() < 10)
    {
        return "—".into();
    }
    let _ = file.seek(SeekFrom::Start(meta.len().saturating_sub(8192)));
    let mut bytes = vec![];
    let _ = file.take(8192).read_to_end(&mut bytes);
    for line in String::from_utf8_lossy(&bytes)
        .lines()
        .rev()
        .filter(|l| l.contains("display:"))
    {
        if let Some((left, _)) = line.split_once(" fps")
            && let Some(fps) = left
                .split_whitespace()
                .last()
                .and_then(|s| s.parse::<f32>().ok())
        {
            return format!("{fps:.1} fps");
        }
    }
    "—".into()
}
/// Takes one status sample. `previous` is the last `/proc/stat` reading (for CPU load) and
/// `last_submit` the last vrlink pose-submit counter (to detect a live stream).
pub fn sample(previous: &mut Option<(u64, u64)>, last_submit: &mut u32) -> Stats {
    let current = cpu();
    let load = current.zip(*previous).and_then(|((total, idle), (t, i))| {
        let dt = total.checked_sub(t)?;
        dt.checked_sub(idle.checked_sub(i)?)?
            .checked_mul(100)?
            .checked_div(dt)
    });
    *previous = current;
    let mut count = [0; 4];
    let link = fs::File::open("/dev/shm/quest1-vrlink-poses")
        .and_then(|mut f| f.read_exact(&mut count))
        .map(|_| u32::from_ne_bytes(count))
        .unwrap_or(0);
    let active = link != 0 && *last_submit != 0 && *last_submit != link;
    *last_submit = link;
    let mem = read("/proc/meminfo");
    let free = mem
        .lines()
        .find_map(|line| number(line.strip_prefix("MemAvailable:")?))
        .map(|n| n / 1024);
    let fps = frame_rate();
    let hz = read("/sys/class/graphics/fb0/measured_fps")
        .parse::<f64>()
        .ok()
        .filter(|hz| (40.0..=120.0).contains(hz) && !Path::new("/tmp/quest1-panels-off").exists());
    Stats {
        detail: detail(load, free, &mem, &fps, hz),
        battery: display(
            number(&read("/sys/class/power_supply/battery/capacity")),
            "%",
        ),
        charging: read("/sys/class/power_supply/battery/status"),
        ram: display(free, " MiB free"),
        cpu: display(load, "%"),
        gpu: display(
            number(&read("/sys/class/kgsl/kgsl-3d0/gpu_busy_percentage")),
            "%",
        ),
        hands: read("/tmp/quest1-hands-mode"),
        tracking: if Path::new("/tmp/quest1-unworn").exists() {
            "Unworn".into()
        } else {
            read("/run/q1track/map-state")
        },
        wifi: read("/sys/class/net/wlan0/operstate"),
        link: active,
        room: Path::new("/tmp/quest1-passthrough").exists(),
        fps,
        refresh: read("/sys/class/graphics/fb0/measured_fps")
            .parse::<f64>()
            .ok()
            .filter(|hz| {
                (40.0..=120.0).contains(hz) && !Path::new("/tmp/quest1-panels-off").exists()
            })
            .map(|hz| format!("{hz:.1} Hz   /   {:.2} ms", 1000.0 / hz))
            .unwrap_or_else(|| "Panel idle".into()),
    }
}
/// Parses an appmanifest `.acf`: `(appid, name)` if the app is fully installed (StateFlags
/// bit 4 set).
fn manifest(text: &str) -> Option<(u32, String)> {
    let value = |key: &str| {
        text.lines().find_map(|l| {
            let mut words = l.split('"');
            words.next()?;
            if words.next()? != key {
                return None;
            }
            words.next()?;
            words.next().map(str::to_string)
        })
    };
    let id = value("appid")?.parse::<u32>().ok()?;
    let title = value("name")?.chars().take(128).collect::<String>();
    (id > 0 && !title.is_empty() && value("StateFlags")?.parse::<u32>().ok()? & 4 != 0)
        .then_some((id, title))
}
/// Reads a small manifest file (under 1 MiB), or `None` if missing/larger.
fn metadata_text(path: &Path) -> Option<String> {
    let mut text = String::new();
    let file = fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    file.take(1024 * 1024).read_to_string(&mut text).ok()?;
    (text.len() < 1024 * 1024).then_some(text)
}
/// The text of every app manifest in every Steam library folder.
fn manifest_texts() -> Vec<String> {
    let base = env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default()
        .join(".local/share/Steam/steamapps");
    let mut paths = vec![base.clone()];
    if let Some(content) = metadata_text(&base.join("libraryfolders.vdf")) {
        for line in content.lines() {
            let parts: Vec<_> = line.split('"').collect();
            if parts.get(1) == Some(&"path")
                && parts.len() >= 5
                && Path::new(parts[3]).is_absolute()
            {
                paths.push(Path::new(parts[3]).join("steamapps"))
            }
        }
    }
    paths.sort();
    paths.dedup();
    let mut out = vec![];
    for p in paths {
        for f in fs::read_dir(p).into_iter().flatten().flatten() {
            let path = f.path();
            if path.extension().is_some_and(|s| s == "acf")
                && let Some(text) = metadata_text(&path)
            {
                out.push(text)
            }
        }
    }
    out
}
/// Installed games `(appid, title)`, sorted by title.
pub fn games() -> Vec<(u32, String)> {
    let mut list: Vec<_> = manifest_texts()
        .iter()
        .filter_map(|s| manifest(s))
        .collect();
    list.sort_by_key(|(_, name)| name.to_lowercase());
    list.dedup();
    list
}
/// Installed games' size on disk and the time of their last update (Steam's manifest keys), newest first: Home's
/// "Recently updated on this device".
pub fn updates() -> Vec<(u32, u64, u64)> {
    let mut list: Vec<_> = manifest_texts().iter().filter_map(|s| update(s)).collect();
    list.sort_by_key(|u| std::cmp::Reverse(u.2));
    list
}
/// `(appid, size on disk, last updated)` from an appmanifest, if it has a LastUpdated time.
fn update(text: &str) -> Option<(u32, u64, u64)> {
    let (id, _) = manifest(text)?;
    let number = |key: &str| {
        text.lines().find_map(|l| {
            let mut words = l.split('"');
            words.next()?;
            if words.next()? != key {
                return None;
            }
            words.next()?;
            words.next()?.parse::<u64>().ok()
        })
    };
    Some((
        id,
        number("SizeOnDisk").unwrap_or(0),
        number("LastUpdated")?,
    ))
}
#[test]
fn updates_read_the_manifest() {
    let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"413150\"\n\t\"name\"\t\t\"Stardew Valley\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"LastUpdated\"\t\t\"1765833060\"\n\t\"SizeOnDisk\"\t\t\"19971178496\"\n}\n";
    assert_eq!(update(acf), Some((413150, 19_971_178_496, 1_765_833_060)));
}
#[derive(Clone, Copy, PartialEq, Debug)]
#[allow(dead_code)]
pub enum Action {
    Stream(u32),
    Desktop,
    StopStream,
    VrStream,
    StopVrStream,
    /// a PC game in VR: SteamVR on the PC, Steam Link VR, then the game
    StreamVr(u32),
    Start(u32),
    Volume(bool),
    Mute,
    Hands(bool),
    Room(bool),
    Wifi,
    Blue,
    Sleep,
    Restart,
    Shutdown,
    Power,
    Performance,
    Library,
    Link,
}
/// Switches controller/hands mode through the q1qam HTTP control socket on port 8765.
fn hands(enabled: bool) -> Option<bool> {
    let token = read("/run/q1qam/token");
    if token.len() != 32 || !token.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let body = json!({"mode":if enabled{"hands"}else{"controllers"}}).to_string();
    let timeout = Duration::from_secs(2);
    let mut c = TcpStream::connect_timeout(&([127, 0, 0, 1], 8765).into(), timeout).ok()?;
    c.set_read_timeout(Some(timeout)).ok()?;
    c.set_write_timeout(Some(timeout)).ok()?;
    write!(c,"POST /hands HTTP/1.1\r\nHost: 127.0.0.1:8765\r\nX-Q1QAM-Auth: {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).ok()?;
    let mut data = String::new();
    c.take(4096).read_to_string(&mut data).ok()?;
    Some(serde_json::from_str::<Value>(data.split_once("\r\n\r\n")?.1).ok()?["ok"] == true)
}
/// Runs an action and reports only success/failure.
pub fn perform(action: Action) -> bool {
    attempt(action).is_ok()
}
/// Err holds why a PC game did not start: Steam's k_ERemoteClientLaunch code, 0 when unknown.
pub fn attempt(action: Action) -> Result<(), u8> {
    if !cfg!(target_os = "linux")
        || !Path::new("/run/q1track").is_dir()
        || env::var("USER").as_deref() != Ok("steamos")
    {
        return Err(0);
    }
    use Action::*;
    // SteamVR on the PC takes up to 30 s to start, and its end up to 10
    let limit = match action {
        VrStream => "35",
        StreamVr(_) => "60",
        Stream(_) => "40",
        StopVrStream | StopStream => "12",
        _ => "5",
    };
    let run = |program: &str, args: &[&str]| {
        let out = Command::new("timeout")
            .env_remove("LD_PRELOAD")
            .env_remove("LD_LIBRARY_PATH")
            .args(["-k", "1", limit, program])
            .args(args)
            .output();
        match out.ok().and_then(|out| out.status.code()) {
            Some(0) => Ok(()),
            Some(code @ 101..=199) => Err((code - 100) as u8),
            _ => Err(0),
        }
    };
    let command = |program: &str, args: &[&str]| run(program, args).is_ok();
    let steam = |url: &str| {
        command(
            "/usr/bin/env",
            &[
                "LD_LIBRARY_PATH=/home/steamos/.local/share/Steam/steamrtarm64",
                "/home/steamos/.local/share/Steam/steamrtarm64/steam",
                "-ifrunning",
                url,
            ],
        )
    };
    let done = match action {
        Stream(id) => return run("/usr/local/bin/q1-ui", &["stream", &id.to_string()]),
        StreamVr(id) => return run("/usr/local/bin/q1-ui", &["stream", &id.to_string(), "vr"]),
        Desktop => command("/usr/local/bin/q1-ui", &["desktop"]),
        StopStream => command("/usr/local/bin/q1-ui", &["stop-stream"]),
        VrStream => command("/usr/local/bin/q1-ui", &["vr-stream"]),
        StopVrStream => command("/usr/local/bin/q1-ui", &["stop-vr-stream"]),
        Volume(up) => command(
            "wpctl",
            &[
                "set-volume",
                "-l",
                "1.0",
                "@DEFAULT_AUDIO_SINK@",
                if up { "5%+" } else { "5%-" },
            ],
        ),
        Mute => command("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]),
        Hands(enable) => hands(enable) == Some(true),
        Room(on) => {
            let p = "/tmp/quest1-passthrough";
            if on {
                fs::File::create_new(p).is_ok()
            } else {
                fs::remove_file(p).is_ok()
            }
        }
        Start(id) => steam(&format!("steam://rungameid/{id}")),
        Wifi => steam("steam://settings/internet"),
        Blue => steam("steam://settings/bluetooth"),
        Library => steam("steam://open/library"),
        Link => steam("steam://settings/remoteplay"),
        Performance => steam("steam://settings/performance"),
        Sleep => command("systemctl", &["suspend"]),
        Restart => command("systemctl", &["reboot"]),
        Shutdown => command("systemctl", &["poweroff"]),
        Power => steam("steam://longpowerpress"),
    };
    if done { Ok(()) } else { Err(0) }
}
#[test]
fn installed() {
    let data = "\"appid\" \"42\"\n\"name\" \"Demo\"\n\"StateFlags\" \"4\"";
    assert_eq!(manifest(data), Some((42, "Demo".into())));
    assert!(manifest(&data.replace("\"4\"", "\"1\"")).is_none());
    assert!(manifest(&data.replace("42", "invalid")).is_none())
}
