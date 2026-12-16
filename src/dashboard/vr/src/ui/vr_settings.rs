//! VR Settings: SteamVR's settings tree as the page of the settings, the way SteamVR's own "Show advanced settings"
//! lists it. Sections first; "Valve internals" adds the drivers' and the ones Valve keeps for itself. A key is a card:
//! a switch for a bool, a minus and a plus around a number, a text shown as it is. What SteamOS owns is held
//! (vrsettings.rs `held`). The tree comes from vrsettings.rs, the values live from IVRSettings (options.rs).
use super::*;
use crate::{options::{self, Type}, vrsettings};
use kit::Look;
use settings::{TOP, WIDE, X};

const HEAD: i32 = 38;
const PITCH: i32 = 70;
const ROW: i32 = 64;


/// SteamVR's own settings window, as the screenshots of Steam Link VR show it (2026-12-15): a list of nine pages on the
/// left, "Advanced Settings: Hide / Show" under it, the page's settings on the right, one line each with a switch at
/// its end. The keys are the ones SteamVR's schema and defaults name (checked on the headset); "Advanced" rows show
/// with Show (SteamVR's own `steamvr/showAdvancedSettings`). Developer is the whole tree (the rest of this file).
#[derive(Clone, Copy)]
enum Control {
    /// the value as the switch shows it; `inv` when the key means the opposite
    Switch { inv: bool },
    Number,
    /// a fact: shown, not changed
    Info(&'static str),
}
struct Line {
    label: &'static str,
    section: &'static str,
    key: &'static str,
    kind: Type,
    advanced: bool,
    control: Control,
}
const fn sw(label: &'static str, section: &'static str, key: &'static str, advanced: bool) -> Line {
    Line { label, section, key, kind: Type::Bool, advanced, control: Control::Switch { inv: false } }
}
const fn no(label: &'static str, section: &'static str, key: &'static str) -> Line {
    Line { label, section, key, kind: Type::Bool, advanced: false, control: Control::Switch { inv: true } }
}
const fn num(label: &'static str, section: &'static str, key: &'static str, kind: Type, advanced: bool) -> Line {
    Line { label, section, key, kind, advanced, control: Control::Number }
}
const fn info(label: &'static str, text: &'static str, section: &'static str, key: &'static str) -> Line {
    Line { label, section, key, kind: Type::Bool, advanced: false, control: Control::Info(text) }
}
const PAGES: [&str; 9] =
    ["General", "Play Area", "Dashboard", "Controllers", "Video", "Audio", "Startup / Shutdown", "Developer", "Steam Link"];
const DEVELOPER: usize = 7;
const STEAM_LINK: usize = 8;
const GENERAL: &[Line] = &[
    info("Refresh Rate", "", "", ""), // the text is the boot's rate, filled in when drawn
    info("Motion Smoothing", "Not Supported", "steamvr", "motionSmoothing"),
    info("Render Resolution", "Auto", "steamvr", "supersampleManualOverride"),
    sw("SteamVR Home", "steamvr", "enableHomeApp", false),
    no("Notifications", "notifications", "DoNotDisturb"),
    sw("SteamVR Always on Top", "userinterface", "StatusAlwaysOnTop", false),
    no("Pause VR when computer is locked", "steamvr", "allowDisplayLockedMode"),
    sw("Night Mode", "steamvr", "nightmode", true),
    sw("Mirror View", "steamvr", "showMirrorView", true),
];
const PLAY_AREA: &[Line] = &[
    num("Boundary Style", "collisionBounds", "CollisionBoundsStyle", Type::Int, false),
    num("Fade Distance", "collisionBounds", "CollisionBoundsFadeDistance", Type::Float, false),
    num("Wall Height", "collisionBounds", "CollisionBoundsWallHeight", Type::Float, false),
    sw("Line on the Floor", "collisionBounds", "CollisionBoundsGroundPerimeterOn", false),
];
const DASHBOARD: &[Line] = &[
    sw("Enable Dashboard", "dashboard", "enableDashboard", false),
    num("Dashboard Scale", "dashboard", "dashboardScale", Type::Float, false),
    num("Desktop Scale", "dashboard", "desktopScale", Type::Float, false),
    sw("Allow Quitting Apps", "dashboard", "allowAppQuitting", false),
    sw("Show Power Options", "dashboard", "showPowerOptions", false),
    sw("Arcade Mode", "dashboard", "arcadeMode", true),
    sw("Window View", "dashboard", "enableWindowView", true),
];
const CONTROLLERS: &[Line] = &[
    sw("Overlay Magnetism", "input", "overlayMagnetismEnabled", false),
    sw("Overlay Filtering", "input", "overlayFilteringEnabled", false),
    num("Thumbstick Deadzone", "input", "thumbstickDeadzone", Type::Int, false),
    num("Left Thumbstick Rotation", "input", "leftThumbstickRotation", Type::Int, true),
    num("Right Thumbstick Rotation", "input", "rightThumbstickRotation", Type::Int, true),
    num("Laser Hides After (s)", "steamvr", "laserMouseAutoHideTimeout", Type::Int, true),
];
const VIDEO: &[Line] = &[
    num("Brightness", "steamvr", "analogGain", Type::Float, false),
    sw("Night Mode", "steamvr", "nightmode", false),
    sw("Supersample Filtering", "steamvr", "allowSupersampleFiltering", true),
    info("Manual Resolution", "Held by SteamOS", "steamvr", "supersampleScale"),
    sw("Mirror View", "steamvr", "showMirrorView", false),
];
const AUDIO: &[Line] = &[
    sw("Mirror Playback", "audio", "enablePlaybackMirror", false),
    sw("Separate Mirror Volume", "audio", "enablePlaybackMirrorIndependentVolume", true),
    sw("Speakers and Headphones Together", "audio", "dualSpeakerAndJackOutput", true),
    sw("Mute Microphone Monitor", "audio", "muteMicMonitor", false),
];
const STARTUP: &[Line] = &[
    sw("Start SteamVR When an App Starts", "steamvr", "startMonitorFromAppLaunch", false),
    sw("Start the Dashboard With an App", "steamvr", "startDashboardFromAppLaunch", true),
    sw("Turn Off SteamVR on Exit", "power", "powerOffOnExit", false),
    sw("Pause When Standing By", "power", "pauseCompositorOnStandby", false),
    num("Screens Off After (s)", "power", "turnOffScreensTimeout", Type::Float, false),
    num("Controllers Off After (s)", "power", "turnOffControllersTimeout", Type::Float, false),
];
fn lines(page: usize) -> &'static [Line] {
    match page {
        0 => GENERAL,
        1 => PLAY_AREA,
        2 => DASHBOARD,
        3 => CONTROLLERS,
        4 => VIDEO,
        5 => AUDIO,
        6 => STARTUP,
        _ => &[],
    }
}
const ADVANCED: (&str, &str) = ("steamvr", "showAdvancedSettings");
const PURPLE: u32 = 0x7a5a86;

