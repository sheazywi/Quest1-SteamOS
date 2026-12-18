//! The settings: the pages on the left, the page's settings on the right, each with its control at the end of its
//! line: a switch, choices, a menu or a slider, as in SteamVR's own settings. The table is in options.rs.
use super::*;
use crate::device::Action;
use crate::options::{self, AURORAS, COLORS, Kind, OPTIONS, Own, Store, Tab};
use kit::Look;

// 2026-12-16: the in-headset sidebar takes about a fifth of the page width.
pub(super) const SIDE_END: i32 = MAIN_X + 192;
pub(super) const X: i32 = SIDE_END + 25;
pub(super) const WIDE: i32 = RIGHT - X;
pub(super) const TOP: i32 = 44;
const HEAD: i32 = 30;
const ROW: i32 = 64;
const PITCH: i32 = 70;
const GROUP: i32 = 36;
const LIST_LINE: i32 = 32;
const DIVIDER: i32 = 12;
const PAGE: u32 = 0x1a1c21;
const LIST: u32 = 0x2b2d33;
const SLIDER: i32 = 250;
/// Steam's 22 pages in its order, then the headset's own; None where a line is drawn between groups.
/// Where the view is SteamSettings the panel has nothing of its own for that page.
fn pages() -> Vec<Option<(&'static str, View, Icon)>> {
    use View::{Blue, Controls, Options, Performance, Power, SteamSettings as S, Wifi};
    vec![
        Some(("System", Options(Tab::System), Icon::Settings)),
        Some(("Internet", Wifi, Icon::Rss)),
        Some(("Storage", S(2), Icon::Drive)),
        None,
        Some(("Display", Controls, Icon::Screen)),
        Some(("Audio", Options(Tab::Sound), Icon::Sound)),
        Some(("Voice", S(5), Icon::Mic)),
        Some(("Controller", Options(Tab::Input), Icon::Pad)),
        Some(("Keyboard", S(7), Icon::Keyboard)),
        Some(("Accessibility", S(8), Icon::Access)),
        None,
        Some(("Notifications", S(9), Icon::Alert)),
        Some(("Friends & Chat", S(10), Icon::Friends)),
        Some(("Downloads", S(11), Icon::Downloads)),
        Some(("Cloud", S(12), Icon::Cloud)),
        Some(("In Game", S(13), Icon::Overlay)),
        Some(("Family", S(14), Icon::Family)),
        Some(("Remote Play", Options(Tab::Stream), Icon::Remote)),
        Some(("Orbit Connect", View::Connect, Icon::Screen)),
        Some(("In-Game Voice", S(16), Icon::Mic)),
        Some(("Game Recording", S(17), Icon::Rec)),
        None,
        Some(("Home", S(18), Icon::Home)),
        Some(("Library", S(19), Icon::Library)),
        Some(("Store", S(20), Icon::Cart)),
        Some(("Interface", S(21), Icon::Screen)),
        None,
        Some(("Room", Options(Tab::Room), Icon::Headset)),
        Some(("Panel & Screen", Options(Tab::Theater), Icon::Screen)),
        Some(("Bluetooth", Blue, Icon::Bluetooth)),
        Some(("Performance", Performance, Icon::Chart)),
        Some(("Power", Power, Icon::Bolt)),
        Some(("VR Settings", View::VrSettings, Icon::Settings)),
    ]
}
fn page_name(view: View) -> &'static str {
    if matches!(view, View::VrSection(_)) {
        return "VR Settings";
    }
    pages()
        .into_iter()
        .flatten()
        .find(|p| p.1 == view)
        .map_or("Settings", |p| p.0)
}
/// The widest row of choices shown side by side; more of them open as a menu.
const SIDE: i32 = 320;

