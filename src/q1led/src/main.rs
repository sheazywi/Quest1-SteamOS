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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rgb {
    r: f32,
    g: f32,
    b: f32,
}

impl Rgb {
    const fn from_u32(v: u32) -> Self {
        Self {
            r: ((v >> 16) & 255) as f32 / 255.0,
            g: ((v >> 8) & 255) as f32 / 255.0,
            b: (v & 255) as f32 / 255.0,
        }
    }

    fn mix(self, other: Self, t: f32) -> Self {
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
        }
    }

    fn scale(self, k: f32) -> Self {
        Self {
            r: self.r * k,
            g: self.g * k,
            b: self.b * k,
        }
    }
}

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

fn parse_color(s: &str) -> Option<Rgb> {
    let s = s.trim_start_matches([' ', '#']).trim();
    for &(name, val) in NAMED_COLORS {
        if s.eq_ignore_ascii_case(name) {
            return Some(Rgb::from_u32(val));
        }
    }
    if s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()) {
        let v = u32::from_str_radix(s, 16).ok()?;
        return Some(Rgb::from_u32(v));
    }
    None
}

fn parse_bool(v: &str) -> bool {
    v != "0" && !v.eq_ignore_ascii_case("off") && !v.eq_ignore_ascii_case("false")
}

impl Conf {
    fn parse_str(text: &str) -> Self {
        let mut c = Self::default();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let Some((k, v)) = trimmed.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "effect" => c.effect = v.chars().take(31).collect(),
                "override" => c.override_ = parse_bool(v),
                "color" | "colors" => {
                    c.colors.clear();
                    for tok in v.split([',', ' ']).filter(|t| !t.is_empty()) {
                        if c.colors.len() >= MAX_COLORS {
                            break;
                        }
                        if let Some(rgb) = parse_color(tok) {
                            c.colors.push(rgb);
                        }
                    }
                }
                "speed" => {
                    c.speed = v.parse::<f32>().unwrap_or(0.0).clamp(0.05, 20.0);
                }
                "brightness" => {
                    c.brightness = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0);
                }
                "floor" => {
                    c.floor = v.parse::<f32>().unwrap_or(0.0).clamp(0.0, 1.0);
                }
                "alerts" => c.alerts = parse_bool(v),
                "standby" => c.standby = v.chars().take(15).collect(),
                "source" => c.source = v.chars().take(15).collect(),
                _ => {}
            }
        }
        c.shown = if c.override_ {
            c.effect.clone()
        } else {
            "battery".into()
        };
        c
    }

    fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => Self::parse_str(&text),
            Err(_) => Self::default(),
        }
    }

    fn color_or(&self, i: usize, def: u32) -> Rgb {
        if !self.colors.is_empty() {
            self.colors[i % self.colors.len()]
        } else {
            Rgb::from_u32(def)
        }
    }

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

fn read_int(path: &str, def: i32) -> i32 {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(def)
}

fn read_battery(s: &mut Sys) {
    s.level = read_int(&format!("{PSY}/battery/capacity"), 50);
    let st = fs::read_to_string(format!("{PSY}/battery/status"))
        .unwrap_or_default()
        .trim()
        .to_string();
    let ac = read_int(&format!("{PSY}/usb/online"), 0) != 0
        || read_int(&format!("{PSY}/dc/online"), 0) != 0;
    s.full = st == "Full";
    s.charging = s.full || st == "Charging" || ac;
    s.standby = Path::new(STANDBY).exists();
}

#[derive(Default)]
struct CpuReader {
    prev_idle: u64,
    prev_total: u64,
}

