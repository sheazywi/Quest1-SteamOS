//! q1-led: the Quest 1's power LED (PMI8998 RGB LED, /sys/class/leds/{red,green,blue}) and effects.
//!
//! Replaces src/q1led/q1led.c while preserving the exact CLI (`daemon`, `set`, `get`, `list`),
//! `/etc/quest1/led.conf` format, sudoers key allowlist, and all 23 effects.

use std::{
    env,
    ffi::CString,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        io::{AsRawFd, RawFd},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const CONF: &str = "/etc/quest1/led.conf";
const LEDS: &str = "/sys/class/leds";
const PSY: &str = "/sys/class/power_supply";
const STANDBY: &str = "/run/quest1-standby";
const STOCK_BRIGHTNESS: f32 = 0.2745; // Meta's light HAL scales each channel by 70/255
const MAX_COLORS: usize = 8;

/// Battery percentage below which the low-battery warning takes over.
const LOW_BATTERY_PERCENT: i32 = 10;
/// Maximum number of lines kept in `led.conf` when `set` rewrites it.
const MAX_CONF_LINES: usize = 64;
/// How often the daemon re-reads `led.conf`.
const CONF_POLL_INTERVAL: Duration = Duration::from_millis(250);
/// How often the battery/power state is refreshed.
const BATTERY_POLL_INTERVAL: Duration = Duration::from_secs(1);
/// How often load/temperature sensors are sampled while an effect needs them.
const SENSOR_POLL_INTERVAL: Duration = Duration::from_millis(250);
/// Sleep between frames for animated effects and idle/steady effects.
const ANIMATED_FRAME_SLEEP: Duration = Duration::from_millis(20);
const IDLE_FRAME_SLEEP: Duration = Duration::from_millis(250);

const KNOWN_KEYS: &[&str] = &[
    "override",
    "effect",
    "speed",
    "brightness",
    "floor",
    "alerts",
    "standby",
    "source",
    "color",
    "colors",
];

const NAMED_COLORS: &[(&str, u32)] = &[
    ("red", 0xff0000),
    ("green", 0x00ff00),
    ("blue", 0x0000ff),
    ("white", 0xffffff),
    ("orange", 0xff4600),
    ("yellow", 0xffc800),
    ("cyan", 0x00ffff),
    ("magenta", 0xff00ff),
    ("purple", 0x8000ff),
    ("pink", 0xff3070),
    ("warm", 0xff8030),
    ("black", 0x000000),
    ("off", 0x000000),
];

const EFFECTS: &[&str] = &[
    "battery            the battery state, as on the stock Quest 1 (default)",
    "off                off",
    "static             one colour (color)",
    "breathing          fades in and out, 4 s a breath (color; several colours: each in turn)",
    "breathing_spectrum breathing while the hue goes round",
    "spectrum           the hue goes round, 10 s a turn (alias: rainbow)",
    "strobe             short flashes, 10 a second (color)",
    "blink              on and off, half a second each (color)",
    "heartbeat          two beats and a rest, 72 a minute (color)",
    "gradient           crossfades through the colours, 3 s each (colors)",
    "jump               switches through the colours, 1 s each (colors)",
    "swap               each colour fades in and out in turn (colors)",
    "random             a random colour every 2 s, crossfaded",
    "candle             a candle's flicker (color)",
    "fire               a fire's flicker, redder and wilder (color)",
    "twinkle            a dim colour with sparkles (colors: base, sparkle)",
    "police             red twice, blue twice (colors)",
    "lightning          a dark sky with strikes now and then (color)",
    "sunrise            night, dawn, day and back, 2 minutes a cycle",
    "battery_gauge      the charge: red (empty) to green (full)",
    "load               the GPU's (source=gpu) or the CPUs' (source=cpu) load: green to red",
    "temperature        the SoC's temperature: blue (35 C) to red (80 C)",
    "audio              the level of the headset's sound",
];

static QUIT: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    QUIT.store(true, Ordering::Relaxed);
}

/// A colour with linear-ish channels in 0..1 (one channel per LED).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rgb {
    r: f32,
    g: f32,
    b: f32,
}

impl Rgb {
    /// Splits a 24-bit `0xRRGGBB` value into 0..1 channels.
    const fn from_u32(v: u32) -> Self {
        Self {
            r: ((v >> 16) & 255) as f32 / 255.0,
            g: ((v >> 8) & 255) as f32 / 255.0,
            b: (v & 255) as f32 / 255.0,
        }
    }

    /// Linear interpolation towards `other`; `t` of 0 keeps `self`, 1 gives `other`.
    fn mix(self, other: Self, t: f32) -> Self {
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
        }
    }

    /// Multiplies every channel by `k`.
    fn scale(self, k: f32) -> Self {
        Self {
            r: self.r * k,
            g: self.g * k,
            b: self.b * k,
        }
    }
}

/// Parsed `led.conf`: effect selection, colours, timing and alert settings.
#[derive(Clone, Debug)]
struct Conf {
    effect: String,
    override_: bool,
    shown: String,
    colors: Vec<Rgb>,
    speed: f32,
    brightness: f32,
    floor: f32,
    alerts: bool,
    standby: String,
    source: String,
}