impl View {
    /// The settings page made of options this is, if it is one.
    pub fn tab(self) -> Option<Tab> {
        match self {
            View::Controls => Some(Tab::Display),
            View::Options(tab) => Some(tab),
            _ => None,
        }
    }
}
impl Panel {
    fn own(&self, own: Own) -> f32 {
        match own {
            Own::PanelWidth => self.placed.0[0],
            Own::PanelDist => self.placed.0[1],
            Own::PanelDown => self.placed.0[2],
            Own::PanelCurve => self.placed.0[3],
            Own::Cinema => self.cinema_on() as u8 as f32,
            Own::ScreenWidth => self.theater_w(),
            Own::ScreenDist => self.theater_d(),
            Own::ScreenCurve => self.theater_c(),
            Own::Clock24 => self.clock24 as u8 as f32,
            Own::SteamHere => self.steam_here as u8 as f32,
            Own::Stock => self.stock as u8 as f32,
        }
    }
    pub fn set_own(&mut self, own: Own, v: f32) {
        match own {
            Own::PanelWidth => self.placed.0[0] = v,
            Own::PanelDist => self.placed.0[1] = v,
            Own::PanelDown => self.placed.0[2] = v,
            Own::PanelCurve => self.placed.0[3] = v,
            Own::Cinema => self.cinema_off = v < 0.5,
            Own::Clock24 => self.clock24 = v > 0.5,
            Own::SteamHere => self.steam_here = v > 0.5,
            Own::Stock => self.stock = v > 0.5,
            Own::ScreenWidth | Own::ScreenDist | Own::ScreenCurve => {
                let (w, d, c) = (self.theater_w(), self.theater_d(), self.theater_c());
                (self.theater_width, self.theater_dist, self.theater_curve) = match own {
                    Own::ScreenWidth => (v, d, c),
                    Own::ScreenDist => (w, v, c),
                    _ => (w, d, v),
                };
            }
        }
    }
    pub fn save_own(&self) {
        options::own_save(|own| self.own(own));
    }
    /// What a setting is at now; None while it is not known.
    pub fn value(&self, i: usize) -> Option<f32> {
        match OPTIONS[i].store {
            Store::Own(own) => Some(self.own(own)),
            Store::Room => Some(self.stats.room as u8 as f32),
            Store::Hands => Some((self.stats.hands == "hands") as u8 as f32),
            _ => self.values.get(i).copied().flatten(),
        }
    }
    /// Changes a setting here; the main loop then applies what is in `changed`.
    pub fn set_value(&mut self, i: usize, v: f32) {
        if self.value(i) == Some(v) {
            return;
        }
        match OPTIONS[i].store {
            Store::Own(own) => self.set_own(own, v),
            // shown at once; the headset's own word comes with the next reading
            Store::Room => self.stats.room = v > 0.5,
            Store::Hands => self.stats.hands = if v > 0.5 { "hands" } else { "controllers" }.into(),
            _ => {
                self.values.resize(OPTIONS.len(), None);
                self.values[i] = Some(v);
            }
        }
        if !self.changed.contains(&i) {
            self.changed.push(i);
        }
    }
    /// The laser is at `x` on a slider's track.
    pub fn slide_to(&mut self, i: usize, track: Rect, x: f32) {
        let at = (x - track.0 as f32 - 24.) / (track.2 - 48) as f32;
        self.set_value(i, OPTIONS[i].kind.at(at));
    }

    /// Whether the page shown is one of the settings.
    pub(super) fn settings(&self) -> bool {
        self.view.tab().is_some()
            || matches!(
                self.view,
                View::Wifi
                    | View::Blue
                    | View::Performance
                    | View::Connect
                    | View::Power
                    | View::SteamSettings(_)
                    | View::VrSettings
                    | View::VrSection(_)
            )
    }
    fn sections(&mut self, p: &Pen) {
        let list = Rect(MAIN_X, TOPBAR_H, SIDE_END - MAIN_X, SURFACE - TOPBAR_H);
        p.block(list, LIST);
        let pages = pages();
        let mut y = 0;
        let places: Vec<(i32, Option<(&str, View, Icon)>)> = pages
            .into_iter()
            .map(|page| {
                let at = y;
                y += if page.is_some() { LIST_LINE } else { DIVIDER };
                (at, page)
            })
            .collect();
        self.side.max = (y - list.3).max(0) as f32;
        // A page opened from elsewhere is brought into sight in the list.
        if self.side_view != Some(self.view) {
            self.side_view = Some(self.view);
            if let Some(&(at, _)) = places
                .iter()
                .find(|v| v.1.is_some_and(|p| p.1 == self.view))
            {
                let first = at + LIST_LINE - list.3;
                let lowest = places
                    .iter()
                    .find(|(y, _)| *y >= first)
                    .map_or(first, |v| v.0) as f32;
                let target = self
                    .side
                    .target
                    .max(lowest)
                    .min(at as f32)
                    .clamp(0.0, self.side.max);
                (self.side.target, self.side.pos) = (target, target);
            }
        }
        self.side.target = self.side.target.clamp(0.0, self.side.max);
        self.side.pos = self.side.pos.clamp(0.0, self.side.max);
        let scroll = self.side.pos.round() as i32;
        let previous = self
            .sound_scope
            .replace(crate::sound::Sound::PagedSettingsNavigation);
        self.with_clip(p, list, |this| {
            for (at, page) in places {
                let y = list.1 + at - scroll;
                if y + LIST_LINE <= list.1 || y >= list.bottom() {
                    continue;
                }
                let Some((name, view, icon)) = page else {
                    p.shade(Rect(MAIN_X + 20, y + 6, list.2 - 40, 1), 0xffffff, 0.1, 0);
                    continue;
                };
                let r = Rect(MAIN_X, y, list.2, LIST_LINE);
                let on = this.zone(r, Go(view));
                let here = this.view == view
                    || (view == View::VrSettings && matches!(this.view, View::VrSection(_)));
                if here {
                    p.hgrad(r, 0x245c86, LIST, 0);
                    p.block(Rect(r.0, r.1, 2, r.3), BLUE);
                } else if on {
                    p.shade(r, 0xffffff, 0.1, 0);
                }
                let ink = if here || on { 0xffffff } else { 0xb8bcbf };
                p.icon_sized(r.0 + 30, r.1 + LIST_LINE / 2, 16, icon, ink, LIST);
                p.put(
                    Rect(r.0 + 52, r.1, r.2 - 58, r.3),
                    12,
                    ink,
                    here,
                    Align::Left,
                    name,
                );
            }
        });
        self.sound_scope = previous;
        // the list scrolls with the laser over it: its bar says how far
        if self.side.max > 0. {
            p.scrollbar(
                Rect(SIDE_END - 4, list.1 + 4, 2, list.3 - 8),
                self.side.pos,
                self.side.max,
            );
        }
    }
    pub(super) fn settings_page(&mut self, p: &Pen) {
        p.block(
            Rect(SIDE_END, TOPBAR_H, W as i32 - SIDE_END, SURFACE - TOPBAR_H),
            PAGE,
        );
        if !matches!(self.view, View::VrSettings | View::VrSection(_)) {
            self.sections(p);
        }
        if self.view.tab().is_none()
            && self.join.is_none()
            && !matches!(self.view, View::VrSettings | View::VrSection(_))
        {
            p.title(Rect(X, TOP, WIDE, 24), 16, 0xffffff, page_name(self.view));
        }
        match self.view {
            View::SteamSettings(page) => {
                self.steams_own(p, page);
            }
            View::Wifi | View::Blue => self.networks(p),
            View::Performance => self.performance(p),
            View::Connect => self.paired_pcs(p),
            View::Power => self.power(p),
            View::VrSettings | View::VrSection(_) => self.vr_page(p),
            view => {
                let tab = view.tab().unwrap_or_default();
                self.options_page(p, tab);
                if let Some(i) = self.sheet {
                    self.sheet_popup(p, i);
                }
            }
        }
        if self.steam_sheet.is_some() {
            self.steam_sheet_popup(p);
        }
    }