impl Panel {
    /// A line's value now (cached: IPC per frame would be too much); None when SteamVR has none.
    fn vr_line(&self, l: &Line) -> Option<f32> {
        self.vr_cache.iter().find(|c| c.0 == (l.section, l.key)).and_then(|c| c.1)
    }
    /// Reads a page's keys, once when it is opened.
    pub(super) fn vr_load_page(&mut self) {
        let mut keys: Vec<(&'static str, &'static str, Type)> = vec![(ADVANCED.0, ADVANCED.1, Type::Bool)];
        for page in 0..DEVELOPER {
            keys.extend(lines(page).iter().filter(|l| !l.key.is_empty()).map(|l| (l.section, l.key, l.kind)));
        }
        self.vr_cache = keys.into_iter().map(|(s, k, t)| ((s, k), options::vr_get(s, k, t))).collect();
        self.vr_cached = true;
    }
    /// The preview's values: every line has one, and Advanced is Show when asked.
    #[cfg(test)]
    pub fn vr_sample(&mut self, advanced: bool) {
        let mut cache = vec![((ADVANCED.0, ADVANCED.1), Some(advanced as u8 as f32))];
        for page in 0..DEVELOPER {
            cache.extend(lines(page).iter().enumerate().filter(|(_, l)| !l.key.is_empty()).map(|(i, l)| {
                ((l.section, l.key), Some(if l.kind == Type::Bool { (i % 2) as f32 } else { 3. + i as f32 }))
            }));
        }
        self.vr_cache = cache;
        self.vr_cached = true;
    }
    pub fn vr_put(&mut self, page: usize, line: usize, v: f32) {
        let Some(l) = lines(page).get(line) else { return };
        let v = if matches!(l.control, Control::Switch { inv: true }) { 1. - v } else { v };
        self.vr_write(l.section, l.key, l.kind, v);
    }
    fn vr_write(&mut self, section: &'static str, key: &'static str, kind: Type, v: f32) {
        if vrsettings::held(section, key) || !options::vr_set(section, key, kind, v) {
            self.status = "That setting could not be changed";
            return;
        }
        let back = options::vr_get(section, key, kind).unwrap_or(v);
        if let Some(c) = self.vr_cache.iter_mut().find(|c| c.0 == (section, key)) {
            c.1 = Some(back);
        }
    }
    pub fn vr_advanced(&mut self, on: bool) {
        self.vr_write(ADVANCED.0, ADVANCED.1, Type::Bool, on as u8 as f32);
    }
    fn vr_shows_advanced(&self) -> bool {
        self.vr_cache.iter().find(|c| c.0 == ADVANCED).and_then(|c| c.1).is_some_and(|v| v > 0.5)
    }
    /// The nine pages on the left, and Advanced Settings Hide / Show at the bottom.
    fn vr_pages(&mut self, p: &Pen) {
        use settings::SIDE_END;
        let list = Rect(MAIN_X, TOPBAR_H, SIDE_END - MAIN_X, SURFACE - TOPBAR_H);
        p.block(list, 0x2b2d33);
        let here = if matches!(self.view, View::VrSection(_)) { DEVELOPER } else { self.vr_page };
        for (i, name) in PAGES.into_iter().enumerate() {
            let r = Rect(MAIN_X, list.1 + 6 + i as i32 * 40, list.2, 40);
            let on = self.zone(r, Command::VrPage(i as u8));
            if i == here {
                p.hgrad(r, 0x3d4450, 0x2b2d33, 0);
            } else if on {
                p.shade(r, 0xffffff, 0.1, 0);
            }
            let ink = if i == here || on { 0xffffff } else { 0xb8bcbf };
            p.label(Rect(r.0 + 24, r.1, r.2 - 30, r.3), 15, if i == here { 0xffffff } else { ink }, name);
        }
        let y = SURFACE - 70;
        p.label(Rect(MAIN_X + 16, y, 200, 20), 13, 0xffffff, "Advanced Settings");
        let on = self.vr_shows_advanced();
        let r = Rect(MAIN_X + 16, y + 26, 190, 34);
        p.round(r, 0x1d2026, 4);
        for (i, (text, cmd)) in [("Hide", Command::VrAdvanced(false)), ("Show", Command::VrAdvanced(true))].into_iter().enumerate() {
            let c = Rect(r.0 + 3 + i as i32 * 92, r.1 + 3, 92, 28);
            let pointed = self.zone(c, cmd);
            let lit = on == (i == 1);
            let (back, ink) = if pointed { (FOCUS, INK) } else if lit { (PURPLE, 0xffffff) } else { (0x1d2026, SUB) };
            p.round(c, back, 3);
            p.put(c, 14, ink, true, Align::Center, text);
        }
    }
    /// The lines of one page.
    fn vr_lines(&mut self, p: &Pen, page: usize) {
        let show = self.vr_shows_advanced();
        let shown: Vec<(usize, &Line)> = lines(page).iter().enumerate().filter(|(_, l)| show || !l.advanced).collect();
        let area = Rect(X, TOP - 20, WIDE, SURFACE - TOP + 20);
        self.list(p, area, 58, shown.len(), |this, i, y| {
            let (n, l) = shown[i];
            let held = vrsettings::held(l.section, l.key);
            p.round(Rect(X, y, WIDE, 52), RAISED, 2);
            p.label(Rect(X + 14, y, 380, 52), 15, 0xffffff, l.label);
            let right = RIGHT - 12;
            let v = this.vr_line(l);
            match l.control {
                Control::Info(text) => {
                    let text = match l.label {
                        "Refresh Rate" if crate::device::panel_rate() == 90 => "90 Hz, set at boot",
                        "Refresh Rate" => "72 Hz, set at boot",
                        _ => text,
                    };
                    p.put(Rect(right - 260, y, 260, 52), 14, 0xffffff, true, Align::Right, text);
                }
                _ if held => {
                    p.put(Rect(right - 260, y, 260, 52), 14, DIM, false, Align::Right, "Held by SteamOS");
                }
                Control::Switch { inv } => match v {
                    None => {
                        p.put(Rect(right - 260, y, 260, 52), 13, DIM, false, Align::Right, "Not available");
                    }
                    Some(v) => {
                        let on = (v > 0.5) != inv;
                        let (a, b) = (Command::VrPut(page as u8, n as u8, 0.), Command::VrPut(page as u8, n as u8, 1.));
                        this.switch(p, Rect(right - 132, y + 9, 132, 34), a, b, on);
                    }
                },
                Control::Number => match v {
                    None => {
                        p.put(Rect(right - 260, y, 260, 52), 13, DIM, false, Align::Right, "Not available");
                    }
                    Some(v) => {
                        let plus = Rect(right - 40, y + 6, 40, 40);
                        let minus = Rect(right - 40 - 96 - 8 - 40, y + 6, 40, 40);
                        let (up, down) = (vrsettings::step(l.kind, None, v, 1), vrsettings::step(l.kind, None, v, -1));
                        this.button(p, plus, Look::Plain, Some(Icon::Plus), "", Command::VrPut(page as u8, n as u8, up));
                        this.button(p, minus, Look::Plain, Some(Icon::Minus), "", Command::VrPut(page as u8, n as u8, down));
                        p.put(Rect(minus.right() + 4, y + 6, 88, 40), 15, 0xffffff, true, Align::Center, &vrsettings::show(l.kind, v));
                    }
                },
            }
        });
    }
}