impl Default for Conf {
    fn default() -> Self {
        Self {
            effect: "battery".into(),
            override_: true,
            shown: "battery".into(),
            colors: Vec::new(),
            speed: 1.0,
            brightness: STOCK_BRIGHTNESS,
            floor: 0.0,
            alerts: true,
            standby: "battery".into(),
            source: "gpu".into(),
        }
    }
}

/// Parses a colour name or six-digit `RRGGBB` value (with optional leading spaces/`#`).
fn parse_color(s: &str) -> Option<Rgb> {
    let trimmed = s.trim_start_matches([' ', '#']).trim();
    for &(name, value) in NAMED_COLORS {
        if trimmed.eq_ignore_ascii_case(name) {
            return Some(Rgb::from_u32(value));
        }
    }
    if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        let value = u32::from_str_radix(trimmed, 16).ok()?;
        return Some(Rgb::from_u32(value));
    }
    None
}

/// Anything except `0`, `off` or `false` (case-insensitive) is true.
fn parse_bool(v: &str) -> bool {
    v != "0" && !v.eq_ignore_ascii_case("off") && !v.eq_ignore_ascii_case("false")
}

impl Conf {
    /// Parses `led.conf`; unknown keys are ignored and malformed lines skipped.
    fn parse_str(text: &str) -> Self {
        let mut conf = Self::default();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((key, value)) = trimmed.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            match key {
                "effect" => conf.effect = value.chars().take(31).collect(),
                "override" => conf.override_ = parse_bool(value),
                "color" | "colors" => {
                    conf.colors.clear();
                    for token in value.split([',', ' ']).filter(|t| !t.is_empty()) {
                        if conf.colors.len() >= MAX_COLORS {
                            break;
                        }
                        if let Some(rgb) = parse_color(token) {
                            conf.colors.push(rgb);
                        }
                    }
                }
                "speed" => {
                    conf.speed = value.parse::<f32>().unwrap_or(0.0).clamp(0.05, 20.0);
                }
                "brightness" => {
                    conf.brightness = value.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0);
                }
                "floor" => {
                    conf.floor = value.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0);
                }
                "alerts" => conf.alerts = parse_bool(value),
                "standby" => conf.standby = value.chars().take(15).collect(),
                "source" => conf.source = value.chars().take(15).collect(),
                _ => {}
            }
        }
        conf.shown = if conf.override_ {
            conf.effect.clone()
        } else {
            "battery".into()
        };
        conf
    }

    /// Reads `led.conf`, falling back to defaults if it is missing or unreadable.
    fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse_str(&text),
            Err(_) => Self::default(),
        }
    }

    /// Colour at index `i` (cycling through the configured colours), or `default_color` when the
    /// config has none.
    fn color_or(&self, i: usize, default_color: u32) -> Rgb {
        if !self.colors.is_empty() {
            self.colors[i % self.colors.len()]
        } else {
            Rgb::from_u32(default_color)
        }
    }

    /// Formats the config for `q1-led get`, one `key=value` per line in a fixed order.
    fn format_get(&self) -> String {
        let mut out = format!(
            "override={}\neffect={}\nspeed={}\nbrightness={}\nfloor={}\nalerts={}\nstandby={}\nsource={}\ncolors=",
            i32::from(self.override_),
            self.effect,
            fmt_g(self.speed),
            fmt_g(self.brightness),
            fmt_g(self.floor),
            i32::from(self.alerts),
            self.standby,
            self.source,
        );
        for (i, c) in self.colors.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{:02x}{:02x}{:02x}",
                (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
                (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
                (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
            ));
        }
        out.push('\n');
        out
    }
}