    // The system page begins with Steam's controls, followed by the headset's own settings.
    // Keep About vertical so a sixth value cannot run past the right side of the overlay.
    fn paired_pcs(&mut self, p: &Pen) {
        let count = self.rows.first().map_or("…", |r| r.title.as_str());
        p.title(
            Rect(X, 82, WIDE - 140, 36),
            15,
            LIGHT,
            &format!("Active SSH connections   {count}"),
        );
        self.button(
            p,
            Rect(X + WIDE - 114, 82, 114, 36),
            Look::Plain,
            None,
            "Refresh",
            RefreshPage,
        );
        p.title(
            Rect(X, 126, WIDE, 30),
            13,
            DIM,
            "PAIRED PCS    •    Match the key ID in Orbit Connect on Windows",
        );
        let clip = Rect(X, 160, WIDE, SURFACE - 170);
        let scroll =
            self.set_scroll_max((self.rows.len().saturating_sub(1) as i32 * ROW - clip.3) as f32);
        self.with_clip(p, clip, |this| {
            for i in 1..this.rows.len() {
                let y = clip.1 + (i as i32 - 1) * ROW - scroll;
                if y + ROW <= clip.1 || y >= clip.bottom() {
                    continue;
                }
                p.title(Rect(X, y, WIDE - 130, ROW), 16, LIGHT, &this.rows[i].key);
                this.button(
                    p,
                    Rect(X + WIDE - 114, y + 12, 114, 40),
                    Look::Danger,
                    None,
                    "Revoke",
                    Revoke(i),
                );
            }
        });
    }

    fn system_intro(&mut self, p: &Pen, y: i32, clock: usize) {
        const H: i32 = 46;
        let head = |dy, name| {
            p.title(Rect(X, y + dy - 29, WIDE, 26), 12, LIGHT, name);
        };
        let card = |dy, name| {
            p.round(Rect(X, y + dy, WIDE, H), RAISED, 2);
            p.medium(Rect(X + 10, y + dy, 416, H), 12, LIGHT, name);
            Rect(RIGHT - 232, y + dy + 7, 220, H - 14)
        };
        let language = card(0, "Select preferred language");
        if let Some(raw) = steam_settings::get(&self.rows, "_language") {
            let name = steam_settings::option_label("_language", &self.rows, Some(raw));
            let cmd = SteamSheet(
                "_language",
                "Steam language",
                steam_settings::Kind::Str.code(),
            );
            let hot = self.zone(language, cmd);
            let (back, ink) = if hot { (FOCUS, INK) } else { (CONTROL, LIGHT) };
            p.round(language, back, 2);
            p.medium(
                Rect(language.0 + 12, language.1, 172, language.3),
                13,
                ink,
                &name,
            );
            p.icon_sized(
                language.right() - 20,
                language.1 + 16,
                14,
                Icon::Down,
                ink,
                back,
            );
        } else {
            p.put(language, 12, SUB, false, Align::Right, "Steam unavailable");
        }
        head(84, "Updates");
        let check = card(84, "Software Updates");
        if steam_settings::get(&self.rows, "@check") == Some("1") {
            self.button(
                p,
                check,
                Look::Plain,
                None,
                "Check For Updates",
                SteamPut("_check_updates", "1", 0),
            );
        } else {
            p.put(check, 12, SUB, false, Align::Right, "Unavailable");
        }
        head(168, "Beta Participation");
        let channel = card(168, "Steam Client Update Channel");
        let text = steam_settings::get(&self.rows, "@channel").unwrap_or("Unavailable");
        p.put(channel, 13, BODY, false, Align::Right, text);

        head(252, "System Settings");
        let cy = y + 252;
        p.round(Rect(X, cy, WIDE, H), RAISED, 2);
        p.medium(Rect(X + 10, cy + 6, 420, 18), 12, LIGHT, "24-hour clock");
        p.label(
            Rect(X + 10, cy + 24, 420, 15),
            10,
            SUB,
            "Always display timestamps in 24-hour format",
        );
        let next = if self.clock24 { 0. } else { 1. };
        self.toggle(
            p,
            Rect(RIGHT - 50, cy + 13, 38, 20),
            Set(clock, next),
            self.clock24,
        );
        head(336, "About");
        for (i, (key, value)) in self.about.iter().enumerate() {
            let top = y + 336 + i as i32 * 38;
            p.round(Rect(X, top, WIDE, 34), RAISED, 2);
            p.medium(Rect(X + 10, top, 210, 34), 12, LIGHT, key);
            p.put(
                Rect(X + 230, top, WIDE - 242, 34),
                13,
                BODY,
                false,
                Align::Right,
                if value.is_empty() { "—" } else { value },
            );
        }
    }

