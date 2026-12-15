//! What surrounds the pages: the rail, the header, the dock, the menu and the messages.
use super::*;
use crate::device::Action;
use kit::Look;

const RAIL: u32 = 0x171d25;
const DOCK: u32 = 0x171d25;
const TOPBAR: u32 = 0x0b1016;

const RAIL_ITEMS: [(&str, View, Icon); 9] = [
    ("Home", View::Home, Icon::Home),
    ("Library", View::Library, Icon::Library),
    ("Store", View::Store, Icon::Store),
    ("Friends & Chat", View::Friends, Icon::Friends),
    ("Media", View::Shots, Icon::Media),
    ("Downloads", View::Downloads, Icon::Downloads),
    ("Steam Settings", View::Controls, Icon::Settings),
    ("VR & My PC", View::Link, Icon::Headset),
    ("Power", View::Power, Icon::Power),
];

impl View {
    #[allow(dead_code)]
    fn title(self) -> &'static str {
        match self {
            View::Home => "Recent games",
            View::Library | View::Game(_) => "Library",
            View::Search => "Search",
            View::Controls
            | View::Options(_)
            | View::Wifi
            | View::Blue
            | View::Performance
            | View::Power => "Settings",
            View::Store => "Store",
            View::Friends => "Friends",
            View::Downloads => "Downloads",
            View::News | View::Article(_) => "News",
            View::Notifications => "Notifications",
            View::Shots | View::Shot(_) => "Media",
            View::Pc | View::Link => "My PC",
        }
    }
}
impl Panel {
    pub(super) fn live(&self) -> bool {
        self.stream_active || self.stats.link
    }
    pub(super) fn stream_name(&self) -> String {
        if self.active_stream_name.is_empty() { "PC Desktop".into() } else { self.active_stream_name.clone() }
    }
    /// The rail's entry a page belongs to.
    fn section(&self) -> View {
        match self.view {
            View::Game(_) | View::Search => View::Library,
            View::News | View::Article(_) => View::Home,
            View::Shot(_) => View::Shots,
            View::Options(_) | View::Wifi | View::Blue | View::Performance => View::Controls,
            View::Pc => View::Link,
            view => view,
        }
    }
    pub(super) fn rail(&mut self, p: &Pen) {
        // Floating detached SteamOS VR navigation rail on the left (sharp 2 px corners, 1 px border).
        let row_h = 44;
        let gap = 10; // separator gap above Power
        let rail_h = RAIL_ITEMS.len() as i32 * row_h + gap + 8;
        let box_r = Rect(RAIL_X, RAIL_Y, RAIL_W, rail_h);
        p.round(box_r, RAIL, 2);
        p.outline(box_r, BORDER, 2, 1);

        let now = self.section();
        for (i, (name, view, icon)) in RAIL_ITEMS.into_iter().enumerate() {
            let extra = if i == RAIL_ITEMS.len() - 1 { gap } else { 0 };
            if i == RAIL_ITEMS.len() - 1 {
                let div_y = RAIL_Y + 4 + i as i32 * row_h + 4;
                p.block(Rect(RAIL_X + 2, div_y, RAIL_W - 4, 1), 0x1c3a5e);
            }
            let r = Rect(RAIL_X + 1, RAIL_Y + 4 + i as i32 * row_h + extra, RAIL_W - 2, row_h);
            let on = self.zone(r, Go(view));
            let here = now == view;
            let (back, ink) = match (on, here) {
                (true, _) => (0x48505e, LIGHT),
                (_, true) => (0x232a35, LIGHT),
                _ => (RAIL, if view == View::Power { DIM } else { 0xb8bcbf }),
            };
            if on || here {
                p.block(r, back);
            }
            if here {
                p.block(Rect(RAIL_X, r.1 + 7, 3, row_h - 14), BLUE);
            }
            p.icon(r.0 + r.2 / 2, r.1 + r.3 / 2, icon, ink, back);
            if on {
                self.hint = Some((Rect(RAIL_X + RAIL_W + 6, r.1, 0, r.3), name));
            }
        }
    }
    pub(super) fn header(&mut self, p: &Pen) {
        // SteamOS top bar: "← Back  |  🔍 Search for games or profiles..." across the top of the main surface.
        p.block(Rect(MAIN_X + 1, 1, MAIN_W - 2, TOPBAR_H - 1), TOPBAR);
        p.block(Rect(MAIN_X + 1, TOPBAR_H, MAIN_W - 2, 1), 0x1a212b);

        // Back button (always shown like SteamOS's top bar)
        let back_r = Rect(MAIN_X + 8, 5, 74, 28);
        let back_on = self.zone(back_r, Back);
        if back_on {
            p.round(back_r, 0x262e3a, 3);
        }
        let back_ink = if back_on { LIGHT } else { 0xc6ccd4 };
        p.icon(back_r.0 + 16, back_r.1 + 14, Icon::Back, back_ink, if back_on { 0x262e3a } else { TOPBAR });
        p.label(Rect(back_r.0 + 30, back_r.1, 42, 28), 13, back_ink, "Back");

        // Thin vertical separator
        p.block(Rect(MAIN_X + 88, 9, 1, 20), 0x252d38);

        // Inline Search prompt (hidden only on Search page itself, which draws the active input in the same spot)
        if self.view != View::Search {
            let sr = Rect(MAIN_X + 98, 5, 340, 28);
            let sr_on = self.zone(sr, Go(View::Search));
            let sback = if sr_on { 0x262e3a } else { TOPBAR };
            if sr_on {
                p.round(sr, sback, 3);
            }
            let sink = if sr_on { LIGHT } else { SUB };
            p.icon(sr.0 + 16, sr.1 + 14, Icon::Search, sink, sback);
            p.label(Rect(sr.0 + 34, sr.1, sr.2 - 40, 28), 13, sink, "Search for games or profiles...");
        }

        // Far-right Close button (compact, blends into top bar)
        let close_r = Rect(RIGHT - 28, 5, 28, 28);
        let close_on = self.zone(close_r, Close);
        let cback = if close_on { FOCUS } else { TOPBAR };
        if close_on {
            p.round(close_r, cback, 3);
        }
        p.icon(close_r.0 + 14, close_r.1 + 14, Icon::Close, if close_on { INK } else { SUB }, cback);

        // Small user avatar beside Close if present
        if let Some(path) = self.avatar.clone() {
            let me = Rect(RIGHT - 62, 7, 24, 24);
            let on = self.zone(me, Go(View::Friends));
            let art = self.covers.file(&path, me.2, me.3);
            self.picture(p, me, &art);
            if on {
                self.ring(p, me);
            }
        }
    }
    /// The page's own buttons, in the top bar, from the right.
    pub(super) fn actions(&mut self, p: &Pen, list: &[(Icon, &str, Command)]) {
        let mut right = RIGHT - if self.avatar.is_some() { 70 } else { 36 };
        let steam = self.steam;
        for &(icon, text, cmd) in list.iter().filter(|v| v.2 != Steam || steam) {
            let w = p.width(12, true, text) + 46;
            right -= w;
            self.button(p, Rect(right, 5, w, 28), Look::Plain, Some(icon), text, cmd);
            right -= 6;
        }
    }
    /// The dock; `alone` is the bar shown over a running game, where names have no room above their icon.
    pub(super) fn dock(&mut self, p: &Pen, alone: bool) {
        let bar = Rect(DOCK_X, DOCK_Y, BAR_W as i32, BAR_H as i32);
        p.round(bar, DOCK, 4);
        p.outline(Rect(bar.0 + 1, bar.1 + 1, bar.2 - 2, bar.3 - 2), BORDER, 4, 1);
        let (now, view) = (self.section(), self.view);
        let wifi = if self.stats.wifi == "up" { LIGHT } else { DIM };
        let mut name = None;
        for (x, w, icon, label, cmd, here, ink) in [
            (122, 42, Icon::Menu, "Menu", Menu, self.menu, LIGHT),
            (176, 36, Icon::Minus, "Quieter", Run(Action::Volume(false)), false, SUB),
            (212, 36, Icon::Sound, "Mute", Run(Action::Mute), false, LIGHT),
            (248, 36, Icon::Plus, "Louder", Run(Action::Volume(true)), false, SUB),
            (467, 52, Icon::Home, "Home", Go(View::Home), now == View::Home, LIGHT),
            (525, 52, Icon::Headset, "VR & My PC", Go(View::Link), now == View::Link, LIGHT),
            (583, 52, Icon::Steam, "Steam", Steam, false, LIGHT),
            (694, 38, Icon::Bell, "Notifications", Go(View::Notifications), view == View::Notifications, LIGHT),
            (734, 38, Icon::Wifi, "Wi-Fi", Go(View::Wifi), view == View::Wifi, wifi),
        ] {
            if cmd == Steam && !self.steam {
                continue;
            }
            let r = Rect(x, DOCK_Y + 5, w, 40);
            let on = self.zone(r, cmd);
            let back = match (on, here) {
                (true, _) => FOCUS,
                (_, true) => 0x2d3440,
                _ => DOCK,
            };
            if on || here {
                p.round(r, back, 4);
            }
            p.icon(r.0 + w / 2, r.1 + 20, icon, if on { INK } else { ink }, back);
            if on {
                name = Some((r, label));
            }
        }
        if self.live() {
            p.circle(568, DOCK_Y + 13, 4, GREEN);
        }
        if self.notices.iter().any(|n| n.active) {
            p.circle(722, DOCK_Y + 13, 4, BLUE);
        }
        // Batteries: left controller, right controller, headset
        let r = Rect(776, DOCK_Y + 5, 98, 40);
        if self.zone(r, Go(View::Power)) {
            p.round(r, 0x2d3440, 4);
            name = Some((r, "Batteries and power"));
        }
        let own = self.stats.battery.trim_end_matches('%').parse::<u8>().ok();
        for (i, (letter, level)) in
            [("L", self.ctrl_bat[0]), ("R", self.ctrl_bat[1]), ("H", own)].into_iter().enumerate()
        {
            let x = 785 + i as i32 * 29;
            let ink = if level.is_some() { LIGHT } else { DIM };
            p.put(Rect(x, DOCK_Y + 9, 22, 14), 11, ink, true, Align::Center, letter);
            p.round(Rect(x, DOCK_Y + 28, 22, 9), 0x2d3440, 2);
            if let Some(v) = level {
                let fill = (v.min(100) as i32 * 18 / 100).max(3);
                p.round(Rect(x + 2, DOCK_Y + 30, fill, 5), if v <= 20 { RED } else { GREEN }, 1);
            }
        }
        let r = Rect(878, DOCK_Y + 5, 86, 40);
        let on = self.zone(r, Glance);
        if on || self.glance {
            p.round(r, if on { FOCUS } else { 0x2d3440 }, 4);
        }
        if on {
            name = Some((r, "Quick settings"));
        }
        let clock = if self.clock.is_empty() { "—:—" } else { &self.clock };
        p.put(r, 15, if on { INK } else { LIGHT }, true, Align::Center, clock);

        // Between the sound and the centre: what is streaming; in the bar alone, the messages and names too
        let r = Rect(296, DOCK_Y + 7, 158, 36);
        let text = if self.status.is_empty() { name.map_or("", |n| n.1) } else { self.status };
        if alone && !text.is_empty() {
            p.label(r, 12, SUB, text);
        } else if self.stream_active && !self.vr_stream_active {
            let on = self.zone(r, TheaterFocus);
            let (back, ink) = if on { (FOCUS, INK) } else { (0x1d3524, LIGHT) };
            p.round(r, back, 4);
            p.circle(r.0 + 14, r.1 + 18, 4, GREEN);
            p.title(Rect(r.0 + 26, r.1, r.2 - 34, r.3), 12, ink, &self.stream_name());
            if on {
                name = Some((r, "Back to the PC's screen"));
            }
        }
        if !alone && name.is_some() {
            self.hint = name;
        }
    }
    /// The name of the icon pointed at, beside it; or what the last action did, at the bottom of the page.
    pub(super) fn messages(&mut self, p: &Pen) {
        if let Some((r, text)) = self.hint.take() {
            let w = p.width(14, true, text) + 24;
            let b = if r.2 == 0 {
                Rect(r.0, r.1 + r.3 / 2 - 16, w, 32)
            } else {
                Rect(r.0 + r.2 / 2 - w / 2, DOCK_Y - 36, w, 32)
            };
            p.round(b, FOCUS, 8);
            p.put(b, 14, INK, true, Align::Center, text);
        } else if !self.status.is_empty() && !self.status.starts_with("Loading") {
            let w = p.width(14, true, self.status) + 40;
            let b = Rect(68 + (956 - w) / 2, SURFACE - 50, w, 36);
            p.round(b, 0x3a4757, 18);
            p.put(b, 14, LIGHT, true, Align::Center, self.status);
        }
    }
    pub(super) fn menu_popup(&mut self, p: &Pen) {
        // Expanded SteamOS floating left navigation sidebar (matches Screenshot_6 / 8 / 9 / 10).
        self.targets.clear();
        self.hint = None;
        p.shade(Rect(MAIN_X, 0, MAIN_W, SURFACE), 0x05080c, 0.55, 2);
        let row_h = 44;
        let gap = 10;
        let box_h = RAIL_ITEMS.len() as i32 * row_h + gap + 8;
        let box_r = Rect(RAIL_X, RAIL_Y, 212, box_h);
        p.round(box_r, RAIL, 2);
        p.outline(box_r, BORDER, 2, 1);
        let now = self.section();
        for (i, (name, view, icon)) in RAIL_ITEMS.into_iter().enumerate() {
            let extra = if i == RAIL_ITEMS.len() - 1 { gap } else { 0 };
            if i == RAIL_ITEMS.len() - 1 {
                let div_y = RAIL_Y + 4 + i as i32 * row_h + 4;
                p.block(Rect(RAIL_X + 2, div_y, box_r.2 - 4, 1), 0x1c3a5e);
            }
            let r = Rect(RAIL_X + 1, RAIL_Y + 4 + i as i32 * row_h + extra, box_r.2 - 2, row_h);
            let on = self.zone(r, Go(view));
            let here = now == view;
            let (back, ink) = match (on, here) {
                (true, _) => (0x48505e, LIGHT),
                (_, true) => (0x232a35, LIGHT),
                _ => (RAIL, if view == View::Power { DIM } else { 0xb8bcbf }),
            };
            if on || here {
                p.block(r, back);
            }
            if here {
                p.block(Rect(RAIL_X, r.1 + 7, 3, row_h - 14), BLUE);
            }
            p.icon(r.0 + 24, r.1 + 22, icon, ink, back);
            p.put(Rect(r.0 + 50, r.1, box_r.2 - 60, r.3), 15, ink, here || on, Align::Left, name);
        }
        self.push_target(Rect(0, 0, W as i32, H as i32), MenuDismiss);
    }
    /// The quick settings, over the page: what is changed often, one tap away from anywhere.
    pub(super) fn glance_popup(&mut self, p: &Pen) {
        use crate::options::{BRIGHTNESS, Store, VOLUME, index};
        self.targets.clear();
        self.hint = None;
        p.shade(Rect(MAIN_X, 0, MAIN_W, SURFACE), 0x05080c, 0.58, 2);
        let r = Rect(608, 92, 400, 430);
        p.round(r, 0x181e26, 2);
        p.outline(r, 0x2d3540, 2, 1);
        p.title(Rect(r.0 + 20, r.1 + 12, 240, 36), 17, LIGHT, "Quick settings");
        self.knob(p, Rect(r.right() - 52, r.1 + 12, 36, 36), Icon::Close, CloseGlance);
        for (n, (icon, store)) in [(Icon::Sound, VOLUME), (Icon::Sun, BRIGHTNESS)].into_iter().enumerate() {
            let y = r.1 + 60 + n as i32 * 54;
            let row_r = Rect(r.0 + 16, y, r.2 - 32, 46);
            p.round(row_r, PANEL, 2);
            p.outline(row_r, BORDER, 2, 1);
            p.icon(r.0 + 40, y + 23, icon, SUB, PANEL);
            let Some(i) = index(store) else { continue };
            match self.value(i) {
                Some(v) => self.slider(p, i, Rect(r.0 + 68, y + 5, r.2 - 100, 36), v),
                None => {
                    p.put(Rect(r.0 + 68, y, r.2 - 100, 46), 14, DIM, true, Align::Center, "…");
                }
            }
        }
        let (room, hands) = (self.stats.room, self.stats.hands == "hands");
        let wifi = if self.stats.wifi == "up" { "Connected" } else { "Off" };
        let set = |store, v: bool| index(store).map(|i| Set(i, v as u8 as f32));
        let sleep = if self.confirm == Some(Action::Sleep) { "Press again" } else { "Now" };
        let input = if hands { "Hands" } else { "Controllers" };
        let tiles = [
            (Icon::Wifi, "Wi-Fi", wifi, Some(Go(View::Wifi)), self.stats.wifi == "up"),
            (Icon::Bluetooth, "Bluetooth", "Devices", Some(Go(View::Blue)), false),
            (Icon::Headset, "Room view", if room { "On" } else { "Off" }, set(Store::Room, !room), room),
            (Icon::Pointer, "Input", input, set(Store::Hands, !hands), hands),
            (Icon::Screen, "This panel", "Bring it here", Some(ResetPanel), false),
            (Icon::Power, "Sleep", sleep, Some(Run(Action::Sleep)), false),
        ];
        for (n, (icon, name, text, cmd, lit)) in tiles.into_iter().enumerate() {
            let n = n as i32;
            let c = Rect(r.0 + 16 + n % 2 * 188, r.1 + 172 + n / 2 * 64, 180, 56);
            let on = cmd.is_some_and(|cmd| self.zone(c, cmd));
            let (back, ink, sub) = match (on, lit) {
                (true, _) => (FOCUS, INK, 0x46525f),
                (_, true) => (BLUE, LIGHT, 0xd6ecff),
                _ => (RAISED, LIGHT, SUB),
            };
            p.round(c, back, 3);
            p.icon(c.0 + 26, c.1 + 28, icon, ink, back);
            p.title(Rect(c.0 + 50, c.1 + 8, 126, 20), 14, ink, name);
            p.label(Rect(c.0 + 50, c.1 + 29, 126, 18), 12, sub, text);
        }
        let y = r.bottom() - 62;
        self.button(p, Rect(r.0 + 16, y, 180, 46), Look::Plain, Some(Icon::Settings), "All settings", Go(View::Controls));
        self.button(p, Rect(r.0 + 204, y, 180, 46), Look::Plain, Some(Icon::Chart), "Performance", Go(View::Performance));
        // nothing beside it is pressed, a press there closes it
        self.push_target(r, Glance);
        self.push_target(Rect(0, 0, W as i32, H as i32), CloseGlance);
    }
    pub(super) fn warning_page(&mut self, p: &Pen) {
        p.round(Rect(MAIN_X, 0, MAIN_W, SURFACE), BG, 2);
        let Rect(x, y, w, h) = Rect(242, 118, 560, 290);
        p.round(Rect(x, y, w, h), 0x181e26, 2);
        p.outline(Rect(x, y, w, h), 0x2d3540, 2, 1);
        p.icon(x + 42, y + 48, Icon::Steam, BLUE, 0x181e26);
        p.title(Rect(x + 70, y + 30, 460, 36), 21, LIGHT, "Open Steam's own dashboard?");
        let text = "It uses much more memory than this one, and may slow down the headset or make VR stutter.";
        p.wrap(Rect(x + 32, y + 86, 496, 80), 15, 0xc6ccd4, 24, 3, text);
        p.label(Rect(x + 32, y + 158, 496, 24), 13, DIM, "You stay here if you don't answer in 15 seconds.");
        self.button(p, Rect(x + 32, y + 206, 240, 46), Look::Primary, None, "Stay here", Cancel);
        self.button(p, Rect(x + 288, y + 206, 240, 46), Look::Plain, Some(Icon::Steam), "Open Steam", AcceptSteam);
    }
}