fn fmt_g(x: f32) -> String {
    // Match printf("%g") for typical LED numbers (clean decimals without trailing zeroes).
    let s = format!("{x:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

// --- system state ---

/// Snapshot of the inputs effects can react to: battery, charging, standby, load, temperature
/// and audio level.
#[derive(Default)]
struct Sys {
    level: i32,
    charging: bool,
    full: bool,
    standby: bool,
    load: f32,
    temp: f32,
    audio: f32,
}

/// Reads a sysfs integer, returning `default` when the file is missing or malformed.
fn read_int(path: &str, default: i32) -> i32 {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(default)
}

/// Refreshes battery level/charging/full and standby state from sysfs and the standby flag file.
fn read_battery(sys: &mut Sys) {
    sys.level = read_int(&format!("{PSY}/battery/capacity"), 50);
    let status = fs::read_to_string(format!("{PSY}/battery/status"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let external_power = read_int(&format!("{PSY}/usb/online"), 0) != 0
        || read_int(&format!("{PSY}/dc/online"), 0) != 0;
    sys.full = status == "Full";
    sys.charging = sys.full || status == "Charging" || external_power;
    sys.standby = Path::new(STANDBY).exists();
}

/// Tracks aggregate CPU idle/total jiffies between reads to estimate load.
#[derive(Default)]
struct CpuReader {
    prev_idle: u64,
    prev_total: u64,
}

impl CpuReader {
    /// Returns CPU load 0..1 since the previous call, or 0 when `/proc/stat` is unusable.
    fn read(&mut self) -> f32 {
        let Ok(text) = fs::read_to_string("/proc/stat") else {
            return 0.0;
        };
        let Some(line) = text.lines().next() else {
            return 0.0;
        };
        let mut values = [0u64; 8];
        let mut count = 0;
        for (i, token) in line.split_whitespace().skip(1).take(8).enumerate() {
            if let Ok(value) = token.parse::<u64>() {
                values[i] = value;
                count = i + 1;
            }
        }
        if count < 4 {
            return 0.0;
        }
        // Field 3 is idle, field 4 is iowait; both count as non-busy time.
        let idle = values[3].saturating_add(values[4]);
        let total: u64 = values.iter().sum();
        let load = if total > self.prev_total {
            1.0 - idle.saturating_sub(self.prev_idle) as f32 / (total - self.prev_total) as f32
        } else {
            0.0
        };
        self.prev_idle = idle;
        self.prev_total = total;
        load.clamp(0.0, 1.0)
    }
}

/// Caches the thermal-zone sysfs paths that belong to the SoC's tsens sensors.
struct TempReader {
    paths: Option<Vec<PathBuf>>,
}

impl TempReader {
    fn new() -> Self {
        Self { paths: None }
    }

    /// Scans `/sys/class/thermal` once for `tsens_tz_sensor*` zones and returns the hottest
    /// valid temperature in °C (0 when none is readable).
    fn read(&mut self) -> f32 {
        let paths = self.paths.get_or_insert_with(|| {
            let mut found = Vec::new();
            if let Ok(entries) = fs::read_dir("/sys/class/thermal") {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if !name.starts_with("thermal_zone") {
                        continue;
                    }
                    let type_path = entry.path().join("type");
                    if let Ok(zone_type) = fs::read_to_string(&type_path) {
                        if zone_type.trim().starts_with("tsens_tz_sensor") {
                            found.push(entry.path().join("temp"));
                            if found.len() >= 32 {
                                break;
                            }
                        }
                    }
                }
            }
            found
        });
        let mut max_celsius = 0.0f32;
        for path in paths {
            if let Some(path_str) = path.to_str() {
                // sysfs reports temperatures in tenths of a degree Celsius.
                let celsius = read_int(path_str, 0) as f32 / 10.0;
                if celsius > max_celsius && celsius < 150.0 {
                    max_celsius = celsius;
                }
            }
        }
        max_celsius
    }
}

// --- PipeWire audio level monitor ---

/// Runs `pw-record` as the PipeWire user and turns raw s16 mono samples into a smoothed 0..1
/// level with fast attack and ~0.3 s decay.
struct AudioMonitor {
    child: Option<Child>,
    fd: RawFd,
    env: f32,
    /// Odd byte left over between reads (samples are 16-bit).
    carry: Option<u8>,
    last_try: Option<Instant>,
}

impl AudioMonitor {
    fn new() -> Self {
        Self {
            child: None,
            fd: -1,
            env: 0.0,
            carry: None,
            last_try: None,
        }
    }

    /// Finds the non-root uid that owns a PipeWire socket under `/run/user`.
    fn pipewire_uid() -> Option<u32> {
        for entry in fs::read_dir("/run/user").ok()?.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') {
                continue;
            }
            let socket = entry.path().join("pipewire-0");
            if let Ok(meta) = fs::metadata(&socket) {
                if meta.uid() != 0 {
                    return Some(meta.uid());
                }
            }
        }
        None
    }

    /// Kills the recorder if running and resets the level.
    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.fd = -1;
        self.env = 0.0;
        self.carry = None;
    }

    /// Starts `pw-record` unless one is already running or the last attempt was under 3 s ago.
    fn start(&mut self) {
        if self.child.is_some() {
            return;
        }
        if self
            .last_try
            .is_some_and(|time| time.elapsed() < Duration::from_secs(3))
        {
            return;
        }
        self.last_try = Some(Instant::now());
        let Some(uid) = Self::pipewire_uid() else {
            return;
        };
        let mut cmd = Command::new("/usr/bin/pw-record");
        cmd.args([
            "--rate",
            "8000",
            "--channels",
            "1",
            "--format",
            "s16",
            "-P",
            "{ stream.capture.sink=true node.name=q1-led-level media.role=Production }",
            "-",
        ])
        .env_clear()
        .env("XDG_RUNTIME_DIR", format!("/run/user/{uid}"))
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        // SAFETY: only async-signal-safe syscalls inside pre_exec.
        unsafe {
            cmd.pre_exec(move || {
                if libc::setgroups(0, std::ptr::null()) != 0
                    || libc::setgid(uid) != 0
                    || libc::setuid(uid) != 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        if let Ok(child) = cmd.spawn() {
            if let Some(stdout) = child.stdout.as_ref() {
                let fd = stdout.as_raw_fd();
                // Make the pipe non-blocking so `level` never stalls the LED loop.
                unsafe {
                    let flags = libc::fcntl(fd, libc::F_GETFL);
                    if flags >= 0 {
                        libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
                    }
                }
                self.fd = fd;
            }
            self.child = Some(child);
        }
    }

    /// Drains available samples, updates the envelope (fast attack, `dt`-scaled release), and
    /// returns the current level 0..1.
    fn level(&mut self, dt: f32) -> f32 {
        if let Some(child) = self.child.as_mut() {
            if matches!(child.try_wait(), Ok(Some(_))) {
                self.child = None;
                self.fd = -1;
                self.carry = None;
            }
        }
        let mut buf = [0u8; 4096];
        let mut sum = 0.0f64;
        let mut n = 0usize;
        while self.fd >= 0 {
            let start = if let Some(byte) = self.carry.take() {
                buf[0] = byte;
                1
            } else {
                0
            };
            // SAFETY: buf is valid for writing up to buf.len() - start bytes.
            let r =
                unsafe { libc::read(self.fd, buf[start..].as_mut_ptr().cast(), buf.len() - start) };
            if r <= 0 {
                if start == 1 {
                    self.carry = Some(buf[0]);
                }
                break;
            }
            let total = start + r as usize;
            let pairs = total / 2;
            for i in 0..pairs {
                let sample = i16::from_le_bytes([buf[i * 2], buf[i * 2 + 1]]) as f64;
                sum += sample * sample;
                n += 1;
            }
            if total % 2 == 1 {
                self.carry = Some(buf[total - 1]);
            }
        }
        if n > 0 {
            let rms = (sum / n as f64).sqrt() as f32 / 32768.0;
            let db = if rms > 1e-6 {
                20.0 * rms.log10()
            } else {
                -120.0
            };
            // Map -45 dBFS (and below) to 0 and -5 dBFS (and above) to 1.
            let level = ((db + 45.0) / 40.0).clamp(0.0, 1.0);
            if level > self.env {
                self.env = level;
            }
        }
        self.env *= (-dt / 0.3).exp();
        self.env
    }
}

impl Drop for AudioMonitor {
    fn drop(&mut self) {
        self.stop();
    }
}

// --- color math & effects ---

/// Converts HSV (hue in turns, saturation/value 0..1) to RGB.
fn hsv(mut hue: f32, saturation: f32, value: f32) -> Rgb {
    hue %= 1.0;
    if hue < 0.0 {
        hue += 1.0;
    }
    let sector = (hue * 6.0).floor();
    let fraction = hue * 6.0 - sector;
    let p = value * (1.0 - saturation);
    let q = value * (1.0 - fraction * saturation);
    let t = value * (1.0 - (1.0 - fraction) * saturation);
    match (sector as i32) % 6 {
        0 => Rgb {
            r: value,
            g: t,
            b: p,
        },
        1 => Rgb {
            r: q,
            g: value,
            b: p,
        },
        2 => Rgb {
            r: p,
            g: value,
            b: t,
        },
        3 => Rgb {
            r: p,
            g: q,
            b: value,
        },
        4 => Rgb {
            r: t,
            g: p,
            b: value,
        },
        _ => Rgb {
            r: value,
            g: p,
            b: q,
        },
    }
}

/// Applies the perceptual floor: 0 stays at `floor`, 1 reaches 1, with gamma 2.2 between.
fn perc(x: f32, floor: f32) -> f32 {
    floor + (1.0 - floor) * x.clamp(0.0, 1.0).powf(2.2)
}

/// Smooth cosine easing on 0..1.
fn ease(t: f32) -> f32 {
    0.5 - 0.5 * (std::f32::consts::PI * t.clamp(0.0, 1.0)).cos()
}

/// Small xorshift32 generator (deterministic, seeded from the wall clock).
struct Rng(u32);

impl Rng {
    /// Next uniform float in 0..1.
    fn next_f32(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

/// Per-effect animation state, reset when the effect changes.
#[derive(Default)]
struct FxState {
    /// General envelope/decay value (reused by several effects).
    a: f32,
    /// Second envelope (number of lightning strikes).
    b: f32,
    /// Target value for candle/fire flicker.
    target: f32,
    /// Time of the next random event.
    next: f32,
    /// Current crossfade endpoints and start time.
    from: Rgb,
    to: Rgb,
    t0: f32,
}

/// The colour of the stock battery effect: red when low, green full, orange charging, white idle.
fn battery_color(sys: &Sys) -> Rgb {
    if sys.level < LOW_BATTERY_PERCENT && !sys.charging {
        return Rgb {
            r: 1.0,
            g: 0.0,
            b: 0.0,
        };
    }
    if sys.full || (sys.charging && sys.level >= 98) {
        return Rgb {
            r: 0.0,
            g: 1.0,
            b: 0.0,
        };
    }
    if sys.charging {
        return Rgb {
            r: 1.0,
            g: 0x46 as f32 / 255.0,
            b: 0.0,
        };
    }
    Rgb {
        r: 1.0,
        g: 1.0,
        b: 1.0,
    }
}

/// Whether an effect changes over time (and so needs the fast frame loop).
fn animated(effect: &str) -> bool {
    !matches!(effect, "battery" | "static" | "off" | "battery_gauge")
}

/// Fallback palette for gradient/jump/swap when no colours are configured.
const DEFAULT_GRADIENT: [Rgb; 3] = [
    Rgb {
        r: 1.0,
        g: 0.0,
        b: 0.0,
    },
    Rgb {
        r: 0.0,
        g: 1.0,
        b: 0.0,
    },
    Rgb {
        r: 0.0,
        g: 0.0,
        b: 1.0,
    },
];

/// Keyframes for the sunrise effect: night, dawn, day glow, full day.
const SUNRISE_KEYS: [Rgb; 4] = [
    Rgb {
        r: 0.05,
        g: 0.0,
        b: 0.1,
    },
    Rgb {
        r: 1.0,
        g: 0.05,
        b: 0.0,
    },
    Rgb {
        r: 1.0,
        g: 0.35,
        b: 0.05,
    },
    Rgb {
        r: 1.0,
        g: 0.8,
        b: 0.5,
    },
];

/// Computes the colour of the configured effect at time `time` (seconds since the effect
/// started) with frame delta `delta`.
fn render(
    conf: &Conf,
    sys: &Sys,
    state: &mut FxState,
    rng: &mut Rng,
    time: f32,
    delta: f32,
) -> Rgb {
    let speed = conf.speed;
    let floor = conf.floor;
    match conf.shown.as_str() {
        "off" => Rgb::default(),
        "battery" => battery_color(sys),
        "static" => conf.color_or(0, 0xffffff),
        "breathing" => {
            let phase = time * speed / 4.0;
            conf.color_or(phase as usize, 0x00a0ff).scale(perc(
                0.5 - 0.5 * (std::f32::consts::TAU * phase).cos(),
                floor,
            ))
        }
        "breathing_spectrum" => hsv(time * speed / 24.0, 1.0, 1.0).scale(perc(
            0.5 - 0.5 * (std::f32::consts::TAU * time * speed / 4.0).cos(),
            floor,
        )),
        "spectrum" | "rainbow" => hsv(time * speed / 10.0, 1.0, 1.0),
        "strobe" => {
            let phase = (time * speed * 10.0) % 1.0;
            if phase * 0.1 / speed < 0.03 {
                conf.color_or((time * speed * 10.0) as usize, 0xffffff)
            } else {
                Rgb::default()
            }
        }
        "blink" => {
            if (time * speed) % 1.0 < 0.5 {
                conf.color_or((time * speed) as usize, 0xffffff)
            } else {
                conf.color_or(0, 0xffffff).scale(floor)
            }
        }
        "heartbeat" => {
            // Double beat: a strong pulse at 0 and a weaker echo at 0.22 s.
            let phase = ((time * speed * 1.2) % 1.0) / (1.2 * speed);
            let value = (-phase / 0.07).exp()
                + 0.7
                    * if phase > 0.22 {
                        (-(phase - 0.22) / 0.09).exp()
                    } else {
                        0.0
                    };
            conf.color_or(0, 0xff1030)
                .scale(perc(value.clamp(0.0, 1.0), floor))
        }
        "gradient" | "jump" | "swap" => {
            let count = if !conf.colors.is_empty() {
                conf.colors.len()
            } else {
                3
            };
            // Seconds per colour: gradient crossfades over 3 s, jump steps each second, swap
            // fades each colour over 2 s.
            let segment = match conf.shown.as_str() {
                "jump" => 1.0,
                "swap" => 2.0,
                _ => 3.0,
            };
            let phase = time * speed / segment;
            let index = phase as usize;
            let current = if !conf.colors.is_empty() {
                conf.colors[index % count]
            } else {
                DEFAULT_GRADIENT[index % count]
            };
            let next = if !conf.colors.is_empty() {
                conf.colors[(index + 1) % count]
            } else {
                DEFAULT_GRADIENT[(index + 1) % count]
            };
            let fraction = phase - index as f32;
            match conf.shown.as_str() {
                "jump" => current,
                "swap" => current.scale(perc((std::f32::consts::PI * fraction).sin(), floor)),
                _ => current.mix(next, ease(fraction)),
            }
        }
        "random" => {
            if time >= state.next {
                state.from = state.to;
                state.to = hsv(rng.next_f32(), 1.0, 1.0);
                state.t0 = time;
                state.next = time + 2.0 / speed;
                if state.a <= 0.0 {
                    state.from = state.to;
                    state.a = 1.0;
                }
            }
            state
                .from
                .mix(state.to, ease((time - state.t0) * speed / 0.8))
        }
        "candle" | "fire" => {
            let fire = conf.shown == "fire";
            if time >= state.next {
                state.target = if fire {
                    0.25 + 0.75 * rng.next_f32()
                } else {
                    0.55 + 0.45 * rng.next_f32()
                };
                state.next = time + (0.06 + 0.06 * rng.next_f32()) / speed;
            }
            state.a += (state.target - state.a)
                * (delta * if fire { 30.0 } else { 18.0 } * speed).clamp(0.0, 1.0);
            let hot = conf.color_or(0, if fire { 0xff3000 } else { 0xff7a1a });
            let cool = if fire {
                Rgb {
                    r: 1.0,
                    g: 0.05,
                    b: 0.0,
                }
            } else {
                hot
            };
            cool.mix(hot, state.a).scale(perc(state.a, floor))
        }
        "twinkle" => {
            if time >= state.next {
                state.a = 1.0;
                state.next = time + (0.2 + rng.next_f32()) / speed;
            }
            state.a *= (-delta * speed / 0.08).exp();
            let base = conf.color_or(0, 0x2040ff);
            let spark = if conf.colors.len() > 1 {
                conf.colors[1]
            } else {
                Rgb {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                }
            };
            base.scale(if floor > 0.0 { floor } else { 0.15 })
                .mix(spark, state.a)
        }
        "police" => {
            // Eight slots a second: two red flashes, a dark slot, two blue flashes, dark slots.
            let slot = (((time * speed) % 1.0) * 8.0) as i32;
            let first = conf.color_or(0, 0xff0000);
            let second = if conf.colors.len() > 1 {
                conf.colors[1]
            } else {
                Rgb {
                    r: 0.0,
                    g: 0.0,
                    b: 1.0,
                }
            };
            match slot {
                0 | 2 => first,
                4 | 6 => second,
                _ => Rgb::default(),
            }
        }
        "lightning" => {
            if time >= state.next {
                state.a = 1.0;
                state.b = (1 + (rng.next_f32() * 3.0) as i32) as f32;
                state.t0 = time;
                state.next = time + (1.5 + 4.0 * rng.next_f32()) / speed;
            }
            let since = time - state.t0;
            let mut flash_level = 0.0f32;
            for strike in 0..(state.b as i32) {
                let start = strike as f32 * 0.09;
                if since >= start {
                    flash_level = flash_level.max((-(since - start) / 0.05).exp());
                }
            }
            let flash = conf.color_or(0, 0xd0d8ff);
            let sky = Rgb {
                r: 0.0,
                g: 0.0,
                b: 0.05,
            };
            sky.mix(flash, flash_level)
        }
        "sunrise" => {
            let phase = (time * speed / 120.0) % 1.0;
            // Rises from 0 to 1 over the first half of the cycle and falls back over the second.
            let progress = if phase < 0.5 {
                phase * 2.0
            } else {
                2.0 - phase * 2.0
            };
            let scaled = progress * 3.0;
            let index = scaled.min(2.999) as usize;
            SUNRISE_KEYS[index]
                .mix(SUNRISE_KEYS[index + 1], scaled - index as f32)
                .scale(perc(0.1 + 0.9 * progress, floor))
        }
        "battery_gauge" => hsv((sys.level as f32 / 100.0).clamp(0.0, 1.0) / 3.0, 1.0, 1.0),
        "load" => hsv((1.0 - sys.load) / 3.0, 1.0, 1.0),
        "temperature" => hsv(
            0.66 * (1.0 - ((sys.temp - 35.0) / 45.0).clamp(0.0, 1.0)),
            1.0,
            1.0,
        ),
        "audio" => {
            let level = sys.audio;
            let color = if !conf.colors.is_empty() {
                conf.colors[0]
            } else {
                hsv(time * speed / 30.0 + 0.25 * level, 1.0, 1.0)
            };
            color.scale(perc(level, floor))
        }
        _ => battery_color(sys),
    }
}

/// Applies the standby and low-battery overrides ahead of the effect; returns the colour and
/// whether the effect is animated.
fn decide_output(
    conf: &Conf,
    sys: &Sys,
    fx: &mut FxState,
    rng: &mut Rng,
    time: f32,
    delta: f32,
) -> (Rgb, bool) {
    let standby = sys.standby && conf.standby != "effect";
    let warning = conf.alerts && sys.level < LOW_BATTERY_PERCENT && !sys.charging;
    if standby {
        let out = if conf.standby == "battery" && sys.charging {
            battery_color(sys)
        } else {
            Rgb::default()
        };
        (out, false)
    } else if warning {
        (
            Rgb {
                r: 1.0,
                g: 0.0,
                b: 0.0,
            },
            false,
        )
    } else {
        (
            render(conf, sys, fx, rng, time, delta),
            animated(&conf.shown),
        )
    }
}

/// Clamps a 0..1 channel, scales by the brightness and converts to LED units 0..255.
fn to255(x: f32, bright: f32) -> i32 {
    (x.clamp(0.0, 1.0) * bright * 255.0).round() as i32
}

// --- sysfs LED output ---

/// The three sysfs brightness files and their last written values.
struct Leds {
    files: [Option<File>; 3],
    cur: [i32; 3],
}

impl Leds {
    /// Opens the red, green and blue brightness files and disables their triggers.
    fn open() -> Self {
        let channels = ["red", "green", "blue"];
        let mut files = [None, None, None];
        for (i, name) in channels.iter().enumerate() {
            let _ = fs::write(format!("{LEDS}/{name}/trigger"), b"none");
            files[i] = OpenOptions::new()
                .write(true)
                .open(format!("{LEDS}/{name}/brightness"))
                .ok();
        }
        Self {
            files,
            cur: [-1, -1, -1],
        }
    }

    /// Writes changed channel values with `pwrite`; remembers the value only if the write matches.
    fn set(&mut self, red: i32, green: i32, blue: i32) {
        let values = [red, green, blue];
        for i in 0..3 {
            if values[i] == self.cur[i] {
                continue;
            }
            if let Some(file) = &self.files[i] {
                let text = values[i].to_string();
                let written =
                    unsafe { libc::pwrite(file.as_raw_fd(), text.as_ptr().cast(), text.len(), 0) };
                if written == text.len() as isize {
                    self.cur[i] = values[i];
                }
            }
        }
    }
}

/// Modification time (seconds, nanoseconds) used to notice config edits.
fn conf_mtime(path: &Path) -> Option<(i64, i64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.mtime(), meta.mtime_nsec()))
}

/// Runs the LED loop until SIGTERM/SIGINT: reloads config, refreshes sensors and writes the
/// effect colour to sysfs.
fn daemon_main() -> i32 {
    unsafe {
        libc::signal(libc::SIGTERM, on_signal as *const () as usize);
        libc::signal(libc::SIGINT, on_signal as *const () as usize);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(1);
    let mut rng = Rng(0x9e37_79b9u32 ^ seed.wrapping_mul(2_654_435_761));
    let mut leds = Leds::open();
    let conf_path = Path::new(CONF);
    let mut conf = Conf::load(conf_path);
    let mut conf_mtime_seen = conf_mtime(conf_path);
    let mut sys = Sys::default();
    read_battery(&mut sys);
    let mut fx = FxState::default();
    let mut cpu = CpuReader::default();
    let mut temp = TempReader::new();
    let mut audio = AudioMonitor::new();

    let mut effect_start = Instant::now();
    let mut last_tick = effect_start;
    let mut last_conf_check = effect_start;
    let mut last_battery_check = effect_start;
    let mut last_sensor_check = effect_start
        .checked_sub(Duration::from_secs(1))
        .unwrap_or(effect_start);
    let mut previous_effect = String::new();
    eprintln!("q1-led: effect {}", conf.shown);

    while !QUIT.load(Ordering::Relaxed) {
        let now = Instant::now();
        let delta = now.duration_since(last_tick).as_secs_f32();
        last_tick = now;

        if now.duration_since(last_conf_check) >= CONF_POLL_INTERVAL {
            last_conf_check = now;
            let mtime = conf_mtime(conf_path);
            if mtime != conf_mtime_seen {
                conf_mtime_seen = mtime;
                conf = Conf::load(conf_path);
                eprintln!("q1-led: effect {}", conf.shown);
            }
        }
        if previous_effect != conf.shown {
            previous_effect.clone_from(&conf.shown);
            fx = FxState::default();
            effect_start = now;
            if conf.shown != "audio" {
                audio.stop();
            }
        }
        if now.duration_since(last_battery_check) >= BATTERY_POLL_INTERVAL {
            last_battery_check = now;
            read_battery(&mut sys);
        }

        let standby = sys.standby && conf.standby != "effect";
        let warning = conf.alerts && sys.level < LOW_BATTERY_PERCENT && !sys.charging;
        let visible = !standby && !warning;
        let wants_load = conf.shown == "load";
        let wants_temp = conf.shown == "temperature";
        if visible
            && (wants_load || wants_temp)
            && now.duration_since(last_sensor_check) >= SENSOR_POLL_INTERVAL
        {
            if wants_load {
                let load = if conf.source == "cpu" {
                    cpu.read()
                } else {
                    read_int("/sys/class/kgsl/kgsl-3d0/gpu_busy_percentage", 0) as f32 / 100.0
                };
                // Smooth the GPU/CPU load so the colour does not jump frame to frame.
                sys.load += (load - sys.load) * 0.4;
            }
            if wants_temp {
                sys.temp = temp.read();
            }
            last_sensor_check = now;
        }
        if visible && conf.shown == "audio" {
            audio.start();
            sys.audio = audio.level(delta);
        } else if audio.child.is_some() {
            audio.stop();
            sys.audio = 0.0;
        }

        let (color, moving) = decide_output(
            &conf,
            &sys,
            &mut fx,
            &mut rng,
            now.duration_since(effect_start).as_secs_f32(),
            delta,
        );
        let brightness = if conf.override_ {
            conf.brightness
        } else {
            STOCK_BRIGHTNESS
        };
        leds.set(
            to255(color.r, brightness),
            to255(color.g, brightness),
            to255(color.b, brightness),
        );

        thread::sleep(if moving {
            ANIMATED_FRAME_SLEEP
        } else {
            IDLE_FRAME_SLEEP
        });
    }
    audio.stop();
    leds.set(0, 0, 0);
    0
}

/// Applies `key=value` updates to `led.conf` atomically, replacing existing keys (with `color`
/// and `colors` aliased) and keeping unknown lines intact.
fn apply_set(path: &Path, args: &[String]) -> Result<(), (i32, String)> {
    let mut lines: Vec<String> = fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .take(MAX_CONF_LINES)
        .map(String::from)
        .collect();

    for arg in args {
        let Some((key, _)) = arg.split_once('=') else {
            return Err((2, format!("q1-led: not key=value: {arg}")));
        };
        if key.is_empty() {
            return Err((2, format!("q1-led: not key=value: {arg}")));
        }
        if !KNOWN_KEYS.contains(&key) || arg.contains(['\r', '\n']) {
            return Err((2, format!("q1-led: unknown key or a line break: {arg}")));
        }
        let is_color = key == "color" || key == "colors";
        let existing = lines.iter().position(|line| {
            line.split_once('=').is_some_and(|(line_key, _)| {
                line_key == key || (is_color && (line_key == "color" || line_key == "colors"))
            })
        });
        if let Some(index) = existing {
            lines[index].clone_from(arg);
        } else {
            if lines.len() >= MAX_CONF_LINES {
                return Err((1, "q1-led: config full".into()));
            }
            lines.push(arg.clone());
        }
    }

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension(format!("conf.tmp.{}", std::process::id()));
    let mut content = String::new();
    for line in &lines {
        content.push_str(line);
        content.push('\n');
    }
    let mut file =
        File::create(&tmp).map_err(|e| (1, format!("q1-led: {}: {e}", path.display())))?;
    file.write_all(content.as_bytes())
        .map_err(|e| (1, format!("q1-led: {}: {e}", path.display())))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o644));
    drop(file);
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        (1, format!("q1-led: {}: {e}", path.display()))
    })?;
    // Ensure path is valid CString for callers if ever needed.
    let _ = CString::new(path.to_string_lossy().as_bytes());
    Ok(())
}