impl CpuReader {
    fn read(&mut self) -> f32 {
        let Ok(text) = fs::read_to_string("/proc/stat") else {
            return 0.0;
        };
        let Some(line) = text.lines().next() else {
            return 0.0;
        };
        let mut vals = [0u64; 8];
        let mut count = 0;
        for (i, tok) in line.split_whitespace().skip(1).take(8).enumerate() {
            if let Ok(v) = tok.parse::<u64>() {
                vals[i] = v;
                count = i + 1;
            }
        }
        if count < 4 {
            return 0.0;
        }
        let idle = vals[3].saturating_add(vals[4]);
        let total: u64 = vals.iter().sum();
        let l = if total > self.prev_total {
            1.0 - idle.saturating_sub(self.prev_idle) as f32 / (total - self.prev_total) as f32
        } else {
            0.0
        };
        self.prev_idle = idle;
        self.prev_total = total;
        l.clamp(0.0, 1.0)
    }
}

struct TempReader {
    paths: Option<Vec<PathBuf>>,
}

impl TempReader {
    fn new() -> Self {
        Self { paths: None }
    }

    fn read(&mut self) -> f32 {
        let paths = self.paths.get_or_insert_with(|| {
            let mut found = Vec::new();
            if let Ok(entries) = fs::read_dir("/sys/class/thermal") {
                for e in entries.flatten() {
                    let name = e.file_name();
                    let s = name.to_string_lossy();
                    if !s.starts_with("thermal_zone") {
                        continue;
                    }
                    let tpath = e.path().join("type");
                    if let Ok(t) = fs::read_to_string(&tpath) {
                        if t.trim().starts_with("tsens_tz_sensor") {
                            found.push(e.path().join("temp"));
                            if found.len() >= 32 {
                                break;
                            }
                        }
                    }
                }
            }
            found
        });
        let mut max_c = 0.0f32;
        for p in paths {
            if let Some(p_str) = p.to_str() {
                let c = read_int(p_str, 0) as f32 / 10.0;
                if c > max_c && c < 150.0 {
                    max_c = c;
                }
            }
        }
        max_c
    }
}

// --- PipeWire audio level monitor ---

struct AudioMonitor {
    child: Option<Child>,
    fd: RawFd,
    env: f32,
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

    fn pipewire_uid() -> Option<u32> {
        for e in fs::read_dir("/run/user").ok()?.flatten() {
            let name = e.file_name();
            let s = name.to_string_lossy();
            if s.starts_with('.') {
                continue;
            }
            let sock = e.path().join("pipewire-0");
            if let Ok(meta) = fs::metadata(&sock) {
                if meta.uid() != 0 {
                    return Some(meta.uid());
                }
            }
        }
        None
    }