impl Panel {
    /// The tree is read once, when the page is first opened.
    fn vr_tree(&mut self) {
        if !self.vr_loaded {
            self.vr_loaded = true;
            if self.vr.is_empty() {
                self.vr = vrsettings::load();
            }
        }
    }
    /// The sections shown now, by their place in the tree.
    fn vr_shown(&self) -> Vec<usize> {
        (0..self.vr.len()).filter(|&i| self.vr_internals || !self.vr[i].internal).collect()
    }
    /// A key's value now: SteamVR's own, or its default while SteamVR has none of it.
    fn vr_value(&self, section: usize, key: usize) -> Option<f32> {
        let k = &self.vr[section].keys[key];
        match (self.vr_live.get(key).copied().flatten(), self.vr_live_of == Some(section)) {
            (Some(v), true) => Some(v),
            _ => k.default,
        }
    }
    /// Reads a section's keys from SteamVR when it is opened.
    fn vr_read(&mut self, section: usize) {
        if self.vr_live_of == Some(section) {
            return;
        }
        let s = &self.vr[section];
        self.vr_live = s.keys.iter().map(|k| k.kind.and_then(|t| options::vr_get(&s.name, &k.name, t))).collect();
        self.vr_live_of = Some(section);
    }
    /// Writes a key; the card shows what SteamVR kept.
    pub fn vr_apply(&mut self, key: usize, v: f32) {
        let View::VrSection(section) = self.view else { return };
        let section = section as usize;
        let Some(s) = self.vr.get(section) else { return };
        let Some(k) = s.keys.get(key) else { return };
        let Some(kind) = k.kind else { return };
        if vrsettings::held(&s.name, &k.name) || !options::vr_set(&s.name, &k.name, kind, v) {
            self.status = "That setting could not be changed";
            return;
        }
        let back = options::vr_get(&s.name, &k.name, kind).unwrap_or(v);
        if let Some(slot) = self.vr_live.get_mut(key) {
            *slot = Some(back);
        }
    }

