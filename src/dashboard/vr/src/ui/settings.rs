//! The settings: the pages on the left, the page's settings on the right, each with its control at the end of its
//! line: a switch, choices, a menu or a slider, as in SteamVR's own settings. The table is in options.rs.
use super::*;
use crate::device::Action;
use crate::options::{self, AURORAS, COLORS, Kind, OPTIONS, Own, Store, Tab};
use kit::Look;

const X: i32 = 300;
const WIDE: i32 = RIGHT - X;
const TOP: i32 = 62;
const ROW: i32 = 60;
const PITCH: i32 = 66;
const GROUP: i32 = 34;
const SLIDER: i32 = 300;
/// The widest row of choices shown side by side; more of them open as a menu.
const SIDE: i32 = 330;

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

    fn sections(&mut self, p: &Pen) {
        for (i, (name, view, icon)) in [
            ("Display", View::Controls, Icon::Sun),
            ("Room", View::Options(Tab::Room), Icon::Headset),
            ("Controls", View::Options(Tab::Input), Icon::Pointer),
            ("Sound", View::Options(Tab::Sound), Icon::Sound),
            ("Panel and screen", View::Options(Tab::Theater), Icon::Screen),
            ("PC streaming", View::Options(Tab::Stream), Icon::Play),
            ("Internet", View::Wifi, Icon::Wifi),
            ("Bluetooth", View::Blue, Icon::Bluetooth),
            ("Performance", View::Performance, Icon::Chart),
            ("System", View::Options(Tab::System), Icon::Settings),
            ("Power", View::Power, Icon::Power),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(LEFT, TOP + i as i32 * 42, 196, 40);
            let on = self.zone(r, Go(view));
            let here = self.view == view;
            let (back, ink) = match (on, here) {
                (true, _) => (FOCUS, INK),
                (_, true) => (BLUE, LIGHT),
                _ => (BG, SUB),
            };
            if on || here {
                p.round(r, back, 8);
            }
            p.icon(r.0 + 22, r.1 + 20, icon, ink, back);
            p.title(Rect(r.0 + 44, r.1, 148, r.3), 14, ink, name);
        }
    }
    pub(super) fn settings_page(&mut self, p: &Pen) {
        self.sections(p);
        match self.view {
            View::Wifi | View::Blue => self.networks(p),
            View::Performance => self.performance(p),
            View::Power => self.power(p),
            view => {
                let tab = view.tab().unwrap_or_default();
                self.options_page(p, tab);
                if let Some(i) = self.sheet {
                    self.sheet_popup(p, i);
                }
            }
        }
    }
    fn options_page(&mut self, p: &Pen, tab: Tab) {
        let text = if self.resetting { "Press again to reset" } else { "Reset this page" };
        self.actions(p, &[(Icon::Refresh, text, Defaults)]);
        let about = if tab == Tab::System { self.about.clone() } else { vec![] };
        let steam = tab == Tab::Display && self.steam;
        let top = if about.is_empty() { 0 } else { 92 };
        let mut height = top + 10 + if steam { GROUP + PITCH } else { 0 };
        let places: Vec<(usize, i32)> = options::of(tab)
            .map(|i| {
                if !OPTIONS[i].group.is_empty() {
                    height += GROUP;
                }
                height += PITCH;
                (i, height - PITCH - 10 - if steam { GROUP + PITCH } else { 0 })
            })
            .collect();
        let area = Rect(X, TOP, WIDE, SURFACE - TOP);
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        self.with_clip(p, Rect(X - 4, TOP - 4, WIDE + 8, area.3 + 4), |this| {
            let y0 = TOP - scroll;
            for (i, (name, text)) in about.iter().enumerate() {
                let w = (WIDE - 18) / 4;
                let r = Rect(X + i as i32 * (w + 6), y0, w, 84);
                p.round(r, PANEL, 10);
                p.label(Rect(r.0 + 14, r.1 + 12, w - 20, 22), 13, SUB, name);
                p.title(Rect(r.0 + 14, r.1 + 40, w - 20, 26), 14, LIGHT, if text.is_empty() { "—" } else { text });
            }
            for (i, at) in places {
                let y = y0 + at;
                if y < SURFACE && y + ROW > TOP - GROUP {
                    if !OPTIONS[i].group.is_empty() {
                        p.title(Rect(X + 4, y - GROUP, WIDE, GROUP - 4), 14, SUB, OPTIONS[i].group);
                    }
                    this.option(p, i, y);
                }
            }
            if steam {
                let y = y0 + height - 10 - PITCH;
                p.title(Rect(X + 4, y - GROUP, WIDE, GROUP - 4), 14, SUB, "Steam");
                this.setting(p, y, "Steam's dashboard", "Steam's own pages. They use more memory");
                this.button(p, Rect(RIGHT - 166, y + 11, 150, 38), Look::Plain, Some(Icon::Steam), "Open", Steam);
            }
        });
        p.scrollbar(Rect(RIGHT + 5, TOP, 4, area.3 - 12), self.scroll, self.scroll_max);
    }
    /// A setting's card: its name, what it does, and room on the right for its control.
    fn setting(&self, p: &Pen, y: i32, name: &str, what: &str) {
        p.round(Rect(X, y, WIDE, ROW), PANEL, 10);
        p.title(Rect(X + 18, y + 9, 350, 22), 15, LIGHT, name);
        p.label(Rect(X + 18, y + 32, 350, 18), 12, SUB, what);
    }
    fn option(&mut self, p: &Pen, i: usize, y: i32) {
        let o = &OPTIONS[i];
        self.setting(p, y, o.name, o.what);
        let right = RIGHT - 16;
        let Some(v) = self.value(i) else {
            let text = if self.reading { "…" } else { "Not available" };
            p.put(Rect(right - 200, y, 200, ROW), 14, DIM, true, Align::Right, text);
            return;
        };
        match o.kind {
            Kind::Switch => {
                self.switch(p, Rect(right - 160, y + 10, 160, 40), Set(i, 0.), Set(i, 1.), v > 0.5);
            }
            Kind::Slide(..) => self.slider(p, i, Rect(right - SLIDER, y + 12, SLIDER, 36), v),
            Kind::Pick(list) => {
                let now = o.kind.chosen(v);
                let wide: i32 = list.iter().map(|c| p.width(14, true, c.0) + 28).sum();
                if wide <= SIDE {
                    let list: Vec<_> = list.iter().map(|c| (c.0, Set(i, c.1))).collect();
                    return self.pills(p, right, y, &list, now);
                }
                let r = Rect(right - 220, y + 11, 220, 38);
                let on = self.zone(r, Sheet(i));
                let (back, ink) = if on { (FOCUS, INK) } else { (RAISED, LIGHT) };
                p.round(r, back, 8);
                let shift = if self.swatch(p, o.store, now, r.0 + 14, r.1 + 11) { 46 } else { 0 };
                p.title(Rect(r.0 + 16 + shift, r.1, 160 - shift, r.3), 14, ink, list[now].0);
                p.icon(r.right() - 20, r.1 + 19, Icon::Down, ink, back);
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
        let w: i32 = list.iter().map(|v| p.width(14, true, v.0) + 28).sum();
        p.round(Rect(right - w - 3, y + 9, w + 6, 42), BG, 21);
        self.choices(p, right - w, y + 12, 36, list, now);
    }
    /// The value is in the knob. Pressed anywhere on the track, the knob follows the laser until it is let go.
    pub(super) fn slider(&mut self, p: &Pen, i: usize, r: Rect, v: f32) {
        let held = self.drag.is_some_and(|d| d.0 == i);
        let on = self.zone(r, Slide(i)) || held;
        let (kind, y) = (OPTIONS[i].kind, r.1 + r.3 / 2);
        let x = r.0 + 24 + (kind.place(v) * (r.2 - 48) as f32).round() as i32;
        p.round(Rect(r.0, y - 4, r.2, 8), 0x2f3b48, 4);
        p.round(Rect(r.0, y - 4, x - r.0, 8), BLUE, 4);
        let text = kind.text(v);
        let w = (p.width(13, true, &text) + 20).max(48);
        // the knob stays on the track whatever its text is
        let left = (x - w / 2).clamp(r.0, r.right() - w);
        let knob = Rect(left, y - 15, w, 30);
        p.round(Rect(knob.0 - 3, knob.1 - 3, w + 6, 36), PANEL, 18);
        p.round(knob, if on { FOCUS } else { 0x46566a }, 15);
        p.put(knob, 13, if on { INK } else { LIGHT }, true, Align::Center, &text);
    }
    /// A menu's choices, over the page.
    fn sheet_popup(&mut self, p: &Pen, i: usize) {
        let o = &OPTIONS[i];
        let Kind::Pick(list) = o.kind else { return };
        let now = self.value(i).map(|v| o.kind.chosen(v));
        let list: Vec<_> = list.iter().map(|(name, v)| (name.to_string(), Set(i, *v))).collect();
        self.picker(p, o.name, &list, now, CloseSheet, |this, n, x, y| this.swatch(p, o.store, n, x, y));
    }
    fn networks(&mut self, p: &Pen) {
        if let Some(join) = self.join.clone() {
            return self.password(p, &join);
        }
        let wifi = self.view == View::Wifi;
        let icon = if wifi { Icon::Wifi } else { Icon::Bluetooth };
        self.actions(p, &[(Icon::Refresh, if wifi { "Scan again" } else { "Look for devices" }, RefreshPage)]);
        let area = Rect(X, TOP, WIDE, SURFACE - TOP);
        if self.rows.is_empty() {
            let text = if wifi { "No Wi-Fi network found" } else { "No device yet: look for one ready to pair" };
            return self.empty(p, area, icon, text);
        }
        let rows = self.rows.clone();
        self.list(p, area, 64, rows.len(), |this, i, y| {
            let row = &rows[i];
            let known = !row.saved.is_empty();
            let r = Rect(X, y, if known { WIDE - 108 } else { WIDE }, 56);
            let on = this.zone(r, RowAction(i));
            let (back, ink, sub) = if on { (FOCUS, INK, 0x46525f) } else { (PANEL, LIGHT, SUB) };
            p.round(r, back, 10);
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
            p.put(Rect(r.right() - 290, r.1, 270, r.3), 14, if on { ink } else { mark }, on, Align::Right, &text);
            if known {
                this.button(p, Rect(X + WIDE - 100, y + 8, 100, 40), Look::Plain, None, "Forget", Forget(i));
            }
        });
    }
    fn password(&mut self, p: &Pen, join: &Join) {
        self.set_scroll_max(0.0);
        p.title(Rect(X, TOP, WIDE, 30), 17, LIGHT, &format!("Password of {}", join.ssid));
        let field = Rect(X, 100, WIDE - 120, 46);
        p.round(field, RAISED, 8);
        let text = if join.shown { join.secret.0.clone() } else { "•".repeat(join.secret.0.chars().count()) };
        // the end of a long one stays in sight
        let room = field.2 - 44;
        let mut from = 0;
        while p.width(18, false, &text[from..]) > room {
            from += text[from..].chars().next().map_or(1, char::len_utf8);
        }
        let w = p.width(18, false, &text[from..]);
        p.label(Rect(field.0 + 18, field.1, room + 20, field.3), 18, LIGHT, &text[from..]);
        p.block(Rect(field.0 + 20 + w, field.1 + 12, 2, 22), BLUE);
        let eye = if join.shown { "Hide" } else { "Show" };
        self.button(p, Rect(RIGHT - 110, 100, 110, 46), Look::Plain, None, eye, ShowSecret);

        let rows = match (self.symbols, self.shift) {
            (true, _) => ["1234567890", "$%^()+=[]{", "}\\|;:'\",<\u{8}", ">~`_#."],
            (_, true) => ["1234567890", "QWERTYUIOP", "ASDFGHJKL\u{8}", "\u{e}ZXCVBNM._"],
            _ => ["1234567890", "qwertyuiop", "asdfghjkl\u{8}", "\u{e}zxcvbnm._"],
        };
        for (line, chars) in rows.into_iter().enumerate() {
            for (col, ch) in chars.chars().enumerate() {
                self.key(p, Rect(X + col as i32 * 71, 162 + line as i32 * 58, 64, 50), ch);
            }
        }
        let y = 394;
        self.key(p, Rect(X, y, 64, 50), SYMBOLS);
        for (i, ch) in "-@!?&*/".chars().enumerate() {
            self.key(p, Rect(X + 71 + i as i32 * 71, y, 64, 50), ch);
        }
        self.key(p, Rect(X + 568, y, 135, 50), ' ');
        self.button(p, Rect(X, 462, 200, 50), Look::Plain, None, "Cancel", Back);
        let r = Rect(X + 214, 462, 489, 50);
        if crate::tasks::fits(&join.secret.0) {
            self.button(p, r, Look::Primary, Some(Icon::Wifi), "Connect", JoinNow);
        } else {
            p.round(r, PANEL, 8);
            p.put(r, 14, DIM, false, Align::Center, "At least 8 characters");
        }
    }
    fn performance(&mut self, p: &Pen) {
        self.set_scroll_max(0.0);
        let s = self.stats.clone();
        let hands = if s.hands == "hands" { "Hands" } else { "Controllers" };
        let cards = [
            ("Processor", s.cpu, true),
            ("Graphics", s.gpu, true),
            ("Memory", s.ram, false),
            ("SteamVR draws", s.fps, false),
            ("Display", s.refresh, false),
            ("Tracking", s.tracking, false),
            ("Battery", s.battery, true),
            ("Input", hands.into(), false),
            ("Room view", if s.room { "On" } else { "Off" }.into(), false),
            ("Steam Link VR", if s.link { "Streaming" } else { "Not connected" }.into(), false),
        ];
        for (i, (name, value, bar)) in cards.iter().enumerate() {
            let i = i as i32;
            let r = Rect(X + i % 2 * 360, TOP + i / 2 * 90, 348, 80);
            p.round(r, PANEL, 10);
            p.label(Rect(r.0 + 18, r.1 + 12, 312, 20), 13, SUB, name);
            let value = if value.is_empty() { "—" } else { value };
            p.title(Rect(r.0 + 18, r.1 + 34, 312, 28), 19, LIGHT, value);
            if *bar && let Ok(v) = value.trim_end_matches('%').parse::<i32>() {
                let (x, w) = (r.0 + 110, 220);
                p.round(Rect(x, r.1 + 45, w, 8), 0x2f3b48, 4);
                let high = if *name == "Battery" { v <= 20 } else { v >= 90 };
                p.round(Rect(x, r.1 + 45, (w * v.clamp(0, 100) / 100).max(8), 8), if high { RED } else { BLUE }, 4);
            }
        }
    }
    fn power(&mut self, p: &Pen) {
        self.set_scroll_max(0.0);
        let own = self.stats.battery.trim_end_matches('%').parse::<i32>().ok();
        p.round(Rect(X, TOP, WIDE, 132), PANEL, 10);
        for (i, (name, level)) in [
            ("Headset", own),
            ("Left controller", self.ctrl_bat[0].map(i32::from)),
            ("Right controller", self.ctrl_bat[1].map(i32::from)),
        ]
        .into_iter()
        .enumerate()
        {
            let x = X + 20 + i as i32 * 228;
            p.label(Rect(x, 78, 200, 20), 14, SUB, name);
            let text = level.map_or("Off".into(), |v| format!("{v}%"));
            p.title(Rect(x, 102, 200, 34), 24, if level.is_some() { LIGHT } else { DIM }, &text);
            p.round(Rect(x, 146, 204, 8), 0x2f3b48, 4);
            if let Some(v) = level {
                p.round(Rect(x, 146, (204 * v.clamp(0, 100) / 100).max(8), 8), if v <= 20 { RED } else { GREEN }, 4);
            }
        }
        p.label(Rect(X + 20, 162, 400, 22), 13, SUB, &self.stats.charging.clone());
        for (i, (action, name, again, what)) in [
            (Action::Sleep, "Sleep", "Press again to sleep", "Until you press the power button"),
            (Action::Restart, "Restart", "Press again to restart", "Turns the headset off and on again"),
            (Action::Shutdown, "Shut down", "Press again to shut down", "Turns the headset off"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 206 + i as i32 * PITCH;
            self.setting(p, y, name, what);
            let sure = self.confirm == Some(action);
            let (look, text) = if sure { (Look::Danger, again) } else { (Look::Plain, name) };
            let w = if sure { 230 } else { 150 };
            self.button(p, Rect(RIGHT - 16 - w, y + 11, w, 38), look, None, text, Run(action));
        }
    }
}