/// Prints the CLI usage to stderr and returns exit code 2.
fn usage() -> i32 {
    eprintln!(
        "usage: q1-led daemon              run the LED (quest1-led.service)\n\
         \x20      q1-led set key=value...    change {CONF} (the daemon follows)\n\
         \x20      q1-led get                 print it\n\
         \x20      q1-led list                the effects\n\
         keys: override (0: battery colours, the effect below is kept), effect, color(s) (RRGGBB or a name, comma-separated), speed (1), brightness (0..1, {STOCK_BRIGHTNESS:.4} as stock),\n\
         \x20     floor (0..1), alerts (1: red under 10 % on battery), standby (battery | off | effect), source (gpu | cpu)"
    );
    2
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let rc = match args.get(1).map(String::as_str) {
        Some("daemon") => daemon_main(),
        Some("set") if args.len() >= 3 => match apply_set(Path::new(CONF), &args[2..]) {
            Ok(()) => 0,
            Err((code, msg)) => {
                eprintln!("{msg}");
                code
            }
        },
        Some("get") if args.len() == 2 => {
            print!("{}", Conf::load(Path::new(CONF)).format_get());
            0
        }
        Some("list") if args.len() == 2 => {
            for e in EFFECTS {
                println!("{e}");
            }
            0
        }
        _ => usage(),
    };
    std::process::exit(rc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_parsing() {
        assert_eq!(
            parse_color("red"),
            Some(Rgb {
                r: 1.0,
                g: 0.0,
                b: 0.0
            })
        );
        assert_eq!(
            parse_color("#00ff00"),
            Some(Rgb {
                r: 0.0,
                g: 1.0,
                b: 0.0
            })
        );
        assert_eq!(
            parse_color("  0000FF "),
            Some(Rgb {
                r: 0.0,
                g: 0.0,
                b: 1.0
            })
        );
        assert_eq!(parse_color("bad"), None);
        assert_eq!(parse_color("12345"), None);
    }

    #[test]
    fn config_parse_and_override() {
        let c = Conf::parse_str("override=0\neffect=rainbow\nspeed=2.5\ncolors=red,#00ff00\n");
        assert!(!c.override_);
        assert_eq!(c.effect, "rainbow");
        assert_eq!(c.shown, "battery");
        assert_eq!(c.speed, 2.5);
        assert_eq!(c.colors.len(), 2);
        let out = c.format_get();
        assert!(out.contains("override=0\n"));
        assert!(out.contains("colors=ff0000,00ff00\n"));
    }

    #[test]
    fn set_validates_and_updates_atomically() {
        let dir = env::temp_dir().join(format!("q1-led-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let conf = dir.join("led.conf");

        // Reject unknown keys and newlines (sudoers safety).
        assert!(apply_set(&conf, &["evil=1".into()]).is_err());
        assert!(apply_set(&conf, &["effect=rainbow\noverride=1".into()]).is_err());
        assert!(apply_set(&conf, &["noequals".into()]).is_err());

        apply_set(&conf, &["effect=breathing".into(), "color=red".into()]).unwrap();
        // `colors=` replaces `color=` rather than duplicating.
        apply_set(&conf, &["colors=00ff00,0000ff".into()]).unwrap();
        let loaded = Conf::load(&conf);
        assert_eq!(loaded.effect, "breathing");
        assert_eq!(loaded.colors.len(), 2);
        assert_eq!(
            loaded.colors[0],
            Rgb {
                r: 0.0,
                g: 1.0,
                b: 0.0
            }
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn priority_standby_and_low_battery() {
        let c = Conf::parse_str("effect=rainbow\nstandby=battery\nalerts=1\n");
        let mut fx = FxState::default();
        let mut rng = Rng(1);
        let low = Sys {
            level: 5,
            charging: false,
            ..Default::default()
        };
        let (rgb, moving) = decide_output(&c, &low, &mut fx, &mut rng, 1.0, 0.02);
        assert_eq!(
            rgb,
            Rgb {
                r: 1.0,
                g: 0.0,
                b: 0.0
            }
        );
        assert!(!moving);

        let stby = Sys {
            level: 80,
            charging: false,
            standby: true,
            ..Default::default()
        };
        let (rgb, moving) = decide_output(&c, &stby, &mut fx, &mut rng, 1.0, 0.02);
        assert_eq!(rgb, Rgb::default());
        assert!(!moving);
    }

    #[test]
    fn all_effects_stay_in_bounds() {
        let mut rng = Rng(42);
        let s = Sys {
            level: 60,
            load: 0.5,
            temp: 55.0,
            audio: 0.4,
            ..Default::default()
        };
        for line in EFFECTS {
            let name = line.split_whitespace().next().unwrap();
            let c = Conf::parse_str(&format!("effect={name}\n"));
            let mut fx = FxState::default();
            for step in 0..5 {
                let rgb = render(&c, &s, &mut fx, &mut rng, step as f32 * 0.25, 0.02);
                assert!((0.0..=1.001).contains(&rgb.r), "{name} r={}", rgb.r);
                assert!((0.0..=1.001).contains(&rgb.g), "{name} g={}", rgb.g);
                assert!((0.0..=1.001).contains(&rgb.b), "{name} b={}", rgb.b);
            }
        }
    }
}
