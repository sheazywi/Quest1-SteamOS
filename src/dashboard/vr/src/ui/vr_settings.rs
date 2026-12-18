//! VR Settings: SteamVR's settings tree as the page of the settings, the way SteamVR's own "Show advanced settings"
//! lists it. Sections first; "Valve internals" adds the drivers' and the ones Valve keeps for itself. A key is a card:
//! a switch for a bool, a minus and a plus around a number, a text shown as it is. What SteamOS owns is held
//! (vrsettings.rs `held`). The tree comes from vrsettings.rs, the values live from IVRSettings (options.rs).
use super::*;
use crate::{
    options::{self, Type},
    vrsettings,
};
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
    Switch {
        inv: bool,
    },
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
    Line {
        label,
        section,
        key,
        kind: Type::Bool,
        advanced,
        control: Control::Switch { inv: false },
    }
}
const fn no(label: &'static str, section: &'static str, key: &'static str) -> Line {
    Line {
        label,
        section,
        key,
        kind: Type::Bool,
        advanced: false,
        control: Control::Switch { inv: true },
    }
}
const fn num(
    label: &'static str,
    section: &'static str,
    key: &'static str,
    kind: Type,
    advanced: bool,
) -> Line {
    Line {
        label,
        section,
        key,
        kind,
        advanced,
        control: Control::Number,
    }
}
const fn info(
    label: &'static str,
    text: &'static str,
    section: &'static str,
    key: &'static str,
) -> Line {
    Line {
        label,
        section,
        key,
        kind: Type::Bool,
        advanced: false,
        control: Control::Info(text),
    }
}
const PAGES: [&str; 9] = [
    "General",
    "Play Area",
    "Dashboard",
    "Controllers",
    "Video",
    "Audio",
    "Startup / Shutdown",
    "Developer",
    "Steam Link",
];
const DEVELOPER: usize = 7;
const STEAM_LINK: usize = 8;
const GENERAL: &[Line] = &[
    info("Refresh Rate", "", "", ""),
    info(
        "Motion Smoothing",
        "Not Supported",
        "steamvr",
        "motionSmoothing",
    ),
    info(
        "Render Resolution",
        "Auto",
        "steamvr",
        "supersampleManualOverride",
    ),
    sw("SteamVR Home", "steamvr", "enableHomeApp", false),
    no("Notifications", "notifications", "DoNotDisturb"),
    sw(
        "SteamVR Always on Top",
        "userinterface",
        "StatusAlwaysOnTop",
        false,
    ),
    no(
        "Pause VR when computer is locked",
        "steamvr",
        "allowDisplayLockedMode",
    ),
    sw("IPD HUD", "steamvr", "ipdHUD", true),
];
const PLAY_AREA: &[Line] = &[
    num(
        "Boundary Style",
        "collisionBounds",
        "CollisionBoundsStyle",
        Type::Int,
        false,
    ),
    num(
        "Fade Distance",
        "collisionBounds",
        "CollisionBoundsFadeDistance",
        Type::Float,
        false,
    ),
    num(
        "Wall Height",
        "collisionBounds",
        "CollisionBoundsWallHeight",
        Type::Float,
        false,
    ),
    sw(
        "Line on the Floor",
        "collisionBounds",
        "CollisionBoundsGroundPerimeterOn",
        false,
    ),
];
const DASHBOARD: &[Line] = &[
    sw("Enable Dashboard", "dashboard", "enableDashboard", false),
    num(
        "Dashboard Scale",
        "dashboard",
        "dashboardScale",
        Type::Float,
        false,
    ),
    num(
        "Desktop Scale",
        "dashboard",
        "desktopScale",
        Type::Float,
        false,
    ),
    sw(
        "Allow Quitting Apps",
        "dashboard",
        "allowAppQuitting",
        false,
    ),
    sw("Show Power Options", "dashboard", "showPowerOptions", false),
    sw("Arcade Mode", "dashboard", "arcadeMode", true),
    sw("Window View", "dashboard", "enableWindowView", true),
];
const CONTROLLERS: &[Line] = &[
    sw(
        "Overlay Magnetism",
        "input",
        "overlayMagnetismEnabled",
        false,
    ),
    sw(
        "Overlay Filtering",
        "input",
        "overlayFilteringEnabled",
        false,
    ),
    num(
        "Thumbstick Deadzone",
        "input",
        "thumbstickDeadzone",
        Type::Int,
        false,
    ),
    num(
        "Left Thumbstick Rotation",
        "input",
        "leftThumbstickRotation",
        Type::Int,
        true,
    ),
    num(
        "Right Thumbstick Rotation",
        "input",
        "rightThumbstickRotation",
        Type::Int,
        true,
    ),
    num(
        "Laser Hides After (s)",
        "steamvr",
        "laserMouseAutoHideTimeout",
        Type::Int,
        true,
    ),
];
const VIDEO: &[Line] = &[
    num("Brightness", "steamvr", "analogGain", Type::Float, false),
    sw("Night Mode", "steamvr", "nightmode", false),
    sw(
        "Supersample Filtering",
        "steamvr",
        "allowSupersampleFiltering",
        true,
    ),
    info(
        "Manual Resolution",
        "Held by SteamOS",
        "steamvr",
        "supersampleScale",
    ),
    sw("Mirror View", "steamvr", "showMirrorView", false),
];
const AUDIO: &[Line] = &[
    sw("Mirror Playback", "audio", "enablePlaybackMirror", false),
    sw(
        "Separate Mirror Volume",
        "audio",
        "enablePlaybackMirrorIndependentVolume",
        true,
    ),
    sw(
        "Speakers and Headphones Together",
        "audio",
        "dualSpeakerAndJackOutput",
        true,
    ),
    sw("Mute Microphone Monitor", "audio", "muteMicMonitor", false),
];
const STARTUP: &[Line] = &[
    sw(
        "Start SteamVR When an App Starts",
        "steamvr",
        "startMonitorFromAppLaunch",
        false,
    ),
    sw(
        "Start the Dashboard With an App",
        "steamvr",
        "startDashboardFromAppLaunch",
        true,
    ),
    sw("Turn Off SteamVR on Exit", "power", "powerOffOnExit", false),
    sw(
        "Pause When Standing By",
        "power",
        "pauseCompositorOnStandby",
        false,
    ),
    num(
        "Screens Off After (s)",
        "power",
        "turnOffScreensTimeout",
        Type::Float,
        false,
    ),
    num(
        "Controllers Off After (s)",
        "power",
        "turnOffControllersTimeout",
        Type::Float,
        false,
    ),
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
const PURPLE: u32 = 0x705970;

#[cfg(not(test))]
fn eye_size() -> Option<(u32, u32)> {
    unsafe extern "C" {
        fn panel_eye_size(width: *mut u32, height: *mut u32);
    }
    let (mut w, mut h) = (0, 0);
    // Both outputs are live until the synchronous OpenVR query returns.
    unsafe { panel_eye_size(&mut w, &mut h) };
    (w > 0 && h > 0).then_some((w, h))
}

impl Panel {
    /// A line's value now (cached: IPC per frame would be too much); None when SteamVR has none.
    fn vr_line(&self, l: &Line) -> Option<f32> {
        self.vr_cache
            .iter()
            .find(|c| c.0 == (l.section, l.key))
            .and_then(|c| c.1)
    }
    /// Reads a page's keys, once when it is opened.
    pub(super) fn vr_load_page(&mut self) {
        self.vr_rate = crate::device::panel_rate();
        #[cfg(not(test))]
        {
            self.vr_eye = eye_size();
        }
        let mut keys: Vec<(&'static str, &'static str, Type)> =
            vec![(ADVANCED.0, ADVANCED.1, Type::Bool)];
        for page in 0..DEVELOPER {
            keys.extend(
                lines(page)
                    .iter()
                    .filter(|l| !l.key.is_empty())
                    .map(|l| (l.section, l.key, l.kind)),
            );
        }
        self.vr_cache = keys
            .into_iter()
            .map(|(s, k, t)| ((s, k), options::vr_get(s, k, t)))
            .collect();
        self.vr_cached = true;
    }
    /// The preview's values: every line has one, and Advanced is Show when asked.
    #[cfg(test)]
    pub fn vr_sample(&mut self, advanced: bool) {
        let mut cache = vec![((ADVANCED.0, ADVANCED.1), Some(advanced as u8 as f32))];
        for page in 0..DEVELOPER {
            cache.extend(
                lines(page)
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| !l.key.is_empty())
                    .map(|(i, l)| {
                        let sample = match l.key {
                            "enableHomeApp" => 0.,
                            "ipdHUD" => 1.,
                            _ if l.kind == Type::Bool => (i % 2) as f32,
                            _ => 3. + i as f32,
                        };
                        ((l.section, l.key), Some(sample))
                    }),
            );
        }
        self.vr_rate = 72;
        self.vr_eye = Some((1720, 1908));
        self.vr_cache = cache;
        self.vr_cached = true;
    }
    pub fn vr_put(&mut self, page: usize, line: usize, v: f32) {
        let Some(l) = lines(page).get(line) else {
            return;
        };
        if matches!(l.control, Control::Info(_)) {
            return;
        }
        let v = if matches!(l.control, Control::Switch { inv: true }) {
            1. - v
        } else {
            v
        };
        self.vr_write(l.section, l.key, l.kind, v);
    }
    fn vr_write(&mut self, section: &'static str, key: &'static str, kind: Type, v: f32) {
        if vrsettings::held(section, key) || !options::vr_set(section, key, kind, v) {
            self.status = "That setting could not be changed";
            return;
        }
        let back = options::vr_get(section, key, kind).unwrap_or(v);
        self.vr_live_of = None;
        if let Some(c) = self.vr_cache.iter_mut().find(|c| c.0 == (section, key)) {
            c.1 = Some(back);
        }
    }
    pub fn vr_advanced(&mut self, on: bool) {
        self.vr_write(ADVANCED.0, ADVANCED.1, Type::Bool, on as u8 as f32);
    }
    fn vr_shows_advanced(&self) -> bool {
        self.vr_cache
            .iter()
            .find(|c| c.0 == ADVANCED)
            .and_then(|c| c.1)
            .is_some_and(|v| v > 0.5)
    }
    pub(super) fn vr_pair(
        &mut self,
        p: &Pen,
        r: Rect,
        labels: [&str; 2],
        cmds: Option<[Command; 2]>,
        on: bool,
        accent: u32,
    ) {
        let half = r.2 / 2;
        p.round(r, 0x22252e, 4);
        for (i, name) in labels.into_iter().enumerate() {
            let c = Rect(r.0 + i as i32 * half, r.1, half, r.3);
            let hover = cmds.as_ref().is_some_and(|a| self.zone(c, a[i]));
            let selected = on == (i == 1);
            if hover || selected {
                p.round(c, if hover { FOCUS } else { accent }, 4);
            }
            let ink = if hover {
                INK
            } else if selected {
                LIGHT
            } else {
                SUB
            };
            p.put(c, 13, ink, selected, Align::Center, name);
        }
    }

    fn vr_pages(&mut self, p: &Pen) {
        let w = settings::SIDE_END - MAIN_X;
        p.block(Rect(MAIN_X, 0, MAIN_W, SURFACE), 0x0b1015);
        p.block(Rect(MAIN_X, 0, w, SURFACE), 0x22272c);
        let here = if matches!(self.view, View::VrSection(_)) {
            DEVELOPER
        } else {
            self.vr_page
        };
        self.with_sound(crate::sound::Sound::PagedSettingsNavigation, |this| {
            for (i, name) in PAGES.into_iter().enumerate() {
                let r = Rect(MAIN_X, 14 + i as i32 * 38, w, 38);
                let on = this.zone(r, VrPage(i as u8));
                if i == here {
                    p.block(r, 0x3d4450);
                } else if on {
                    p.shade(r, 0xffffff, 0.1, 0);
                }
                let ink = if i == here || on { LIGHT } else { 0xb8bcbf };
                p.put(
                    Rect(r.0 + 20, r.1, w - 26, r.3),
                    13,
                    ink,
                    i == here,
                    Align::Left,
                    name,
                );
            }
        });
        let r = Rect(MAIN_X + 18, SURFACE - 52, w - 36, 32);
        p.medium(Rect(r.0, r.1 - 26, r.2, 22), 12, LIGHT, "Advanced Settings");
        self.vr_pair(
            p,
            r,
            ["Hide", "Show"],
            Some([VrAdvanced(false), VrAdvanced(true)]),
            self.vr_shows_advanced(),
            PURPLE,
        );
    }

    fn vr_lines(&mut self, p: &Pen, page: usize) {
        let show = self.vr_shows_advanced();
        let rows = lines(page)
            .iter()
            .enumerate()
            .filter(|(_, l)| show || !l.advanced);
        let pitch = |l: &Line| match l.key {
            "" | "motionSmoothing" => 33,
            "supersampleManualOverride" => 102,
            _ => 46,
        };
        let x = settings::SIDE_END + 44;
        let control = x + 318;
        let height = 42 + rows.clone().map(|(_, l)| pitch(l)).sum::<i32>() + 16;
        let scroll = self.set_scroll_max((height - SURFACE).max(0) as f32);
        let area = Rect(
            settings::SIDE_END,
            0,
            MAIN_X + MAIN_W - settings::SIDE_END,
            SURFACE,
        );
        self.with_clip(p, area, |this| {
            let mut y = 42 - scroll;
            for (n, l) in rows {
                let h = pitch(l);
                let r = Rect(control, y + if h == 33 { 0 } else { 7 }, 288, 32);
                y += h;
                p.medium(Rect(x, r.1, r.0 - x - 8, r.3), 13, LIGHT, l.label);
                let v = this.vr_line(l);
                let put = |value| VrPut(page as u8, n as u8, value);
                match l.control {
                    Control::Info(_) if l.key.is_empty() => {
                        p.title(r, 13, LIGHT, &format!("{} Hz", this.vr_rate));
                    }
                    Control::Info(_) if l.key == "supersampleManualOverride" => {
                        // SteamOS owns the scale. Show the actual setting without registering write targets.
                        let inset = Rect(x, r.bottom() + 6, r.right() + 6 - x, 54);
                        p.round(Rect(r.0 - 6, r.1 - 6, r.2 + 12, r.3 + 26), 0x15191f, 9);
                        p.round(inset, 0x15191f, 9);
                        if let Some(manual) = v {
                            this.vr_pair(p, r, ["Custom", "Auto"], None, manual < 0.5, 0x343945);
                        } else {
                            p.medium(r, 13, SUB, "Managed by SteamOS");
                        }
                        p.medium(
                            Rect(x + 16, inset.1, 260, inset.3),
                            13,
                            LIGHT,
                            "Resolution Per Eye",
                        );
                        let size = this
                            .vr_eye
                            .map_or_else(|| "Unavailable".into(), |(w, h)| format!("{w} × {h}"));
                        p.title(Rect(r.0, inset.1, r.2, inset.3), 13, LIGHT, &size);
                    }
                    Control::Info(text) => {
                        p.title(r, 13, LIGHT, text);
                    }
                    _ if vrsettings::held(l.section, l.key) => {
                        let text = v.map_or_else(
                            || "Held by SteamOS".into(),
                            |v| format!("{}   ·   Held by SteamOS", vrsettings::show(l.kind, v)),
                        );
                        p.label(r, 13, SUB, &text);
                    }
                    _ if v.is_none() => {
                        p.label(r, 13, SUB, "Not available");
                    }
                    Control::Switch { inv } => {
                        let accent = if l.advanced || l.key == "allowDisplayLockedMode" {
                            PURPLE
                        } else {
                            0x343945
                        };
                        this.vr_pair(
                            p,
                            r,
                            ["Off", "On"],
                            Some([put(0.), put(1.)]),
                            (v.unwrap() > 0.5) != inv,
                            accent,
                        );
                    }
                    Control::Number => {
                        let v = v.unwrap();
                        let step = |dir| put(vrsettings::step(l.kind, None, v, dir));
                        p.round(r, 0x22252e, 4);
                        p.put(
                            r,
                            14,
                            LIGHT,
                            true,
                            Align::Center,
                            &vrsettings::show(l.kind, v),
                        );
                        this.knob(p, Rect(r.0, r.1, 56, r.3), Icon::Minus, step(-1));
                        this.knob(p, Rect(r.right() - 56, r.1, 56, r.3), Icon::Plus, step(1));
                    }
                }
            }
        });
        p.scrollbar(
            Rect(area.right() - 15, 10, 7, SURFACE - 20),
            self.scroll,
            self.scroll_max,
        );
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
        (0..self.vr.len())
            .filter(|&i| self.vr_internals || !self.vr[i].internal)
            .collect()
    }
    /// A key's value now: SteamVR's own, or its default while SteamVR has none of it.
    fn vr_value(&self, section: usize, key: usize) -> Option<f32> {
        let k = &self.vr[section].keys[key];
        match (
            self.vr_live.get(key).copied().flatten(),
            self.vr_live_of == Some(section),
        ) {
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
        self.vr_live = s
            .keys
            .iter()
            .map(|k| k.kind.and_then(|t| options::vr_get(&s.name, &k.name, t)))
            .collect();
        self.vr_live_of = Some(section);
    }
    /// Writes a key; the card shows what SteamVR kept.
    pub fn vr_apply(&mut self, key: usize, v: f32) {
        let Some(section) = self.vr_section_index() else {
            return;
        };
        let Some(s) = self.vr.get(section) else {
            return;
        };
        let Some(k) = s.keys.get(key) else { return };
        let Some(kind) = k.kind else { return };
        if vrsettings::held(&s.name, &k.name) || !options::vr_set(&s.name, &k.name, kind, v) {
            self.status = "That setting could not be changed";
            return;
        }
        let back = options::vr_get(&s.name, &k.name, kind).unwrap_or(v);
        if let Some(c) = self
            .vr_cache
            .iter_mut()
            .find(|c| c.0.0 == s.name && c.0.1 == k.name)
        {
            c.1 = Some(back);
        }
        if let Some(slot) = self.vr_live.get_mut(key) {
            *slot = Some(back);
        }
    }

    // Both the Steam Link tab and the Developer list can open the same section.
    // Resolve it identically for drawing and for writes.
    fn vr_section_index(&self) -> Option<usize> {
        match self.view {
            View::VrSection(i) if (i as usize) < self.vr.len() => Some(i as usize),
            View::VrSettings if self.vr_page == STEAM_LINK => {
                self.vr.iter().position(|s| s.name.contains("vrlink"))
            }
            _ => None,
        }
    }

    pub(super) fn vr_page(&mut self, p: &Pen) {
        self.vr_tree();
        if !self.vr_cached {
            self.vr_load_page();
        }
        self.vr_pages(p);
        if let Some(i) = self.vr_section_index() {
            return self.vr_section(p, i);
        }
        match self.vr_page {
            DEVELOPER => self.vr_sections(p),
            STEAM_LINK => self.empty(
                p,
                Rect(X, TOP, WIDE, SURFACE - TOP),
                Icon::Settings,
                "Steam Link has no settings here",
            ),
            page => self.vr_lines(p, page),
        }
    }
    fn vr_sections(&mut self, p: &Pen) {
        let shown = self.vr_shown();
        let area = Rect(X, TOP, WIDE, SURFACE - TOP);
        let internals_head = if shown.iter().any(|&i| self.vr[i].internal) {
            36
        } else {
            0
        };
        let height = HEAD + 72 + 2 * PITCH + internals_head + shown.len() as i32 * PITCH + 10;
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        let y0 = TOP - scroll;
        let (internals, dev) = (self.vr_internals, self.dev_vr);
        self.with_clip(p, Rect(X - 4, TOP - 4, WIDE + 8, area.3 + 4), |this| {
            p.title(Rect(X, y0, WIDE, 28), 16, LIGHT, "Developer");
            let y = y0 + HEAD + 36;
            p.medium(Rect(X, y - 36, WIDE, 36), 15, 0xdcdedf, "Advanced");
            this.setting(
                p,
                y,
                "Valve internals",
                "The drivers' settings and the ones Valve keeps for itself",
            );
            this.toggle(
                p,
                Rect(RIGHT - 12 - 38, y + 22, 38, 20),
                Command::VrInternals,
                internals,
            );
            let d = y + PITCH;
            this.setting(
                p,
                d,
                "Keep VR running",
                "SteamVR stays open unworn (2 h, then off)",
            );
            this.toggle(
                p,
                Rect(RIGHT - 12 - 38, d + 22, 38, 20),
                Command::DevVr,
                dev,
            );
            let mut at = d + PITCH + 36;
            p.medium(
                Rect(X, at - 36, WIDE, 36),
                15,
                0xdcdedf,
                "SteamVR's settings, section by section",
            );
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
                    let on = this.zone_with_sound(
                        r,
                        Command::Go(View::VrSection(i as u8)),
                        crate::sound::Sound::PagedSettingsNavigation,
                    );
                    p.round(r, if on { FOCUS } else { RAISED }, 2);
                    let ink = if on { INK } else { 0xffffff };
                    p.label(Rect(X + 12, at + 12, 340, 20), 15, ink, &name);
                    let what = if n == 1 {
                        "1 setting".to_owned()
                    } else {
                        format!("{n} settings")
                    };
                    p.label(
                        Rect(X + 12, at + 36, 340, 16),
                        11,
                        if on { INK } else { 0xb8bcbf },
                        &what,
                    );
                    p.icon(
                        r.right() - 24,
                        at + ROW / 2,
                        Icon::Next,
                        ink,
                        if on { FOCUS } else { RAISED },
                    );
                }
                at += PITCH;
            }
        });
        p.scrollbar(
            Rect(RIGHT + 5, TOP, 4, area.3 - 12),
            self.scroll,
            self.scroll_max,
        );
    }
    fn vr_section(&mut self, p: &Pen, section: usize) {
        self.vr_read(section);
        let (name, count) = (self.vr[section].name.clone(), self.vr[section].keys.len());
        let title = if self.view == View::VrSettings {
            "Steam Link"
        } else {
            "Developer"
        };
        p.title(Rect(X, TOP, WIDE, 28), 16, LIGHT, title);
        p.label(
            Rect(X, TOP + HEAD - 4, WIDE, 22),
            13,
            0xb8bcbf,
            &format!("{name}  ·  {count} settings"),
        );
        let area = Rect(X, TOP + HEAD + 24, WIDE, SURFACE - TOP - HEAD - 24);
        if count == 0 {
            return self.empty(p, area, Icon::Settings, "Nothing in this section");
        }
        self.list(p, area, PITCH, count, |this, k, y| {
            let key = &this.vr[section].keys[k];
            let (kname, kind, default, text) =
                (key.name.clone(), key.kind, key.default, key.text.clone());
            let held = vrsettings::held(&name, &kname);
            let now = this.vr_value(section, k);
            let what = match (kind, now) {
                (None, _) => text,
                (Some(t), Some(v)) if default.is_some_and(|d| (d - v).abs() > 1e-4) => {
                    format!("Default {}", vrsettings::show(t, default.unwrap_or(0.)))
                }
                (Some(_), _) if held => "Held by SteamOS".into(),
                (Some(t), _) => default.map_or("Added by you".into(), |d| {
                    format!("Default {}", vrsettings::show(t, d))
                }),
            };
            let what = if held && kind.is_some() && !what.starts_with("Held") {
                format!("{what}  ·  held by SteamOS")
            } else {
                what
            };
            p.round(Rect(X, y, WIDE, ROW), RAISED, 2);
            p.medium(Rect(X + 12, y + 12, 364, 20), 13, LIGHT, &kname);
            p.label(Rect(X + 12, y + 36, 364, 16), 11, 0xb8bcbf, &what);
            let right = RIGHT - 12;
            let (Some(kind), Some(v)) = (kind, now) else {
                if kind.is_none() {
                    p.put(
                        Rect(right - 300, y, 300, ROW),
                        13,
                        DIM,
                        false,
                        Align::Right,
                        "Text",
                    );
                }
                return;
            };
            if held {
                p.put(
                    Rect(right - 200, y, 200, ROW),
                    13,
                    DIM,
                    false,
                    Align::Right,
                    &vrsettings::show(kind, v),
                );
                return;
            }
            let reset = default.is_some_and(|d| (d - v).abs() > 1e-4);
            let mut x = right;
            if reset {
                x -= 92;
                this.button(
                    p,
                    Rect(x, y + 12, 92, 40),
                    Look::Plain,
                    None,
                    "Default",
                    Command::VrSet(k as u16, default.unwrap_or(0.)),
                );
                x -= 14;
            }
            if kind == Type::Bool {
                this.switch(
                    p,
                    Rect(x - 190, y + 16, 190, 32),
                    VrSet(k as u16, 0.),
                    VrSet(k as u16, 1.),
                    v > 0.5,
                );
            } else {
                let plus = Rect(x - 40, y + 12, 40, 40);
                let minus = Rect(x - 40 - 96 - 8 - 40, y + 12, 40, 40);
                let up = vrsettings::step(kind, default, v, 1);
                let down = vrsettings::step(kind, default, v, -1);
                this.button(
                    p,
                    plus,
                    Look::Plain,
                    Some(Icon::Plus),
                    "",
                    Command::VrSet(k as u16, up),
                );
                this.button(
                    p,
                    minus,
                    Look::Plain,
                    Some(Icon::Minus),
                    "",
                    Command::VrSet(k as u16, down),
                );
                p.put(
                    Rect(minus.right() + 4, y + 12, 88, 40),
                    15,
                    0xffffff,
                    true,
                    Align::Center,
                    &vrsettings::show(kind, v),
                );
            }
        });
    }
}