    pub(super) fn vr_page(&mut self, p: &Pen) {
        self.vr_tree();
        if !self.vr_cached {
            self.vr_load_page();
        }
        self.vr_pages(p);
        match (self.view, self.vr_page) {
            (View::VrSection(i), _) if (i as usize) < self.vr.len() => self.vr_section(p, i as usize),
            (_, DEVELOPER) => self.vr_sections(p),
            (_, STEAM_LINK) => match self.vr.iter().position(|s| s.name.contains("vrlink")) {
                Some(i) => self.vr_section(p, i),
                None => self.empty(p, Rect(X, TOP, WIDE, SURFACE - TOP), Icon::Settings, "Steam Link has no settings here"),
            },
            (_, page) => self.vr_lines(p, page),
        }
    }
    fn vr_sections(&mut self, p: &Pen) {
        let shown = self.vr_shown();
        let area = Rect(X, TOP, WIDE, SURFACE - TOP);
        let height = HEAD + 36 + PITCH + 36 + PITCH + 36 + 36 + shown.len() as i32 * PITCH + 10;
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        let y0 = TOP - scroll;
        let (internals, dev) = (self.vr_internals, self.dev_vr);
        self.with_clip(p, Rect(X - 4, TOP - 4, WIDE + 8, area.3 + 4), |this| {
            p.title(Rect(X, y0, WIDE, 28), 22, 0xffffff, "VR Settings");
            let y = y0 + HEAD + 36;
            p.medium(Rect(X, y - 36, WIDE, 36), 15, 0xdcdedf, "Advanced");
            this.setting(p, y, "Valve internals", "The drivers' settings and the ones Valve keeps for itself");
            this.toggle(p, Rect(RIGHT - 12 - 38, y + 22, 38, 20), Command::VrInternals, internals);
            let d = y + PITCH;
            this.setting(p, d, "Keep VR running", "SteamVR stays open unworn (2 h, then off)");
            this.toggle(p, Rect(RIGHT - 12 - 38, d + 22, 38, 20), Command::DevVr, dev);
            let mut at = d + PITCH + 36;
            p.medium(Rect(X, at - 36, WIDE, 36), 15, 0xdcdedf, "SteamVR's settings, section by section");
            let mut valve = false;
            for &i in &shown {
                if this.vr[i].internal && !valve {
                    valve = true;
                    at += 36;
                    p.medium(Rect(X, at - 36, WIDE, 36), 15, 0xdcdedf, "Valve internals");
                }
                if at >= TOP - PITCH && at < SURFACE {
                    let (name, n) = (this.vr[i].name.clone(), this.vr[i].keys.len());
                    let r = Rect(X, at, WIDE, ROW);
                    let on = this.zone(r, Command::Go(View::VrSection(i as u8)));
                    p.round(r, if on { FOCUS } else { RAISED }, 2);
                    let ink = if on { INK } else { 0xffffff };
                    p.label(Rect(X + 12, at + 12, 340, 20), 15, ink, &name);
                    let what = if n == 1 { "1 setting".to_owned() } else { format!("{n} settings") };
                    p.label(Rect(X + 12, at + 36, 340, 16), 11, if on { INK } else { 0xb8bcbf }, &what);
                    p.icon(r.right() - 24, at + ROW / 2, Icon::Next, ink, if on { FOCUS } else { RAISED });
                }
                at += PITCH;
            }
        });
        p.scrollbar(Rect(RIGHT + 5, TOP, 4, area.3 - 12), self.scroll, self.scroll_max);
    }
    fn vr_section(&mut self, p: &Pen, section: usize) {
        self.vr_read(section);
        let (name, count) = (self.vr[section].name.clone(), self.vr[section].keys.len());
        p.title(Rect(X, TOP, WIDE, 28), 22, 0xffffff, "VR Settings");
        p.label(Rect(X, TOP + HEAD - 4, WIDE, 22), 13, 0xb8bcbf, &format!("{name}  ·  {count} settings"));
        let area = Rect(X, TOP + HEAD + 24, WIDE, SURFACE - TOP - HEAD - 24);
        if count == 0 {
            return self.empty(p, area, Icon::Settings, "Nothing in this section");
        }
        self.list(p, area, PITCH, count, |this, k, y| {
            let key = &this.vr[section].keys[k];
            let (kname, kind, default, text) = (key.name.clone(), key.kind, key.default, key.text.clone());
            let held = vrsettings::held(&name, &kname);
            let now = this.vr_value(section, k);
            let what = match (kind, now) {
                (None, _) => text,
                (Some(t), Some(v)) if default.is_some_and(|d| (d - v).abs() > 1e-4) => {
                    format!("Default {}", vrsettings::show(t, default.unwrap_or(0.)))
                }
                (Some(_), _) if held => "Held by SteamOS".into(),
                (Some(t), _) => default.map_or("Added by you".into(), |d| format!("Default {}", vrsettings::show(t, d))),
            };
            let what = if held && kind.is_some() && !what.starts_with("Held") { format!("{what}  ·  held by SteamOS") } else { what };
            p.round(Rect(X, y, WIDE, ROW), RAISED, 2);
            p.label(Rect(X + 12, y + 12, 400, 20), 15, 0xffffff, &kname);
            p.label(Rect(X + 12, y + 36, 400, 16), 11, 0xb8bcbf, &what);
            let right = RIGHT - 12;
            let (Some(kind), Some(v)) = (kind, now) else {
                if kind.is_none() {
                    p.put(Rect(right - 300, y, 300, ROW), 13, DIM, false, Align::Right, "Text");
                }
                return;
            };
            if held {
                p.put(Rect(right - 200, y, 200, ROW), 13, DIM, false, Align::Right, &vrsettings::show(kind, v));
                return;
            }
            let reset = default.is_some_and(|d| (d - v).abs() > 1e-4);
            let mut x = right;
            if reset {
                x -= 92;
                this.button(p, Rect(x, y + 12, 92, 40), Look::Plain, None, "Default", Command::VrSet(k as u16, default.unwrap_or(0.)));
                x -= 14;
            }
            if kind == Type::Bool {
                this.toggle(p, Rect(x - 38, y + 22, 38, 20), Command::VrSet(k as u16, (v < 0.5) as u8 as f32), v > 0.5);
            } else {
                let plus = Rect(x - 40, y + 12, 40, 40);
                let minus = Rect(x - 40 - 96 - 8 - 40, y + 12, 40, 40);
                let up = vrsettings::step(kind, default, v, 1);
                let down = vrsettings::step(kind, default, v, -1);
                this.button(p, plus, Look::Plain, Some(Icon::Plus), "", Command::VrSet(k as u16, up));
                this.button(p, minus, Look::Plain, Some(Icon::Minus), "", Command::VrSet(k as u16, down));
                p.put(Rect(minus.right() + 4, y + 12, 88, 40), 15, 0xffffff, true, Align::Center, &vrsettings::show(kind, v));
            }
        });
    }
}