    fn options_page(&mut self, p: &Pen, tab: Tab) {
        let text = if self.resetting {
            "Press again to reset"
        } else {
            "Reset this page"
        };
        self.actions(p, &[(Icon::Refresh, text, Defaults)]);
        let clock = options::index(Store::Own(Own::Clock24)).filter(|_| tab == Tab::System);
        let steam = tab == Tab::Display && self.steam;
        let top = HEAD
            + if clock.is_some() {
                336 + 38 * self.about.len() as i32
            } else {
                0
            };
        let page = match tab {
            Tab::Sound => 101,
            Tab::Input => 102,
            Tab::Stream => 104,
            _ => 0,
        };
        let mut height = top + 10 + if steam { GROUP + PITCH } else { 0 };
        let places: Vec<(usize, i32)> = options::of(tab)
            .filter(|i| Some(*i) != clock)
            .map(|i| {
                if !OPTIONS[i].group.is_empty() {
                    height += GROUP;
                }
                height += PITCH;
                (
                    i,
                    height - PITCH - 10 - if steam { GROUP + PITCH } else { 0 },
                )
            })
            .collect();
        let below = height;
        height += steam_settings::extra_height(page, &self.rows);
        let area = Rect(X, TOP, WIDE, SURFACE - TOP);
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        let page_title = page_name(self.view);
        self.with_clip(p, Rect(X - 4, TOP - 4, WIDE + 8, area.3 + 4), |this| {
            let y0 = TOP - scroll;
            p.title(Rect(X, y0, WIDE, 24), 16, 0xffffff, page_title);
            if let Some(i) = clock {
                this.system_intro(p, y0 + HEAD, i);
            }
            for (i, at) in places {
                let y = y0 + at;
                if y < SURFACE && y + ROW > TOP - GROUP {
                    if !OPTIONS[i].group.is_empty() {
                        p.title(Rect(X, y - 30, WIDE, 26), 12, LIGHT, OPTIONS[i].group);
                    }
                    this.option(p, i, y);
                }
            }
            if page != 0 {
                this.steams_extra(p, page, y0 + below - 10, TOP - 4, SURFACE);
            }
            if steam {
                let y = y0 + below - 10 - PITCH;
                p.title(Rect(X, y - 30, WIDE, 26), 12, LIGHT, "Steam");
                this.setting(
                    p,
                    y,
                    "Steam's dashboard",
                    "Steam's own pages. They use more memory",
                );
                this.button(
                    p,
                    Rect(RIGHT - 156, y + 10, 142, 34),
                    Look::Plain,
                    Some(Icon::Steam),
                    "Open",
                    Steam,
                );
            }
        });
        p.scrollbar(
            Rect(RIGHT + 5, TOP, 4, area.3 - 12),
            self.scroll,
            self.scroll_max,
        );
    }
    /// A setting's card: the name and, under it, what it does.
    pub(super) fn setting(&self, p: &Pen, y: i32, name: &str, what: &str) {
        p.round(Rect(X, y, WIDE, ROW), RAISED, 2);
        p.medium(Rect(X + 12, y + 12, 340, 20), 13, 0xffffff, name);
        p.label(Rect(X + 12, y + 36, 340, 16), 11, 0xb8bcbf, what);
    }
    fn option(&mut self, p: &Pen, i: usize, y: i32) {
        let o = &OPTIONS[i];
        self.setting(p, y, o.name, o.what);
        let right = RIGHT - 12;
        let Some(v) = self.value(i) else {
            let text = if self.reading { "…" } else { "Not available" };
            p.put(
                Rect(right - 200, y, 200, ROW),
                13,
                DIM,
                true,
                Align::Right,
                text,
            );
            return;
        };
        match o.kind {
            Kind::Switch => {
                if matches!(o.tab, Tab::Room | Tab::Input | Tab::Theater) {
                    // SteamVR segmented Off | On switch (Screenshot_11.png)
                    self.switch(
                        p,
                        Rect(right - 250, y + 16, 250, 32),
                        Set(i, 0.),
                        Set(i, 1.),
                        v > 0.5,
                    );
                } else {
                    // SteamOS pill toggle (Screenshot_10.png)
                    let next = if v > 0.5 { 0. } else { 1. };
                    self.toggle(p, Rect(right - 38, y + 22, 38, 20), Set(i, next), v > 0.5);
                }
            }
            Kind::Slide(..) => self.slider(p, i, Rect(right - SLIDER, y + 9, SLIDER, 36), v),
            Kind::Pick(list) => {
                let now = o.kind.chosen(v);
                let wide: i32 = list.iter().map(|c| p.width(13, true, c.0) + 26).sum();
                if wide <= SIDE {
                    let list: Vec<_> = list.iter().map(|c| (c.0, Set(i, c.1))).collect();
                    return self.pills(p, right, y, &list, now);
                }
                let r = Rect(right - 250, y + 12, 250, 40);
                let on = self.zone(r, Sheet(i));
                let (back, ink) = if on { (FOCUS, INK) } else { (CONTROL, LIGHT) };
                p.round(r, back, 2);
                let shift = if self.swatch(p, o.store, now, r.0 + 12, r.1 + 12) {
                    44
                } else {
                    0
                };
                p.label(
                    Rect(r.0 + 16 + shift, r.1, 196 - shift, r.3),
                    13,
                    ink,
                    list[now].0,
                );
                p.icon(r.right() - 22, r.1 + 20, Icon::Down, ink, back);
            }
        }
    }
    /// The colours of a choice of colours; false for any other.
    fn swatch(&self, p: &Pen, store: Store, i: usize, x: i32, y: i32) -> bool {
        let (a, b) = match store {
            Store::Vr(_, "auroraPalette", _) => AURORAS[i],
            Store::BoundaryColor => {
                let c = COLORS[i].1;
                let c = (c[0] << 16 | c[1] << 8 | c[2]) as u32;
                (c, c)
            }
            _ => return false,
        };
        p.round(Rect(x, y, 36, 16), b, 5);
        p.clip(Rect(x, y, 18, 16), || p.round(Rect(x, y, 36, 16), a, 5));
        true
    }
    fn pills(&mut self, p: &Pen, right: i32, y: i32, list: &[(&str, Command)], now: usize) {
        let w: i32 = list.iter().map(|v| p.width(13, true, v.0) + 26).sum();
        p.round(Rect(right - w - 2, y + 10, w + 4, 34), BG, 17);
        self.choices(p, right - w, y + 12, 30, list, now);
    }
    /// Steam's slider (measured 2026-12-14): a 6 px track, white at 15 %, blue up to a 24 px white knob. The value
    /// stands before it. Pressed anywhere on the track, the knob follows the laser until it is let go.
    pub(super) fn slider(&mut self, p: &Pen, i: usize, r: Rect, v: f32) {
        let held = self.drag.is_some_and(|d| d.0 == i);
        let on = self.zone(r, Slide(i)) || held;
        let (kind, y) = (OPTIONS[i].kind, r.1 + r.3 / 2);
        let x = r.0 + 24 + (kind.place(v) * (r.2 - 48) as f32).round() as i32;
        let (from, long) = (r.0 + 12, r.2 - 24);
        p.shade(Rect(from, y - 3, long, 6), 0xffffff, 0.15, 3);
        p.round(Rect(from, y - 3, x - from, 6), BLUE, 3);
        p.circle(x, y, if on { 14 } else { 12 }, 0xffffff);
        p.put(
            Rect(r.0 - 72, y - 10, 68, 20),
            13,
            0xb8bcbf,
            false,
            Align::Right,
            &kind.text(v),
        );
    }
    /// A menu's choices, over the page.
    fn sheet_popup(&mut self, p: &Pen, i: usize) {
        let o = &OPTIONS[i];
        let Kind::Pick(list) = o.kind else { return };
        let now = self.value(i).map(|v| o.kind.chosen(v));
        let list: Vec<_> = list
            .iter()
            .map(|(name, v)| (name.to_string(), Set(i, *v)))
            .collect();
        self.picker(p, o.name, &list, now, CloseSheet, |this, n, x, y| {
            this.swatch(p, o.store, n, x, y)
        });
    }
    fn networks(&mut self, p: &Pen) {
        if let Some(join) = self.join.clone() {
            return self.password(p, &join);
        }
        let wifi = self.view == View::Wifi;
        let icon = if wifi { Icon::Wifi } else { Icon::Bluetooth };
        self.actions(
            p,
            &[(
                Icon::Refresh,
                if wifi {
                    "Scan again"
                } else {
                    "Look for devices"
                },
                RefreshPage,
            )],
        );
        let area = Rect(X, TOP + HEAD, WIDE, SURFACE - TOP - HEAD);
        if self.rows.is_empty() {
            let text = if wifi {
                "No Wi-Fi network found"
            } else {
                "No device yet: look for one ready to pair"
            };
            return self.empty(p, area, icon, text);
        }
        let rows = self.rows.clone();
        // the web copy's Internet page: "Active Networks", the networks, then its Advanced Settings rows
        let more = if wifi { 4 } else { 0 };
        let lead = usize::from(wifi);
        self.list(
            p,
            area,
            if wifi { 70 } else { 64 },
            rows.len() + lead + more,
            |this, i, y| {
                if wifi && i == 0 {
                    return p.medium(Rect(X, y + 12, WIDE, 36), 15, 0xdcdedf, "Active Networks");
                }
                if wifi && i >= rows.len() + lead {
                    if let Some(item) = steam_settings::extra_item(103, i - rows.len() - lead) {
                        this.steam_row(p, 103, item, y);
                    }
                    return;
                }
                let row = &rows[i - lead];
                let known = !row.saved.is_empty();
                let r = Rect(X, y, if known { WIDE - 108 } else { WIDE }, 56);
                let on = this.zone(r, RowAction(i - lead));
                let (back, ink, sub) = if on {
                    (FOCUS, INK, 0x46525f)
                } else {
                    (PANEL, LIGHT, SUB)
                };
                p.round(r, back, 2);
                if !on {
                    p.outline(r, BORDER, 2, 1);
                }
                let mark = if row.active { GREEN } else { sub };
                p.icon(r.0 + 32, r.1 + 28, icon, mark, back);
                p.title(Rect(r.0 + 62, r.1, r.2 - 360, r.3), 16, ink, &row.title);
                let text = match (on, row.active, wifi) {
                    (true, true, false) => "Disconnect".into(),
                    (true, true, true) => "Connected".into(),
                    (true, false, false) if !known => "Pair".into(),
                    (true, ..) => "Connect".into(),
                    (_, true, true) => format!("Connected  ·  {}", row.detail),
                    (_, _, true) if known => format!("Known  ·  {}", row.detail),
                    _ => row.detail.clone(),
                };
                p.put(
                    Rect(r.right() - 290, r.1, 270, r.3),
                    14,
                    if on { ink } else { mark },
                    on,
                    Align::Right,
                    &text,
                );
                if known {
                    this.button(
                        p,
                        Rect(X + WIDE - 100, y + 8, 100, 40),
                        Look::Plain,
                        None,
                        "Forget",
                        Forget(i - lead),
                    );
                }
            },
        );
    }
    fn password(&mut self, p: &Pen, join: &Join) {
        self.set_scroll_max(0.0);
        p.title(
            Rect(X, TOP, WIDE, 30),
            17,
            LIGHT,
            &format!("Password of {}", join.ssid),
        );
        let field = Rect(X, 100, WIDE - 120, 46);
        p.round(field, RAISED, 8);
        let text = if join.shown {
            join.secret.0.clone()
        } else {
            "•".repeat(join.secret.0.chars().count())
        };
        // the end of a long one stays in sight
        let room = field.2 - 44;
        let mut from = 0;
        while p.width(18, false, &text[from..]) > room {
            from += text[from..].chars().next().map_or(1, char::len_utf8);
        }
        let w = p.width(18, false, &text[from..]);
        p.label(
            Rect(field.0 + 18, field.1, room + 20, field.3),
            18,
            LIGHT,
            &text[from..],
        );
        p.block(Rect(field.0 + 20 + w, field.1 + 12, 2, 22), BLUE);
        let eye = if join.shown { "Hide" } else { "Show" };
        self.button(
            p,
            Rect(RIGHT - 110, 100, 110, 46),
            Look::Plain,
            None,
            eye,
            ShowSecret,
        );

        let rows = match (self.symbols, self.shift) {
            (true, _) => ["1234567890", "$%^()+=[]{", "}\\|;:'\",<\u{8}", ">~`_#."],
            (_, true) => [
                "1234567890",
                "QWERTYUIOP",
                "ASDFGHJKL\u{8}",
                "\u{e}ZXCVBNM._",
            ],
            _ => [
                "1234567890",
                "qwertyuiop",
                "asdfghjkl\u{8}",
                "\u{e}zxcvbnm._",
            ],
        };
        for (line, chars) in rows.into_iter().enumerate() {
            for (col, ch) in chars.chars().enumerate() {
                self.key(
                    p,
                    Rect(X + col as i32 * 66, 162 + line as i32 * 58, 60, 50),
                    ch,
                );
            }
        }
        let y = 394;
        self.key(p, Rect(X, y, 60, 50), SYMBOLS);
        for (i, ch) in "-@!?&*/".chars().enumerate() {
            self.key(p, Rect(X + 66 + i as i32 * 66, y, 60, 50), ch);
        }
        self.key(p, Rect(X + 528, y, 126, 50), ' ');
        self.button(p, Rect(X, 462, 200, 50), Look::Plain, None, "Cancel", Back);
        let r = Rect(X + 214, 462, 440, 50);
        if crate::tasks::fits(&join.secret.0) {
            self.button(p, r, Look::Primary, Some(Icon::Wifi), "Connect", JoinNow);
        } else {
            p.round(r, PANEL, 8);
            p.put(r, 14, DIM, false, Align::Center, "At least 8 characters");
        }
    }
    /// Keep the display budget separate from SteamVR's measured GPU times.
    fn performance(&mut self, p: &Pen) {
        self.set_scroll_max(0.);
        let s = &self.stats;
        let d = &s.detail;
        let hands = if s.hands == "hands" {
            "Hands"
        } else {
            "Controllers"
        };
        let room = if s.room {
            "Room view on"
        } else {
            "Room view off"
        };
        let link = if s.link { "Steam Link VR" } else { "Local" };
        p.put(
            Rect(X + 150, TOP, WIDE - 150, 24),
            12,
            SUB,
            false,
            Align::Right,
            &format!("{link}    ·    {room}    ·    {hands}"),
        );

        let frame = Rect(X, 78, WIDE, 138);
        p.hgrad(frame, 0x203338, 0x1d262e, 3);
        let hz = d.hz.filter(|v| *v > 0.);
        let fps = d
            .fps
            .map_or_else(|| reading(&s.fps), |f| format!("{f:.0} fps"));
        p.medium(Rect(X + 16, 90, 190, 20), 13, LIGHT, "Frame rate");
        p.title(Rect(X + 16, 110, 190, 38), 28, 0x94e8ad, &fps);
        if let Some(hz) = hz {
            p.label(
                Rect(X + 16, 156, 194, 20),
                12,
                LIGHT,
                &format!("{hz:.0} Hz display"),
            );
            p.label(
                Rect(X + 16, 176, 194, 20),
                12,
                SUB,
                &format!("{:.2} ms frame budget", 1000. / hz),
            );
        }
        let g = Rect(X + 212, 96, WIDE - 228, 76);
        let top = (hz.unwrap_or(72.) * 1.15).max(80.);
        p.graph(g, &self.perf.fps, top, 0x75d997);
        if let Some(hz) = hz {
            let y = g.bottom() - (hz / top * g.3 as f32).round() as i32;
            p.shade(Rect(g.0, y, g.2, 1), 0x94e8ad, 0.35, 0);
        }
        let values = &self.perf.fps;
        if values.len() > 1 {
            let avg = values.iter().sum::<f32>() / values.len() as f32;
            let low = values.iter().copied().fold(f32::MAX, f32::min);
            p.label(
                Rect(g.0, 182, 290, 20),
                12,
                SUB,
                &format!("Average {avg:.1} fps    ·    Low {low:.1} fps"),
            );
        } else {
            p.put(g, 12, SUB, false, Align::Center, "Collecting frame data…");
        }
        p.put(
            Rect(g.right() - 132, 182, 132, 20),
            12,
            SUB,
            false,
            Align::Right,
            "Last 2 minutes",
        );

        let cpu = d
            .cpu_mhz
            .map(|(a, b)| format!("{:.2} / {:.2} GHz", a as f32 / 1000., b as f32 / 1000.));
        let gpu = d.gpu_mhz.map(|mhz| match d.gpu_max_mhz {
            Some(max) => format!("{mhz} / {max} MHz"),
            None => format!("{mhz} MHz"),
        });
        let memory = d.ram_free.zip(d.ram_total).map(|(free, total)| {
            format!(
                "{:.1} / {:.1} GiB",
                total.saturating_sub(free) as f32 / 1024.,
                total as f32 / 1024.
            )
        });
        let cards = [
            (
                "Processor",
                d.cpu,
                s.cpu.as_str(),
                cpu,
                &self.perf.cpu,
                0x47bfff,
            ),
            (
                "Graphics",
                d.gpu,
                s.gpu.as_str(),
                gpu,
                &self.perf.gpu,
                0xa69aff,
            ),
            (
                "Memory used",
                d.ram_used,
                "",
                memory,
                &self.perf.ram,
                0x46d4d2,
            ),
        ];
        for (i, (title, percent, fallback, note, samples, colour)) in cards.into_iter().enumerate()
        {
            let x = X + (WIDE + 8) * i as i32 / 3;
            let w = X + (WIDE + 8) * (i as i32 + 1) / 3 - 8 - x;
            let value = percent.map_or_else(|| reading(fallback), |v| format!("{v:.0}%"));
            p.round(Rect(x, 224, w, 154), RAISED, 3);
            p.medium(Rect(x + 14, 234, w - 28, 20), 13, LIGHT, title);
            p.title(Rect(x + 14, 254, 76, 30), 21, colour, &value);
            if let Some(note) = note {
                p.put(
                    Rect(x + 88, 258, w - 102, 24),
                    11,
                    SUB,
                    false,
                    Align::Right,
                    &note,
                );
            }
            p.graph(Rect(x + 14, 292, w - 28, 48), samples, 100., colour);
            let foot = if samples.len() < 2 {
                "Collecting…".into()
            } else {
                avg_peak(samples, "%")
            };
            p.label(Rect(x + 14, 348, w - 28, 20), 11, SUB, &foot);
        }

        let wifi = match (d.wifi_dbm, d.wifi_mbps) {
            (Some(dbm), Some(mbps)) => format!("{dbm} dBm · {mbps} Mbit/s"),
            (Some(dbm), None) => format!("{dbm} dBm"),
            _ if s.wifi == "up" => "Connected".into(),
            _ => "Off".into(),
        };
        let cells = [
            (
                "GPU time · app",
                d.gpu_app_ms.map(|ms| format!("{ms:.2} ms")),
            ),
            (
                "GPU time · compositor",
                d.gpu_cmp_ms.map(|ms| format!("{ms:.2} ms")),
            ),
            ("Reprojected", d.reproj.map(|v| format!("{v:.1}%"))),
            ("Dropped frames", d.drops.map(|n| n.to_string())),
            ("Temperature", d.soc_c.map(|v| format!("{v:.0} °C"))),
            (
                "Battery temperature",
                d.battery_c.map(|v| format!("{v:.0} °C")),
            ),
            ("Power draw", d.watts.map(|v| format!("{:.1} W", v.abs()))),
            (
                "Tracking",
                (!s.tracking.is_empty()).then(|| s.tracking.clone()),
            ),
            ("Available memory", d.ram_free.map(|v| format!("{v} MiB"))),
            ("Swap used", d.swap_used.map(|v| format!("{v} MiB"))),
            ("Wi-Fi", Some(wifi)),
            ("Band", d.wifi_ghz.map(|v| format!("{v:.1} GHz"))),
        ];
        p.round(Rect(X, 386, WIDE, 146), RAISED, 3);
        for (i, (name, value)) in cells.iter().enumerate() {
            let col = WIDE / 4;
            let (x, y) = (X + 14 + (i as i32 % 4) * col, 391 + (i as i32 / 4) * 46);
            p.label(Rect(x, y, col - 18, 18), 11, SUB, name);
            p.medium(
                Rect(x, y + 17, col - 18, 21),
                13,
                LIGHT,
                value.as_deref().unwrap_or("—"),
            );
        }
    }
    fn power(&mut self, p: &Pen) {
        self.set_scroll_max(0.0);
        let own = self.stats.battery.trim_end_matches('%').parse::<i32>().ok();
        let top = TOP + HEAD;
        let col = (WIDE - 16) / 3;
        p.round(Rect(X, top, WIDE, 128), RAISED, 2);
        for (i, (name, level)) in [
            ("Headset", own),
            ("Left controller", self.ctrl_bat[0].map(i32::from)),
            ("Right controller", self.ctrl_bat[1].map(i32::from)),
        ]
        .into_iter()
        .enumerate()
        {
            let x = X + 16 + i as i32 * col;
            let w = col - 16;
            p.label(Rect(x, top + 12, w, 20), 13, SUB, name);
            let text = level.map_or("Off".into(), |v| format!("{v}%"));
            p.title(
                Rect(x, top + 34, w, 34),
                24,
                if level.is_some() { LIGHT } else { DIM },
                &text,
            );
            p.round(Rect(x, top + 76, w, 8), 0x2f3b48, 4);
            if let Some(v) = level {
                p.round(
                    Rect(x, top + 76, (w * v.clamp(0, 100) / 100).max(8), 8),
                    if v <= 20 { RED } else { GREEN },
                    4,
                );
            }
        }
        p.label(
            Rect(X + 16, top + 94, 400, 22),
            13,
            SUB,
            &self.stats.charging,
        );
        for (i, (action, name, again, what)) in [
            (
                Action::Sleep,
                "Sleep",
                "Press again to sleep",
                "Until you press the power button",
            ),
            (
                Action::Restart,
                "Restart",
                "Press again to restart",
                "Turns the headset off and on again",
            ),
            (
                Action::Shutdown,
                "Shut down",
                "Press again to shut down",
                "Turns the headset off",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = top + 142 + i as i32 * PITCH;
            self.setting(p, y, name, what);
            let sure = self.confirm == Some(action);
            let (look, text) = if sure {
                (Look::Danger, again)
            } else {
                (Look::Plain, name)
            };
            let w = if sure { 230 } else { 150 };
            self.button(
                p,
                Rect(RIGHT - 12 - w, y + 12, w, 40),
                look,
                None,
                text,
                Run(action),
            );
        }
    }
}

/// "Avg 34%   ·   Peak 48%" over a graph's readings, empty until there are at least two.
fn avg_peak(values: &[f32], unit: &str) -> String {
    if values.len() < 2 {
        return String::new();
    }
    let avg = values.iter().sum::<f32>() / values.len() as f32;
    let peak = values.iter().copied().fold(f32::MIN, f32::max);
    format!("Avg {avg:.0}{unit}   ·   Peak {peak:.0}{unit}")
}

fn reading(s: &str) -> String {
    if s.is_empty() { "—".into() } else { s.into() }
}