    fn stop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.fd = -1;
        self.env = 0.0;
        self.carry = None;
    }

    fn start(&mut self) {
        if self.child.is_some() {
            return;
        }
        if self
            .last_try
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3))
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
            let start = if let Some(b) = self.carry.take() {
                buf[0] = b;
                1
            } else {
                0
            };
            // SAFETY: buf is valid for writing up to buf.len() - start bytes.
            let r = unsafe {
                libc::read(
                    self.fd,
                    buf[start..].as_mut_ptr().cast(),
                    buf.len() - start,
                )
            };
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
            let l = ((db + 45.0) / 40.0).clamp(0.0, 1.0);
            if l > self.env {
                self.env = l;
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

fn hsv(mut h: f32, s: f32, v: f32) -> Rgb {
    h %= 1.0;
    if h < 0.0 {
        h += 1.0;
    }
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    match (i as i32) % 6 {
        0 => Rgb { r: v, g: t, b: p },
        1 => Rgb { r: q, g: v, b: p },
        2 => Rgb { r: p, g: v, b: t },
        3 => Rgb { r: p, g: q, b: v },
        4 => Rgb { r: t, g: p, b: v },
        _ => Rgb { r: v, g: p, b: q },
    }
}

fn perc(x: f32, floor: f32) -> f32 {
    floor + (1.0 - floor) * x.clamp(0.0, 1.0).powf(2.2)
}

fn ease(t: f32) -> f32 {
    0.5 - 0.5 * (std::f32::consts::PI * t.clamp(0.0, 1.0)).cos()
}

struct Rng(u32);

impl Rng {
    fn next_f32(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

#[derive(Default)]
struct FxState {
    a: f32,
    b: f32,
    target: f32,
    next: f32,
    from: Rgb,
    to: Rgb,
    t0: f32,
}

fn battery_color(s: &Sys) -> Rgb {
    if s.level < 10 && !s.charging {
        return Rgb { r: 1.0, g: 0.0, b: 0.0 };
    }
    if s.full || (s.charging && s.level >= 98) {
        return Rgb { r: 0.0, g: 1.0, b: 0.0 };
    }
    if s.charging {
        return Rgb {
            r: 1.0,
            g: 0x46 as f32 / 255.0,
            b: 0.0,
        };
    }
    Rgb { r: 1.0, g: 1.0, b: 1.0 }
}

fn animated(e: &str) -> bool {
    !matches!(e, "battery" | "static" | "off" | "battery_gauge")
}

fn render(c: &Conf, s: &Sys, st: &mut FxState, rng: &mut Rng, t: f32, dt: f32) -> Rgb {
    let sp = c.speed;
    let fl = c.floor;
    match c.shown.as_str() {
        "off" => Rgb::default(),
        "battery" => battery_color(s),
        "static" => c.color_or(0, 0xffffff),
        "breathing" => {
            let p = t * sp / 4.0;
            c.color_or(p as usize, 0x00a0ff)
                .scale(perc(0.5 - 0.5 * (std::f32::consts::TAU * p).cos(), fl))
        }
        "breathing_spectrum" => hsv(t * sp / 24.0, 1.0, 1.0).scale(perc(
            0.5 - 0.5 * (std::f32::consts::TAU * t * sp / 4.0).cos(),
            fl,
        )),
        "spectrum" | "rainbow" => hsv(t * sp / 10.0, 1.0, 1.0),
        "strobe" => {
            let p = (t * sp * 10.0) % 1.0;
            if p * 0.1 / sp < 0.03 {
                c.color_or((t * sp * 10.0) as usize, 0xffffff)
            } else {
                Rgb::default()
            }
        }
        "blink" => {
            if (t * sp) % 1.0 < 0.5 {
                c.color_or((t * sp) as usize, 0xffffff)
            } else {
                c.color_or(0, 0xffffff).scale(fl)
            }
        }
        "heartbeat" => {
            let p = ((t * sp * 1.2) % 1.0) / (1.2 * sp);
            let v = (-p / 0.07).exp()
                + 0.7 * if p > 0.22 { (-(p - 0.22) / 0.09).exp() } else { 0.0 };
            c.color_or(0, 0xff1030).scale(perc(v.clamp(0.0, 1.0), fl))
        }
        "gradient" | "jump" | "swap" => {
            let d = [
                Rgb { r: 1.0, g: 0.0, b: 0.0 },
                Rgb { r: 0.0, g: 1.0, b: 0.0 },
                Rgb { r: 0.0, g: 0.0, b: 1.0 },
            ];
            let n = if !c.colors.is_empty() {
                c.colors.len()
            } else {
                3
            };
            let seg = match c.shown.as_str() {
                "jump" => 1.0,
                "swap" => 2.0,
                _ => 3.0,
            };
            let p = t * sp / seg;
            let i = p as usize;
            let a = if !c.colors.is_empty() {
                c.colors[i % n]
            } else {
                d[i % n]
            };
            let b = if !c.colors.is_empty() {
                c.colors[(i + 1) % n]
            } else {
                d[(i + 1) % n]
            };
            let f = p - i as f32;
            match c.shown.as_str() {
                "jump" => a,
                "swap" => a.scale(perc((std::f32::consts::PI * f).sin(), fl)),
                _ => a.mix(b, ease(f)),
            }
        }
        "random" => {
            if t >= st.next {
                st.from = st.to;
                st.to = hsv(rng.next_f32(), 1.0, 1.0);
                st.t0 = t;
                st.next = t + 2.0 / sp;
                if st.a <= 0.0 {
                    st.from = st.to;
                    st.a = 1.0;
                }
            }
            st.from.mix(st.to, ease((t - st.t0) * sp / 0.8))
        }
        "candle" | "fire" => {
            let fire = c.shown == "fire";
            if t >= st.next {
                st.target = if fire {
                    0.25 + 0.75 * rng.next_f32()
                } else {
                    0.55 + 0.45 * rng.next_f32()
                };
                st.next = t + (0.06 + 0.06 * rng.next_f32()) / sp;
            }
            st.a += (st.target - st.a) * (dt * if fire { 30.0 } else { 18.0 } * sp).clamp(0.0, 1.0);
            let hot = c.color_or(0, if fire { 0xff3000 } else { 0xff7a1a });
            let cool = if fire {
                Rgb { r: 1.0, g: 0.05, b: 0.0 }
            } else {
                hot
            };
            cool.mix(hot, st.a).scale(perc(st.a, fl))
        }
        "twinkle" => {
            if t >= st.next {
                st.a = 1.0;
                st.next = t + (0.2 + rng.next_f32()) / sp;
            }
            st.a *= (-dt * sp / 0.08).exp();
            let base = c.color_or(0, 0x2040ff);
            let spark = if c.colors.len() > 1 {
                c.colors[1]
            } else {
                Rgb { r: 1.0, g: 1.0, b: 1.0 }
            };
            base.scale(if fl > 0.0 { fl } else { 0.15 }).mix(spark, st.a)
        }
        "police" => {
            let k = (((t * sp) % 1.0) * 8.0) as i32;
            let a = c.color_or(0, 0xff0000);
            let b = if c.colors.len() > 1 {
                c.colors[1]
            } else {
                Rgb { r: 0.0, g: 0.0, b: 1.0 }
            };
            match k {
                0 | 2 => a,
                4 | 6 => b,
                _ => Rgb::default(),
            }
        }
        "lightning" => {
            if t >= st.next {
                st.a = 1.0;
                st.b = (1 + (rng.next_f32() * 3.0) as i32) as f32;
                st.t0 = t;
                st.next = t + (1.5 + 4.0 * rng.next_f32()) / sp;
            }
            let since = t - st.t0;
            let mut v = 0.0f32;
            for k in 0..(st.b as i32) {
                if since >= k as f32 * 0.09 {
                    v = v.max((-(since - k as f32 * 0.09) / 0.05).exp());
                }
            }
            let flash = c.color_or(0, 0xd0d8ff);
            let sky = Rgb { r: 0.0, g: 0.0, b: 0.05 };
            sky.mix(flash, v)
        }
        "sunrise" => {
            let p = (t * sp / 120.0) % 1.0;
            let x = if p < 0.5 { p * 2.0 } else { 2.0 - p * 2.0 };
            let k = [
                Rgb { r: 0.05, g: 0.0, b: 0.1 },
                Rgb { r: 1.0, g: 0.05, b: 0.0 },
                Rgb { r: 1.0, g: 0.35, b: 0.05 },
                Rgb { r: 1.0, g: 0.8, b: 0.5 },
            ];
            let f = x * 3.0;
            let i = f.min(2.999) as usize;
            k[i].mix(k[i + 1], f - i as f32)
                .scale(perc(0.1 + 0.9 * x, fl))
        }
        "battery_gauge" => hsv((s.level as f32 / 100.0).clamp(0.0, 1.0) / 3.0, 1.0, 1.0),
        "load" => hsv((1.0 - s.load) / 3.0, 1.0, 1.0),
        "temperature" => hsv(0.66 * (1.0 - ((s.temp - 35.0) / 45.0).clamp(0.0, 1.0)), 1.0, 1.0),
        "audio" => {
            let l = s.audio;
            let col = if !c.colors.is_empty() {
                c.colors[0]
            } else {
                hsv(t * sp / 30.0 + 0.25 * l, 1.0, 1.0)
            };
            col.scale(perc(l, fl))
        }
        _ => battery_color(s),
    }
}

fn decide_output(c: &Conf, s: &Sys, fx: &mut FxState, rng: &mut Rng, t: f32, dt: f32) -> (Rgb, bool) {
    let standby = s.standby && c.standby != "effect";
    let warning = c.alerts && s.level < 10 && !s.charging;
    if standby {
        let out = if c.standby == "battery" && s.charging {
            battery_color(s)
        } else {
            Rgb::default()
        };
        (out, false)
    } else if warning {
        (Rgb { r: 1.0, g: 0.0, b: 0.0 }, false)
    } else {
        (render(c, s, fx, rng, t, dt), animated(&c.shown))
    }
}

fn to255(x: f32, bright: f32) -> i32 {
    (x.clamp(0.0, 1.0) * bright * 255.0).round() as i32
}

// --- sysfs LED output ---

struct Leds {
    files: [Option<File>; 3],
    cur: [i32; 3],
}

impl Leds {
    fn open() -> Self {
        let ch = ["red", "green", "blue"];
        let mut files = [None, None, None];
        for (i, name) in ch.iter().enumerate() {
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

    fn set(&mut self, r: i32, g: i32, b: i32) {
        let vals = [r, g, b];
        for i in 0..3 {
            if vals[i] == self.cur[i] {
                continue;
            }
            if let Some(f) = &self.files[i] {
                let s = vals[i].to_string();
                let n = unsafe { libc::pwrite(f.as_raw_fd(), s.as_ptr().cast(), s.len(), 0) };
                if n == s.len() as isize {
                    self.cur[i] = vals[i];
                }
            }
        }
    }
}

fn conf_mtime(path: &Path) -> Option<(i64, i64)> {
    let m = fs::metadata(path).ok()?;
    Some((m.mtime(), m.mtime_nsec()))
}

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
    let mut c = Conf::load(conf_path);
    let mut mt = conf_mtime(conf_path);
    let mut s = Sys::default();
    read_battery(&mut s);
    let mut fx = FxState::default();
    let mut cpu = CpuReader::default();
    let mut temp = TempReader::new();
    let mut audio = AudioMonitor::new();

    let mut t0 = Instant::now();
    let mut last = t0;
    let mut last_conf = t0;
    let mut last_bat = t0;
    let mut last_sys = t0.checked_sub(Duration::from_secs(1)).unwrap_or(t0);
    let mut effect_was = String::new();
    eprintln!("q1-led: effect {}", c.shown);

    while !QUIT.load(Ordering::Relaxed) {
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32();
        last = now;

        if now.duration_since(last_conf) >= Duration::from_millis(250) {
            last_conf = now;
            let m = conf_mtime(conf_path);
            if m != mt {
                mt = m;
                c = Conf::load(conf_path);
                eprintln!("q1-led: effect {}", c.shown);
            }
        }
        if effect_was != c.shown {
            effect_was.clone_from(&c.shown);
            fx = FxState::default();
            t0 = now;
            if c.shown != "audio" {
                audio.stop();
            }
        }
        if now.duration_since(last_bat) >= Duration::from_secs(1) {
            last_bat = now;
            read_battery(&mut s);
        }

        let standby = s.standby && c.standby != "effect";
        let warning = c.alerts && s.level < 10 && !s.charging;
        let visible = !standby && !warning;
        let want_load = c.shown == "load";
        let want_temp = c.shown == "temperature";
        if visible
            && (want_load || want_temp)
            && now.duration_since(last_sys) >= Duration::from_millis(250)
        {
            if want_load {
                let l = if c.source == "cpu" {
                    cpu.read()
                } else {
                    read_int("/sys/class/kgsl/kgsl-3d0/gpu_busy_percentage", 0) as f32 / 100.0
                };
                s.load += (l - s.load) * 0.4;
            }
            if want_temp {
                s.temp = temp.read();
            }
            last_sys = now;
        }
        if visible && c.shown == "audio" {
            audio.start();
            s.audio = audio.level(dt);
        } else if audio.child.is_some() {
            audio.stop();
            s.audio = 0.0;
        }

        let (out, moving) = decide_output(&c, &s, &mut fx, &mut rng, now.duration_since(t0).as_secs_f32(), dt);
        let br = if c.override_ { c.brightness } else { STOCK_BRIGHTNESS };
        leds.set(to255(out.r, br), to255(out.g, br), to255(out.b, br));

        thread::sleep(Duration::from_millis(if moving { 20 } else { 250 }));
    }
    audio.stop();
    leds.set(0, 0, 0);
    0
}

fn apply_set(path: &Path, args: &[String]) -> Result<(), (i32, String)> {
    let mut lines: Vec<String> = fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .take(64)
        .map(String::from)
        .collect();

    for arg in args {
        let Some((k, _)) = arg.split_once('=') else {
            return Err((2, format!("q1-led: not key=value: {arg}")));
        };
        if k.is_empty() {
            return Err((2, format!("q1-led: not key=value: {arg}")));
        }
        if !KNOWN_KEYS.contains(&k) || arg.contains(['\r', '\n']) {
            return Err((2, format!("q1-led: unknown key or a line break: {arg}")));
        }
        let is_col = k == "color" || k == "colors";
        let pos = lines.iter().position(|line| {
            line.split_once('=').is_some_and(|(lk, _)| {
                lk == k || (is_col && (lk == "color" || lk == "colors"))
            })
        });
        if let Some(i) = pos {
            lines[i].clone_from(arg);
        } else {
            if lines.len() >= 64 {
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
    let mut f = File::create(&tmp).map_err(|e| (1, format!("q1-led: {}: {e}", path.display())))?;
    f.write_all(content.as_bytes())
        .map_err(|e| (1, format!("q1-led: {}: {e}", path.display())))?;
    let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o644));
    drop(f);
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        (1, format!("q1-led: {}: {e}", path.display()))
    })?;
    // Ensure path is valid CString for callers if ever needed.
    let _ = CString::new(path.to_string_lossy().as_bytes());
    Ok(())
}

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
        assert_eq!(parse_color("red"), Some(Rgb { r: 1.0, g: 0.0, b: 0.0 }));
        assert_eq!(parse_color("#00ff00"), Some(Rgb { r: 0.0, g: 1.0, b: 0.0 }));
        assert_eq!(parse_color("  0000FF "), Some(Rgb { r: 0.0, g: 0.0, b: 1.0 }));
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
        assert_eq!(loaded.colors[0], Rgb { r: 0.0, g: 1.0, b: 0.0 });
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn priority_standby_and_low_battery() {
        let c = Conf::parse_str("effect=rainbow\nstandby=battery\nalerts=1\n");
        let mut fx = FxState::default();
        let mut rng = Rng(1);
        let low = Sys { level: 5, charging: false, ..Default::default() };
        let (rgb, moving) = decide_output(&c, &low, &mut fx, &mut rng, 1.0, 0.02);
        assert_eq!(rgb, Rgb { r: 1.0, g: 0.0, b: 0.0 });
        assert!(!moving);

        let stby = Sys { level: 80, charging: false, standby: true, ..Default::default() };
        let (rgb, moving) = decide_output(&c, &stby, &mut fx, &mut rng, 1.0, 0.02);
        assert_eq!(rgb, Rgb::default());
        assert!(!moving);
    }

    #[test]
    fn all_effects_stay_in_bounds() {
        let mut rng = Rng(42);
        let s = Sys { level: 60, load: 0.5, temp: 55.0, audio: 0.4, ..Default::default() };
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
