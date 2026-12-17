//! The settings the panel can change: one table, and where each one is kept. SteamVR's own go through IVRSettings and
//! act at once; the sound, the LED, the clock and Steam's Remote Play are read and written on a thread of their own.
//!
//! Only what does something on this headset is here (2026-12-14, docs/desktop.md "Settings"). Measured without any
//! effect, so left out: the night light and contrast (hmdDisplayColorGain*, contrast), sharpening, the grid's colours
//! and circles, the floor (Monado composes the picture, not vrcompositor's last pass). Never here: the render
//! resolution, motion smoothing, the dashboard host and renderSystemLayerInDistortPass (device/holo-frame-mode.sh).
use serde_json::Value;
use std::{env, ffi::CString, fs, path::PathBuf, process::Command};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tab {
    #[default]
    Display,
    Room,
    Input,
    Sound,
    Theater,
    Stream,
    System,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Type {
    Bool,
    Int,
    Float,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Store {
    /// SteamVR's settings: section, key
    Vr(&'static str, &'static str, Type),
    /// the boundary's colour, three keys of SteamVR's; the value is an index in COLORS
    BoundaryColor,
    Room,
    Hands,
    /// PipeWire: the headset's speakers or its microphone, the level or the mute
    Level(&'static str),
    Mute(&'static str),
    /// the performance overlay's level, in the file Steam keeps it in
    Hud,
    Zone,
    /// /etc/quest1/led.conf, changed through q1-led
    Led(&'static str),
    /// Steam's Remote Play client settings, through `q1-ui quality`
    Remote(&'static str),
    /// the panel's own, kept in its file
    Own(Own),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Own {
    PanelWidth,
    PanelDist,
    PanelDown,
    PanelCurve,
    Cinema,
    ScreenWidth,
    ScreenDist,
    ScreenCurve,
    Clock24,
    /// the STEAM button in a Steam Link VR session: the PC's dashboard, or this panel
    SteamHere,
    /// Steam's own dashboard instead of this panel
    Stock,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit {
    Percent,
    Metres,
    Centimetres,
    Times,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Switch,
    Pick(&'static [(&'static str, f32)]),
    /// from, to, step, and the power of the curve: above 1 the low end has more room
    Slide(f32, f32, f32, f32, Unit),
}
pub struct Opt {
    pub tab: Tab,
    /// the title above it, when it starts a group
    pub group: &'static str,
    pub name: &'static str,
    pub what: &'static str,
    pub kind: Kind,
    pub store: Store,
    /// NaN: "Reset" leaves it alone
    pub default: f32,
}

/// SteamVR's aurora palettes, in its order; the colours are what the headset shows at the top and at the bottom.
pub const AURORAS: [(u32, u32); 10] = [
    (0x0a3aa8, 0xb0189c),
    (0xa81c1c, 0x3a4fc0),
    (0x0f8a3c, 0x1250c8),
    (0xb06a10, 0xb0189c),
    (0x0f7a64, 0xb07014),
    (0x8a8a8a, 0x4a4a4a),
    (0x1a6a9c, 0xa8500c),
    (0xa8681c, 0x1c7ea8),
    (0xa84a14, 0x2a22a0),
    (0x18803c, 0x3a1c8c),
];
pub const COLORS: [(&str, [i32; 3]); 7] = [
    ("Cyan", [0, 255, 255]),
    ("Blue", [26, 120, 255]),
    ("Green", [60, 230, 90]),
    ("Yellow", [255, 210, 40]),
    ("Orange", [255, 130, 30]),
    ("Pink", [255, 70, 190]),
    ("White", [255, 255, 255]),
];
pub const ZONES: [(&str, &str); 24] = [
    ("UTC", "UTC"),
    ("Honolulu", "Pacific/Honolulu"),
    ("Anchorage", "America/Anchorage"),
    ("Los Angeles", "America/Los_Angeles"),
    ("Denver", "America/Denver"),
    ("Chicago", "America/Chicago"),
    ("Toronto", "America/Toronto"),
    ("New York", "America/New_York"),
    ("Halifax", "America/Halifax"),
    ("São Paulo", "America/Sao_Paulo"),
    ("London", "Europe/London"),
    ("Paris", "Europe/Paris"),
    ("Berlin", "Europe/Berlin"),
    ("Helsinki", "Europe/Helsinki"),
    ("Istanbul", "Europe/Istanbul"),
    ("Moscow", "Europe/Moscow"),
    ("Dubai", "Asia/Dubai"),
    ("Mumbai", "Asia/Kolkata"),
    ("Bangkok", "Asia/Bangkok"),
    ("Shanghai", "Asia/Shanghai"),
    ("Tokyo", "Asia/Tokyo"),
    ("Seoul", "Asia/Seoul"),
    ("Sydney", "Australia/Sydney"),
    ("Auckland", "Pacific/Auckland"),
];
/// q1-led's effects, under the name shown
pub const LEDS: [(&str, &str); 18] = [
    ("Battery", "battery"),
    ("Off", "off"),
    ("One colour", "static"),
    ("Breathing", "breathing"),
    ("Breathing rainbow", "breathing_spectrum"),
    ("Rainbow", "spectrum"),
    ("Heartbeat", "heartbeat"),
    ("Gradient", "gradient"),
    ("Jump", "jump"),
    ("Candle", "candle"),
    ("Fire", "fire"),
    ("Twinkle", "twinkle"),
    ("Lightning", "lightning"),
    ("Sunrise", "sunrise"),
    ("Charge gauge", "battery_gauge"),
    ("Load", "load"),
    ("Temperature", "temperature"),
    ("Sound level", "audio"),
];
/// (name, its place in the list): the pick's value is the place
const fn places<const N: usize>(
    list: &[(&'static str, &'static str); N],
) -> [(&'static str, f32); N] {
    let mut out = [("", 0.); N];
    let mut i = 0;
    while i < N {
        out[i] = (list[i].0, i as f32);
        i += 1;
    }
    out
}
const ZONE_PICK: [(&str, f32); 24] = places(&ZONES);
const LED_PICK: [(&str, f32); 18] = places(&LEDS);
const AURORA_PICK: [(&str, f32); 10] = [
    ("Twilight", 0.),
    ("Ember", 1.),
    ("Northern", 2.),
    ("Sunset", 3.),
    ("Lagoon", 4.),
    ("Silver", 5.),
    ("Dusk", 6.),
    ("Desert", 7.),
    ("Volcano", 8.),
    ("Forest", 9.),
];
const COLOR_PICK: [(&str, f32); 7] = [
    (COLORS[0].0, 0.),
    (COLORS[1].0, 1.),
    (COLORS[2].0, 2.),
    (COLORS[3].0, 3.),
    (COLORS[4].0, 4.),
    (COLORS[5].0, 5.),
    (COLORS[6].0, 6.),
];

use Kind::{Pick, Slide, Switch};
use Store::{BoundaryColor, Hands, Hud, Led, Level, Mute, Remote, Room, Vr, Zone};
use Type::{Bool, Float, Int};
use Unit::{Centimetres, Metres, Percent, Times};

const fn opt(
    tab: Tab,
    group: &'static str,
    name: &'static str,
    what: &'static str,
    kind: Kind,
    store: Store,
    default: f32,
) -> Opt {
    Opt {
        tab,
        group,
        name,
        what,
        kind,
        store,
        default,
    }
}
const LEFT_ALONE: f32 = f32::NAN;
const BOUNDS: &str = "collisionBounds";
const OURS: &str = "driver_quest1";

#[rustfmt::skip]
pub static OPTIONS: &[Opt] = &[
    opt(Tab::Display, "Panels", "Brightness", "How bright the headset's two displays are",
        Slide(0.02, 1., 0.01, 1.6, Percent), Vr("steamvr", "analogGain", Float), 1.),
    opt(Tab::Display, "Background", "Aurora", "The light around you when no game runs. Off is black",
        Switch, Vr("steamvr", "environmentMode", Int), 1.),
    opt(Tab::Display, "", "Colours", "Ten pairs of colours",
        Pick(&AURORA_PICK), Vr("steamvr", "auroraPalette", Int), 0.),
    opt(Tab::Display, "", "Light", "How bright the aurora is",
        Slide(0.1, 2., 0.05, 1., Percent), Vr("steamvr", "auroraColorBrightness", Float), 0.85),
    opt(Tab::Display, "", "Height", "How far it reaches over and under you",
        Slide(0.5, 8., 0.1, 2., Times), Vr("steamvr", "auroraHeight", Float), 1.),
    opt(Tab::Display, "", "Rays", "Moving rays of light, or a smooth glow",
        Switch, Vr("steamvr", "auroraLightShafts", Bool), 1.),
    opt(Tab::Display, "", "Ray speed", "How fast the rays move",
        Slide(0.1, 6., 0.1, 3., Times), Vr("steamvr", "auroraSpeed", Float), 1.),
    opt(Tab::Display, "", "Colour drift", "The colours change slowly by themselves",
        Slide(0., 0.125, 0.00625, 1., Percent), Vr("steamvr", "auroraHueAnimSpeed", Float), 0.),

    opt(Tab::Room, "Room view", "Room view", "See the room around you through the cameras", Switch, Room, 0.),
    opt(Tab::Room, "", "Depth", "Things near you keep their place and size",
        Switch, Vr(OURS, "passthroughDepth", Bool), 1.),
    opt(Tab::Room, "Boundary", "Style", "What the walls of your play area look like",
        Pick(&[("Dense grid", 0.), ("Grid", 1.), ("Squares", 2.), ("Sparse grid", 3.), ("Floor only", 4.)]),
        Vr(BOUNDS, "CollisionBoundsStyle", Int), 0.),
    opt(Tab::Room, "", "Colour", "The boundary's colour", Pick(&COLOR_PICK), BoundaryColor, 0.),
    opt(Tab::Room, "", "Shown from", "How close you are when the walls appear",
        Slide(0.2, 1.4, 0.05, 1., Metres), Vr(BOUNDS, "CollisionBoundsFadeDistance", Float), 0.7),
    opt(Tab::Room, "", "Wall height", "How high the walls go",
        Slide(0.1, 3., 0.1, 1., Metres), Vr(BOUNDS, "CollisionBoundsWallHeight", Float), 2.4),
    opt(Tab::Room, "", "Line on the floor", "The play area's edge is always on the floor",
        Switch, Vr(BOUNDS, "CollisionBoundsGroundPerimeterOn", Bool), 0.),
    opt(Tab::Room, "", "Centre mark", "A mark in the middle of the play area",
        Switch, Vr(BOUNDS, "CollisionBoundsCenterMarkerOn", Bool), 0.),

    opt(Tab::Input, "What you point with", "Input", "What points at this panel and at games",
        Pick(&[("Controllers", 0.), ("Hands", 1.)]), Hands, LEFT_ALONE),
    opt(Tab::Input, "", "Switch by itself", "Put the controllers down to use your hands",
        Switch, Vr(OURS, "handAutoSwitch", Bool), 1.),
    opt(Tab::Input, "", "Ignore STEAM while moving", "A fast swing does not press it by accident",
        Switch, Vr(OURS, "ignoreSystemWhileMoving", Bool), 1.),
    opt(Tab::Input, "STEAM button", "Dashboard", "What it opens. Hold left Menu (Steam's closed) for this one",
        Pick(&[("This panel", 0.), ("Steam's own", 1.)]), Store::Own(Own::Stock), LEFT_ALONE),
    opt(Tab::Input, "", "STEAM in PC VR", "What the button opens while your PC draws the game",
        Pick(&[("PC's dashboard", 0.), ("This panel", 1.)]), Store::Own(Own::SteamHere), 0.),
    opt(Tab::Input, "Pointer", "Ray", "How thick the ray is",
        Slide(0.2, 3., 0.1, 1., Percent), Vr("dashboard", "laserRayWidthScale", Float), 0.8),
    opt(Tab::Input, "", "Ray length", "How far from your hand the ray is drawn",
        Slide(0., 1., 0.05, 1., Percent), Vr("dashboard", "laserLength", Float), 0.5),
    opt(Tab::Input, "", "Dot", "How large the dot it ends in is",
        Slide(0.5, 2.5, 0.1, 1., Percent), Vr("dashboard", "cursorScale", Float), 1.),
    opt(Tab::Input, "", "Steady pointer", "Smooths the trembling of your hand",
        Switch, Vr("input", "overlayFilteringEnabled", Bool), 1.),
    opt(Tab::Input, "", "Hold on click", "The dot stays where it was while you press",
        Switch, Vr("input", "overlayMagnetismEnabled", Bool), 1.),

    opt(Tab::Sound, "Headset", "Volume", "The speakers, or the headphones when plugged in",
        Slide(0., 1., 0.01, 1., Percent), Level("@DEFAULT_AUDIO_SINK@"), LEFT_ALONE),
    opt(Tab::Sound, "", "Mute", "No sound at all", Switch, Mute("@DEFAULT_AUDIO_SINK@"), 0.),
    opt(Tab::Sound, "Microphone", "Level", "How loud others hear you",
        Slide(0., 1., 0.01, 1., Percent), Level("@DEFAULT_AUDIO_SOURCE@"), 1.),
    opt(Tab::Sound, "", "Mute", "Nobody hears you", Switch, Mute("@DEFAULT_AUDIO_SOURCE@"), 0.),
    opt(Tab::Sound, "Other sounds", "Charging sound", "When you plug the headset in",
        Switch, Vr(OURS, "chargeSound", Bool), 1.),

    opt(Tab::Theater, "This panel", "Size", "How wide this panel is",
        Slide(0.8, 3.2, 0.05, 1., Metres), Store::Own(Own::PanelWidth), 1.18),
    opt(Tab::Theater, "", "Distance", "How far from you it opens",
        Slide(0.8, 3., 0.05, 1., Metres), Store::Own(Own::PanelDist), 1.15),
    opt(Tab::Theater, "", "Height", "Above or below your eyes",
        Slide(-0.5, 0.5, 0.02, 1., Centimetres), Store::Own(Own::PanelDown), -0.21),
    opt(Tab::Theater, "", "Curve", "Flat, or bent around you",
        Slide(0., 0.6, 0.02, 1., Percent), Store::Own(Own::PanelCurve), 0.14),
    opt(Tab::Theater, "Your PC's screen", "Where", "In a cinema, or floating in front of you",
        Pick(&[("My room", 0.), ("Cinema", 1.)]), Store::Own(Own::Cinema), 1.),
    opt(Tab::Theater, "", "Size", "In your room", Slide(1.75, 4.75, 0.05, 1., Metres),
        Store::Own(Own::ScreenWidth), 3.),
    opt(Tab::Theater, "", "Distance", "In your room", Slide(1.6, 4., 0.05, 1., Metres),
        Store::Own(Own::ScreenDist), 2.6),
    opt(Tab::Theater, "", "Curve", "In your room", Slide(0., 0.54, 0.02, 1., Percent),
        Store::Own(Own::ScreenCurve), 0.28),

    opt(Tab::Stream, "PC picture  ·  from the next connection", "Quality", "What your PC favours when it draws fast scenes",
        Pick(&[("Fast", 1.), ("Balanced", 2.), ("Beautiful", 3.)]), Remote("quality"), 3.),
    opt(Tab::Stream, "", "Resolution", "Automatic is only 720p on this headset",
        Pick(&[("Automatic", 0.), ("720p", 720.), ("1080p", 1080.), ("1440p", 1440.), ("4K", 2160.)]),
        Remote("height"), 0.),
    opt(Tab::Stream, "", "Frame rate", "The headset shows 72 or 90 a second, set at boot",
        Pick(&[("Automatic", 0.), ("30", 3000.), ("60", 6000.), ("72", 7200.), ("90", 9000.), ("120", 12000.)]),
        Remote("rate"), 0.),
    opt(Tab::Stream, "", "Bandwidth", "The most your Wi-Fi may carry",
        Pick(&[("Automatic", -1.), ("5 Mbit/s", 5e3), ("10 Mbit/s", 1e4), ("20 Mbit/s", 2e4), ("30 Mbit/s", 3e4),
            ("50 Mbit/s", 5e4), ("75 Mbit/s", 7.5e4), ("100 Mbit/s", 1e5), ("No limit", 0.)]),
        Remote("bitrate"), 0.),
    opt(Tab::Stream, "Extras", "Stream figures", "Delay, bandwidth and lost pictures on the PC's screen",
        Switch, Remote("stats"), 0.),
    opt(Tab::Stream, "", "Microphone", "Your PC hears this headset's microphone", Switch, Remote("microphone"), 0.),

    opt(Tab::System, "Clock", "Time zone", "The nearest city in your zone", Pick(&ZONE_PICK), Zone, LEFT_ALONE),
    opt(Tab::System, "", "24-hour clock", "21:30 rather than 9:30 PM", Switch, Store::Own(Own::Clock24), 0.),
    opt(Tab::System, "Performance", "Overlay", "Figures in the corner of your eye, from a few to all",
        Pick(&[("Off", 0.), ("1", 1.), ("2", 2.), ("3", 3.), ("4", 4.)]), Hud, 0.),
    opt(Tab::System, "Power light", "Effect", "The light beside the power button", Pick(&LED_PICK), Led("effect"), 0.),
    opt(Tab::System, "", "Light", "How bright it is",
        Slide(0., 1., 0.02, 1.6, Percent), Led("brightness"), 0.28),
    opt(Tab::System, "", "Speed", "How fast the effect goes",
        Slide(0.2, 4., 0.1, 2., Times), Led("speed"), 1.),
];

impl Kind {
    /// The value at `f` (0 to 1) of a slider.
    pub fn at(self, f: f32) -> f32 {
        let Slide(from, to, step, power, _) = self else {
            return 0.;
        };
        let v = from + (to - from) * f.clamp(0., 1.).powf(power);
        (from + ((v - from) / step).round() * step).clamp(from, to)
    }
    /// Where a value is on a slider, 0 to 1.
    pub fn place(self, v: f32) -> f32 {
        let Slide(from, to, _, power, _) = self else {
            return 0.;
        };
        ((v.clamp(from, to) - from) / (to - from)).powf(1. / power)
    }
    /// The choice nearest to a value (which may come from elsewhere: Steam's own settings, a file).
    pub fn chosen(self, v: f32) -> usize {
        let Pick(list) = self else { return 0 };
        let far = |i: &usize| (list[*i].1 - v).abs();
        (0..list.len())
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap_or(0)
    }
    pub fn text(self, v: f32) -> String {
        match self {
            Slide(_, to, _, _, Percent) if to <= 0.2 => format!("{:.0}%", v / to * 100.),
            Slide(_, _, _, _, unit) => match unit {
                Percent => format!("{:.0}%", v * 100.),
                Metres => format!("{v:.2} m"),
                Centimetres => format!("{:.0} cm", v * 100.),
                Times => format!("{v:.1}×"),
            },
            Pick(list) => list[self.chosen(v)].0.into(),
            Switch => if v > 0.5 { "On" } else { "Off" }.into(),
        }
    }
}
impl Store {
    /// Read and written on the thread: it starts a program or asks Steam.
    pub fn slow(self) -> bool {
        matches!(
            self,
            Level(_) | Mute(_) | Hud | Zone | Led(_) | Remote(_) | Hands
        )
    }
}
pub const VOLUME: Store = Level("@DEFAULT_AUDIO_SINK@");
pub const BRIGHTNESS: Store = Vr("steamvr", "analogGain", Float);
pub fn index(store: Store) -> Option<usize> {
    OPTIONS.iter().position(|o| o.store == store)
}
pub fn of(tab: Tab) -> impl Iterator<Item = usize> {
    OPTIONS
        .iter()
        .enumerate()
        .filter(move |(_, o)| o.tab == tab)
        .map(|v| v.0)
}

#[cfg(not(test))]
unsafe extern "C" {
    fn setting_get(section: *const i8, key: *const i8, kind: i32, value: *mut f32) -> bool;
    fn setting_set(section: *const i8, key: *const i8, kind: i32, value: f32) -> bool;
}
pub fn vr_get(section: &str, key: &str, kind: Type) -> Option<f32> {
    let (s, k) = (CString::new(section).ok()?, CString::new(key).ok()?);
    let mut v = 0.;
    unsafe { setting_get(s.as_ptr().cast(), k.as_ptr().cast(), kind as i32, &mut v) }.then_some(v)
}
pub fn vr_set(section: &str, key: &str, kind: Type, v: f32) -> bool {
    let (Ok(s), Ok(k)) = (CString::new(section), CString::new(key)) else {
        return false;
    };
    unsafe { setting_set(s.as_ptr().cast(), k.as_ptr().cast(), kind as i32, v) }
}
const RGB: [&str; 3] = [
    "CollisionBoundsColorGammaR",
    "CollisionBoundsColorGammaG",
    "CollisionBoundsColorGammaB",
];

/// SteamVR's settings are in our process: no thread needed. A key nobody has set yet has SteamVR's default here.
pub fn read_vr(tab: Tab, values: &mut [Option<f32>]) {
    for i in of(tab) {
        let o = &OPTIONS[i];
        match o.store {
            Vr(section, key, kind) => {
                values[i] = Some(vr_get(section, key, kind).unwrap_or(o.default))
            }
            BoundaryColor => {
                let rgb = RGB.map(|k| vr_get(BOUNDS, k, Int).unwrap_or(0.) as i32);
                let far =
                    |c: &[i32; 3]| c.iter().zip(rgb).map(|(a, b)| (a - b).pow(2)).sum::<i32>();
                values[i] = (0..COLORS.len())
                    .min_by_key(|&n| far(&COLORS[n].1))
                    .map(|n| n as f32);
            }
            _ => (),
        }
    }
}
pub fn write_vr(store: Store, v: f32) -> bool {
    match store {
        Vr(section, key, kind) => vr_set(section, key, kind, v),
        BoundaryColor => {
            let rgb = COLORS[(v as usize).min(COLORS.len() - 1)].1;
            RGB.iter()
                .zip(rgb)
                .all(|(k, v)| vr_set(BOUNDS, k, Int, v as f32))
        }
        _ => true,
    }
}

fn home() -> PathBuf {
    env::var_os("HOME").map_or_else(|| "/home/steamos".into(), PathBuf::from)
}
fn output(args: &[&str]) -> Option<String> {
    let out = Command::new("timeout")
        .env_remove("LD_PRELOAD")
        .env_remove("LD_LIBRARY_PATH")
        .env("LC_ALL", "C")
        .args(["-k", "1", "8"])
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
fn hud_file() -> PathBuf {
    home().join(".local/share/Steam/config/mangohud.conf")
}
/// The level in Steam's file, read as q1-perfhud does.
fn hud_level(conf: &str) -> f32 {
    if conf.lines().any(|l| l == "no_display") {
        return 0.;
    }
    let preset = conf
        .lines()
        .filter_map(|l| l.strip_prefix("preset=")?.trim().parse::<i32>().ok())
        .next_back();
    preset.unwrap_or(0).clamp(0, 4) as f32
}
fn hud_conf(conf: &str, level: i32) -> String {
    let kept = conf
        .lines()
        .filter(|l| *l != "no_display" && !l.starts_with("preset="));
    let own = if level == 0 {
        "no_display".into()
    } else {
        format!("preset={level}")
    };
    kept.map(String::from)
        .chain([own])
        .map(|l| l + "\n")
        .collect()
}
fn led(conf: &str, key: &str) -> Option<f32> {
    let get = |key: &str| {
        conf.lines()
            .filter_map(|l| l.split_once('='))
            .filter(|v| v.0.trim() == key)
            .last()
    };
    let text = get(key).map(|v| v.1.trim());
    if key != "effect" {
        return text.and_then(|t| t.parse().ok());
    }
    // q1-led uses the effect only with override=1
    let off = get("override").is_none_or(|v| v.1.trim() != "1");
    let name = if off {
        "battery"
    } else {
        text.unwrap_or("battery")
    };
    LEDS.iter().position(|v| v.1 == name).map(|n| n as f32)
}

/// What the thread reads for a page; None for what could not be read.
pub fn read_slow(tab: Tab) -> Vec<(usize, Option<f32>)> {
    let remote: Option<Value> = (tab == Tab::Stream)
        .then(|| serde_json::from_str(&output(&["/usr/local/bin/q1-ui", "quality"])?).ok())
        .flatten();
    let conf = fs::read_to_string("/etc/quest1/led.conf").unwrap_or_default();
    let one = |i: usize| {
        let o = &OPTIONS[i];
        match o.store {
            Level(dev) => output(&["wpctl", "get-volume", dev])?
                .split_whitespace()
                .nth(1)?
                .parse()
                .ok(),
            Mute(dev) => {
                Some(output(&["wpctl", "get-volume", dev])?.contains("MUTED") as u8 as f32)
            }
            Hud => Some(hud_level(&fs::read_to_string(hud_file()).ok()?)),
            Zone => {
                let at = fs::read_link("/etc/localtime")
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let name = at.split_once("zoneinfo/").map_or("UTC", |v| v.1);
                ZONES.iter().position(|z| z.1 == name).map(|n| n as f32)
            }
            Led(key) => led(&conf, key).or((key != "effect").then_some(o.default)),
            Remote(key) => remote.as_ref()?[key].as_f64().map(|v| v as f32),
            _ => None,
        }
    };
    of(tab)
        .filter(|&i| OPTIONS[i].store.slow() && OPTIONS[i].store != Hands)
        .map(|i| (i, one(i)))
        .collect()
}
pub fn write_slow(store: Store, v: f32) -> bool {
    // the same guard as device::attempt: nothing is run anywhere but on the headset
    if !cfg!(target_os = "linux")
        || !std::path::Path::new("/run/q1track").is_dir()
        || env::var("USER").as_deref() != Ok("steamos")
    {
        return false;
    }
    let run = |args: &[&str]| output(args).is_some();
    match store {
        Level(dev) => run(&["wpctl", "set-volume", "-l", "1.0", dev, &format!("{v:.2}")]),
        Mute(dev) => run(&["wpctl", "set-mute", dev, if v > 0.5 { "1" } else { "0" }]),
        Hud => {
            let conf = fs::read_to_string(hud_file()).unwrap_or_default();
            fs::write(hud_file(), hud_conf(&conf, v as i32)).is_ok()
        }
        Zone => run(&[
            "timedatectl",
            "set-timezone",
            ZONES[(v as usize).min(ZONES.len() - 1)].1,
        ]),
        Led(key) => {
            let set = |text: &str| run(&["sudo", "-n", "/usr/local/sbin/q1-led", "set", text]);
            match key {
                "effect" if v < 0.5 => set("override=0"),
                "effect" => {
                    let name = LEDS[(v as usize).min(LEDS.len() - 1)].1;
                    run(&[
                        "sudo",
                        "-n",
                        "/usr/local/sbin/q1-led",
                        "set",
                        "override=1",
                        &format!("effect={name}"),
                    ])
                }
                key => set(&format!("{key}={v:.2}")),
            }
        }
        Remote(key) => run(&["/usr/local/bin/q1-ui", "quality", key, &format!("{v:.0}")]),
        Hands => crate::device::perform(crate::device::Action::Hands(v > 0.5)),
        _ => true,
    }
}

/// What the System page says about the headset.
pub fn about() -> Vec<(&'static str, String)> {
    let os = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let field = |key: &str| {
        os.lines()
            .find_map(|l| l.strip_prefix(key))
            .map(|v| v.trim_matches('"').to_string())
            .unwrap_or_default()
    };
    let version = [field("VERSION_ID="), field("BUILD_ID=")]
        .into_iter()
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let disk = output(&["df", "-kP", "/home"]).and_then(|t| {
        let mut f = t
            .lines()
            .nth(1)?
            .split_whitespace()
            .skip(1)
            .map(|v| v.parse::<f64>().unwrap_or(0.) / 1048576.);
        let (size, _, free) = (f.next()?, f.next()?, f.next()?);
        (size > 0.).then(|| format!("{free:.0} GB free"))
    });
    let up = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|t| t.split('.').next()?.parse::<u64>().ok())
        .map(|s| format!("{} h {:02} min", s / 3600, s / 60 % 60));
    vec![
        ("OS Name", field("NAME=")),
        ("SteamOS", version),
        ("Dashboard", "Orbit".into()),
        (
            "Kernel",
            kernel.split('-').next().unwrap_or_default().trim().into(),
        ),
        ("Storage", disk.unwrap_or_default()),
        ("On for", up.unwrap_or_default()),
    ]
}

fn own_file() -> PathBuf {
    home().join(".config/q1-panel/settings.tsv")
}
fn own_options() -> impl Iterator<Item = (Own, &'static Opt)> {
    OPTIONS.iter().filter_map(|o| {
        if let Store::Own(own) = o.store {
            Some((own, o))
        } else {
            None
        }
    })
}
/// The panel's own settings, with what is out of range or unknown left out.
pub fn own_parse(text: &str) -> Vec<(Own, f32)> {
    text.lines()
        .filter_map(|l| {
            let (name, v) = l.split_once('\t')?;
            let (own, o) = own_options().find(|(own, _)| format!("{own:?}") == name)?;
            let v = v.trim().parse::<f32>().ok()?;
            let fits = match o.kind {
                Slide(from, to, ..) => (from..=to).contains(&v),
                _ => v == 0. || v == 1.,
            };
            fits.then_some((own, v))
        })
        .collect()
}
pub fn own_load() -> Vec<(Own, f32)> {
    own_parse(&fs::read_to_string(own_file()).unwrap_or_default())
}
pub fn own_save(get: impl Fn(Own) -> f32) {
    let text: String = own_options()
        .map(|(own, _)| format!("{own:?}\t{}\n", get(own)))
        .collect();
    let path = own_file();
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let new = path.with_extension("new");
    if fs::write(&new, text).is_ok() {
        let _ = fs::rename(new, path);
    }
}

#[test]
fn the_table_is_sound() {
    for o in OPTIONS {
        assert!(
            !o.name.is_empty() && !o.what.is_empty() && o.what.len() < 62,
            "{}",
            o.name
        );
        let fits = match o.kind {
            Slide(from, to, step, power, _) => {
                assert!(from < to && step > 0. && power > 0.);
                for f in [0., 0.2, 0.5, 1.] {
                    let v = o.kind.at(f);
                    assert!((from..=to).contains(&v), "{}", o.name);
                    assert!(
                        (o.kind.at(o.kind.place(v)) - v).abs() < step / 2.,
                        "{}",
                        o.name
                    );
                }
                (from..=to).contains(&o.default)
            }
            Pick(list) => list.iter().any(|v| v.1 == o.default),
            Switch => o.default == 0. || o.default == 1.,
        };
        assert!(fits || o.default.is_nan(), "{}'s default", o.name);
    }
    assert!(
        [VOLUME, BRIGHTNESS, Room, Hands]
            .into_iter()
            .all(|s| index(s).is_some())
    );
    // a dark panel would leave the user in the dark
    assert!(OPTIONS[0].kind.at(0.) > 0.01);
}
#[test]
fn files_are_edited_not_replaced() {
    let conf = "control=mangohud\nno_display\nfsr_steam_sharpness=5\n";
    assert_eq!(hud_level(conf), 0.);
    let on = hud_conf(conf, 3);
    assert_eq!(on, "control=mangohud\nfsr_steam_sharpness=5\npreset=3\n");
    assert_eq!(hud_level(&on), 3.);
    assert_eq!(
        hud_conf(&on, 0),
        "control=mangohud\nfsr_steam_sharpness=5\nno_display\n"
    );
    assert_eq!(led("effect=fire\n", "effect"), Some(0.));
    assert_eq!(led("effect=fire\noverride=1\n", "effect"), Some(10.));
    assert_eq!(led("effect=fire\noverride=0\n", "effect"), Some(0.));
    assert_eq!(led("brightness=0.5\n", "brightness"), Some(0.5));
}
#[test]
fn the_panels_own_settings_are_checked() {
    let got = own_parse("PanelDist\t2.5\nPanelWidth\t90\nCinema\t0\nOther\t1\nPanelCurve\tNaN\n");
    assert_eq!(got, [(Own::PanelDist, 2.5), (Own::Cinema, 0.)]);
}
/// Run on the headset as steamos (docs/desktop.md): each thing the thread reads is written back as it is.
#[test]
#[ignore]
fn on_the_headset_what_is_read_is_written_back() {
    for tab in [Tab::Sound, Tab::Stream, Tab::System] {
        for (i, v) in read_slow(tab) {
            let o = &OPTIONS[i];
            println!("{} / {}: {v:?}", o.group, o.name);
            // one Remote Play write is enough: it goes through the same message
            if let Some(v) = v.filter(|_| !matches!(o.store, Remote(k) if k != "quality")) {
                assert!(write_slow(o.store, v), "{} not written", o.name);
            }
        }
    }
    println!("{:?}", about());
}

// The tests link without bridge.cpp: SteamVR has no settings there.
#[cfg(test)]
unsafe fn setting_get(_: *const i8, _: *const i8, _: i32, _: *mut f32) -> bool {
    false
}
#[cfg(test)]
unsafe fn setting_set(_: *const i8, _: *const i8, _: i32, _: f32) -> bool {
    false
}
