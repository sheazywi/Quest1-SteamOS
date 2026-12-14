//! What surrounds the pages: the rail, the header, the dock, the menu and the messages.
use super::*;
use crate::{art::Art, device::Action};
use kit::Look;

const RAIL: u32 = 0x0b1017;
const DOCK: u32 = 0x18202a;

impl View {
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
        // the panel's left edge, in a darker tone
        p.clip(Rect(0, 0, 68, SURFACE), || p.round(Rect(0, 0, W as i32, SURFACE), RAIL, 18));
        let me = Rect(15, 12, 38, 38);
        let on = self.zone(me, Go(View::Friends));
        let art = match &self.avatar {
            Some(path) => self.covers.file(path, me.2, me.3),
            None => Art::Missing,
        };
        if !self.picture(p, me, &art) {
            p.round(me, 0x294666, 6);
            p.icon(me.0 + 20, me.1 + 19, Icon::Friends, 0xaad2ff, 0x294666);
        }
        if on {
            self.ring(p, me);
            self.hint = Some((Rect(70, me.1, 0, me.3), "Friends"));
        }
        let now = self.section();
        for (i, (name, view, icon)) in [
            ("Home", View::Home, Icon::Home),
            ("Library", View::Library, Icon::Library),
            ("My PC", View::Link, Icon::Screen),
            ("Store", View::Store, Icon::Store),
            ("Friends", View::Friends, Icon::Friends),
            ("Media", View::Shots, Icon::Media),
            ("Downloads", View::Downloads, Icon::Downloads),
            ("Settings", View::Controls, Icon::Settings),
            ("Power", View::Power, Icon::Power),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(10, 62 + i as i32 * 51, 48, 46);
            let on = self.zone(r, Go(view));
            let here = now == view;
            let (back, ink) = match (on, here) {
                (true, _) => (FOCUS, INK),
                (_, true) => (0x26313e, LIGHT),
                _ => (RAIL, SUB),
            };
            if on || here {
                p.round(r, back, 10);
            }
            if here {
                p.round(Rect(2, r.1 + 12, 4, 22), BLUE, 2);
            }
            p.icon(r.0 + 24, r.1 + 23, icon, ink, back);
            if on {
                self.hint = Some((Rect(70, r.1, 0, r.3), name));
            }
        }
    }
    pub(super) fn header(&mut self, p: &Pen) {
        let mut x = LEFT;
        if self.view != View::Home {
            self.knob(p, Rect(x, 11, 36, 36), Icon::Back, Back);
            x += 48;
        }
        p.title(Rect(x, 11, 260, 36), 22, LIGHT, self.view.title());
        self.knob(p, Rect(RIGHT - 36, 11, 36, 36), Icon::Close, Close);
        if self.view == View::Home {
            let r = Rect(720, 11, 242, 36);
            let on = self.zone(r, Go(View::Search));
            let (back, ink) = if on { (FOCUS, INK) } else { (RAISED, SUB) };
            p.round(r, back, 18);
            p.icon(r.0 + 22, r.1 + 18, Icon::Search, ink, back);
            p.label(Rect(r.0 + 42, r.1, r.2 - 54, r.3), 14, ink, "Search your games");
        } else if self.view != View::Search {
            self.knob(p, Rect(RIGHT - 80, 11, 36, 36), Icon::Search, Go(View::Search));
        }
    }
    /// The page's own buttons, in the header, from the right.
    pub(super) fn actions(&mut self, p: &Pen, list: &[(Icon, &str, Command)]) {
        let mut right = RIGHT - 90;
        let steam = self.steam;
        for &(icon, text, cmd) in list.iter().filter(|v| v.2 != Steam || steam) {
            let w = p.width(14, true, text) + 54;
            right -= w;
            self.button(p, Rect(right, 11, w, 36), Look::Plain, Some(icon), text, cmd);
            right -= 8;
        }
    }
    /// The dock; `alone` is the bar shown over a running game, where names have no room above their icon.
    pub(super) fn dock(&mut self, p: &Pen, alone: bool) {
        p.round(Rect(DOCK_X, DOCK_Y, BAR_W as i32, BAR_H as i32), DOCK, 16);
        let (now, view) = (self.section(), self.view);
        let wifi = if self.stats.wifi == "up" { LIGHT } else { DIM };
        let mut name = None;
        for (x, w, icon, label, cmd, here, ink) in [
            (122, 46, Icon::Menu, "Menu", Menu, self.menu, LIGHT),
            (180, 40, Icon::Minus, "Quieter", Run(Action::Volume(false)), false, SUB),
            (220, 40, Icon::Sound, "Mute", Run(Action::Mute), false, LIGHT),
            (260, 40, Icon::Plus, "Louder", Run(Action::Volume(true)), false, SUB),
            (467, 56, Icon::Home, "Home", Go(View::Home), now == View::Home, LIGHT),
            (531, 56, Icon::Screen, "My PC", Go(View::Link), now == View::Link, LIGHT),
            (595, 56, Icon::Steam, "Steam", Steam, false, LIGHT),
            (690, 40, Icon::Bell, "Notifications", Go(View::Notifications), view == View::Notifications, LIGHT),
            (732, 40, Icon::Wifi, "Wi-Fi", Go(View::Wifi), view == View::Wifi, wifi),
        ] {
            if cmd == Steam && !self.steam {
                continue;
            }
            let r = Rect(x, DOCK_Y + 6, w, 44);
            let on = self.zone(r, cmd);
            let back = match (on, here) {
                (true, _) => FOCUS,
                (_, true) => 0x33404f,
                _ => DOCK,
            };
            if on || here {
                p.round(r, back, 10);
            }
            p.icon(r.0 + w / 2, r.1 + 22, icon, if on { INK } else { ink }, back);
            if on {
                name = Some((r, label));
            }
        }
        if self.live() {
            p.circle(576, DOCK_Y + 15, 5, GREEN);
        }
        if self.notices.iter().any(|n| n.active) {
            p.circle(720, DOCK_Y + 16, 5, BLUE);
        }
        // Batteries: left controller, right controller, headset
        let r = Rect(776, DOCK_Y + 6, 98, 44);
        if self.zone(r, Go(View::Power)) {
            p.round(r, 0x33404f, 10);
            name = Some((r, "Batteries and power"));
        }
        let own = self.stats.battery.trim_end_matches('%').parse::<u8>().ok();
        for (i, (letter, level)) in
            [("L", self.ctrl_bat[0]), ("R", self.ctrl_bat[1]), ("H", own)].into_iter().enumerate()
        {
            let x = 785 + i as i32 * 29;
            let ink = if level.is_some() { LIGHT } else { DIM };
            p.put(Rect(x, DOCK_Y + 11, 22, 16), 12, ink, true, Align::Center, letter);
            p.round(Rect(x, DOCK_Y + 31, 22, 10), 0x384453, 3);
            if let Some(v) = level {
                let fill = (v.min(100) as i32 * 18 / 100).max(3);
                p.round(Rect(x + 2, DOCK_Y + 33, fill, 6), if v <= 20 { RED } else { GREEN }, 2);
            }
        }
        let r = Rect(878, DOCK_Y + 6, 86, 44);
        let on = self.zone(r, Glance);
        if on || self.glance {
            p.round(r, if on { FOCUS } else { 0x33404f }, 10);
        }
        if on {
            name = Some((r, "Quick settings"));
        }
        let clock = if self.clock.is_empty() { "—:—" } else { &self.clock };
        p.put(r, 16, if on { INK } else { LIGHT }, true, Align::Center, clock);

        // Between the sound and the centre: what is streaming; in the bar alone, the messages and names too
        let r = Rect(310, DOCK_Y + 8, 148, 40);
        let text = if self.status.is_empty() { name.map_or("", |n| n.1) } else { self.status };
        if alone && !text.is_empty() {
            p.label(r, 13, SUB, text);
        } else if self.stream_active && !self.vr_stream_active {
            let on = self.zone(r, TheaterFocus);
            let (back, ink) = if on { (FOCUS, INK) } else { (0x1d3524, LIGHT) };
            p.round(r, back, 10);
            p.circle(r.0 + 14, r.1 + 20, 4, GREEN);
            p.title(Rect(r.0 + 26, r.1, r.2 - 34, r.3), 13, ink, &self.stream_name());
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
        self.targets.clear();
        self.hint = None;
        p.shade(Rect(0, 0, W as i32, SURFACE), 0x05080c, 0.62, 18);
        p.round(Rect(0, 0, 300, SURFACE), 0x141b24, 18);
        for (i, (name, view, icon)) in [
            ("Home", View::Home, Icon::Home),
            ("Library", View::Library, Icon::Library),
            ("My PC", View::Link, Icon::Screen),
            ("Store", View::Store, Icon::Store),
            ("Friends", View::Friends, Icon::Friends),
            ("News", View::News, Icon::News),
            ("Media", View::Shots, Icon::Media),
            ("Downloads", View::Downloads, Icon::Downloads),
            ("Settings", View::Controls, Icon::Settings),
            ("Power", View::Power, Icon::Power),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(14, 16 + i as i32 * 50, 272, 46);
            let on = self.zone(r, Go(view));
            let here = self.view == view || (view != View::Home && self.section() == view);
            let (back, ink) = match (on, here) {
                (true, _) => (FOCUS, INK),
                (_, true) => (0x2b3745, LIGHT),
                _ => (0x141b24, 0xc6d0db),
            };
            if on || here {
                p.round(r, back, 10);
            }
            p.icon(r.0 + 28, r.1 + 23, icon, ink, back);
            p.title(Rect(r.0 + 58, r.1, 200, r.3), 17, ink, name);
        }
        self.push_target(Rect(0, 0, W as i32, H as i32), MenuDismiss);
    }
    /// The quick settings, over the page: what is changed often, one tap away from anywhere.
    pub(super) fn glance_popup(&mut self, p: &Pen) {
        use crate::options::{BRIGHTNESS, Store, VOLUME, index};
        self.targets.clear();
        self.hint = None;
        p.shade(Rect(0, 0, W as i32, SURFACE), 0x05080c, 0.5, 18);
        let r = Rect(608, 92, 400, 430);
        p.round(r, 0x18202a, 16);
        p.title(Rect(r.0 + 20, r.1 + 12, 240, 36), 18, LIGHT, "Quick settings");
        self.knob(p, Rect(r.right() - 52, r.1 + 12, 36, 36), Icon::Close, CloseGlance);
        for (n, (icon, store)) in [(Icon::Sound, VOLUME), (Icon::Sun, BRIGHTNESS)].into_iter().enumerate() {
            let y = r.1 + 60 + n as i32 * 54;
            p.round(Rect(r.0 + 16, y, r.2 - 32, 46), PANEL, 10);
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
            p.round(c, back, 10);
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
        p.round(Rect(0, 0, W as i32, SURFACE), BG, 18);
        let Rect(x, y, w, h) = Rect(202, 104, 620, 320);
        p.round(Rect(x, y, w, h), PANEL, 16);
        p.icon(x + 48, y + 56, Icon::Steam, BLUE, PANEL);
        p.title(Rect(x + 80, y + 36, 510, 40), 24, LIGHT, "Open Steam's own dashboard?");
        let text = "It uses much more memory than this one, and may slow down the headset or make VR stutter.";
        p.wrap(Rect(x + 36, y + 96, 548, 90), 17, SUB, 28, 3, text);
        p.label(Rect(x + 36, y + 172, 548, 28), 14, DIM, "You stay here if you don't answer in 15 seconds.");
        self.button(p, Rect(x + 36, y + 228, 264, 56), Look::Primary, None, "Stay here", Cancel);
        self.button(p, Rect(x + 320, y + 228, 264, 56), Look::Plain, Some(Icon::Steam), "Open Steam", AcceptSteam);
    }
}
