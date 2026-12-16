//! What surrounds the pages: the rail, the header, the dock, the menu and the messages.
use super::*;
use crate::device::Action;
use kit::Look;

const RAIL: u32 = 0x10151b;
const DOCK: u32 = 0x22252c;
const SYSTEM: View = View::Options(crate::options::Tab::System);

/// The screenshots of Steam Link VR's dashboard (2026-12-15): eight entries in one box, Power apart under it.
const RAIL_ITEMS: [(&str, View, Icon); 9] = [
    ("Home", View::Home, Icon::Home),
    ("Library", View::Library, Icon::Library),
    ("Store", View::Store, Icon::Store),
    ("Friends & Chat", View::Friends, Icon::Friends),
    ("Media", View::Shots, Icon::Media),
    ("Downloads", View::Downloads, Icon::Downloads),
    ("Steam Settings", SYSTEM, Icon::Settings),
    ("VR Settings", View::VrSettings, Icon::Headset),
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
            | View::Power
            | View::VrSettings
            | View::VrSection(_)
            | View::SteamSettings(_) => "Settings",
            View::Store | View::StoreItem(_) => "Store",
            View::Friends => "Friends",
            View::Profile => "Profile",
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
            View::StoreItem(_) => View::Store,
            View::Shot(_) => View::Shots,
            View::Controls | View::Options(_) | View::Wifi | View::Blue | View::Performance | View::SteamSettings(_) => SYSTEM,
            View::VrSection(_) => View::VrSettings,
            View::Pc => View::Link,
            view => view,
        }
    }
    pub(super) fn rail(&mut self, p: &Pen) {
        // The first motion hits a square, subsequent events hit the entire row.
        // Both have the same right edge, even while the menu grows out to the left.
        let hovered = self.hover.filter(|r| r.right() == RAIL_X + RAIL_W && r.3 == RAIL_W);
        self.peek = hovered.is_some() || self.menu;
        let extra = if self.peek { crate::GUTTER as i32 } else { 0 };
        let (x, w) = (RAIL_X - extra, RAIL_W + extra);
        let link = self.vr_stream_active;
        let body = Rect(x, RAIL_Y, w, if link { 8 * RAIL_W } else { 9 * RAIL_W });
        if link {
            p.shade(body, RAIL, 0.96, 3);
            p.shade(Rect(x, body.bottom() + RAIL_GAP, w, RAIL_W), RAIL, 0.96, 3);
        } else {
            p.shade(body, 0x181b22, if self.peek { 0.94 } else { 0.76 }, 4);
            p.fade(body, 0x55565b, 0.32, 4);
        }
        let now = self.section();
        for i in 0..9 {
            let (name, view, icon) = if link {
                RAIL_ITEMS[i]
            } else if i == 0 {
                ("Your profile", View::Profile, Icon::Person)
            } else {
                RAIL_ITEMS[i - 1]
            };
            let y = RAIL_Y + i as i32 * RAIL_W + if view == View::Power { RAIL_GAP } else { 0 };
            let row = Rect(x, y, w, RAIL_W);
            let on = self.zone(row, Go(view)) || hovered.is_some_and(|r| r.1 == y);
            let active = now == view;
            let white = !link && active;
            let dim = link && matches!(view, View::Power | View::Store);
            let ink = if white { 0x50545a } else if on { LIGHT } else if active { BODY }
                else if dim { 0x464d57 } else if link { MUTED } else { 0xb6b7bc };
            if white {
                p.block(row, 0xffffff);
            } else if on {
                p.round(row, 0x3d424a, 2);
            }
            if active && link {
                p.round(Rect(x, y + 10, 4, 26), BLUE, 2);
                p.block(Rect(x, y + 10, 2, 26), BLUE);
            }
            let cx = x + if self.peek { 34 } else { RAIL_W / 2 };
            if view == View::Profile {
                self.profile_mark(p, cx, y + RAIL_W / 2, 24, true);
            } else {
                p.icon_sized(cx, y + RAIL_W / 2, 18, icon, ink, RAIL);
            }
            if self.peek {
                let text = if on || active || dim { ink } else { 0xb8bcbf };
                p.put(Rect(x + 56, y, w - 62, RAIL_W), 16, text, active || on, Align::Left, name);
            }
        }
    }

    fn profile_mark(&mut self, p: &Pen, x: i32, y: i32, size: i32, status: bool) {
        let r = Rect(x - size / 2, y - size / 2, size, size);
        let art = self.avatar.as_ref().map(|path| self.covers.file(path, size, size));
        if !art.as_ref().is_some_and(|art| self.picture(p, r, art)) {
            p.round(r, 0x272c35, 1);
            p.icon_sized(x, y, size - 6, Icon::Person, SUB, PANEL);
        }
        if status && self.avatar.is_some() {
            p.block(Rect(r.right(), r.1, 3, r.3), 0x65bfec);
        }
    }
    pub(super) fn header(&mut self, p: &Pen) {
        p.block(Rect(MAIN_X, 0, MAIN_W, TOPBAR_H), TOPBAR);

        if matches!(self.view, View::Store | View::StoreItem(_)) {
            // Steam's browser bar (measured 2026-12-14): four 32 px glyphs from x=88, 40 px apart; no search field.
            p.block(Rect(MAIN_X, 0, MAIN_W, TOPBAR_H), 0x000000);
            let steam = self.steam;
            for (i, (icon, cmd)) in
                [(Icon::Back, Some(Back)), (Icon::Next, None), (Icon::Refresh, Some(RefreshPage)), (Icon::Globe, steam.then_some(Steam))]
                    .into_iter()
                    .enumerate()
            {
                let r = Rect(MAIN_X + 8 + i as i32 * 32, 1, 28, 28);
                let on = cmd.is_some_and(|cmd| self.zone(r, cmd));
                if on {
                    p.round(r, 0x171d25, 2);
                }
                let ink = if on { LIGHT } else if cmd.is_some() { 0x67707b } else { 0x3d4450 };
                p.icon_sized(r.0 + 14, r.1 + 14, 17, icon, ink, if on { 0x171d25 } else { 0x000000 });
            }
            let address = match self.view {
                View::StoreItem(id) => format!("https://store.steampowered.com/app/{id}/"),
                _ => "https://store.steampowered.com/".into(),
            };
            p.label(Rect(256, 0, 600, TOPBAR_H), 14, 0x8b929a, &address);
            return self.close_button(p);
        }
        let back = Rect(MAIN_X, 0, 80, TOPBAR_H);
        let on = self.zone(back, Back);
        if on {
            p.block(back, PANEL);
        }
        let ink = if on { LIGHT } else { SUB };
        p.icon_sized(MAIN_X + 23, TOPBAR_H / 2, 18, Icon::Back, ink, TOPBAR);
        p.medium(Rect(MAIN_X + 38, 0, 42, TOPBAR_H), 12, ink, "Back");
        p.block(Rect(back.right() - 1, 2, 1, TOPBAR_H - 4), BORDER);

        let mut right = W as i32 - 35;
        for (icon, text, cmd) in std::mem::take(&mut self.page_buttons) {
            if cmd == Steam && !self.steam {
                continue;
            }
            let w = p.width(11, true, text) + 36;
            right -= w;
            let r = Rect(right, 3, w, 24);
            let on = self.zone(r, cmd);
            let (base, ink) = if on { (FOCUS, INK) } else { (RAISED, BODY) };
            p.round(r, base, 2);
            p.icon_sized(r.0 + 13, TOPBAR_H / 2, 14, icon, ink, base);
            p.title(Rect(r.0 + 26, 0, w - 31, TOPBAR_H), 11, ink, text);
            right -= 4;
        }
        let field = Rect(back.right(), 0, right - back.right(), TOPBAR_H);
        if self.view == View::Search {
            let field = Rect(field.0, 0, W as i32 - field.0, TOPBAR_H);
            p.block(field, 0xffffff);
            p.icon_sized(field.0 + 17, 15, 14, Icon::Search, MUTED, 0xffffff);
            let (text, ink) = if self.query.is_empty() { ("Search", MUTED) } else { (self.query.as_str(), INK) };
            let w = p.label(Rect(field.0 + 31, 0, field.2 - 66, TOPBAR_H), 13, ink, text);
            if !self.query.is_empty() {
                p.block(Rect(field.0 + 32 + w, 7, 1, 16), INK);
                let clear = Rect(W as i32 - 30, 0, 30, 30);
                let on = self.zone(clear, ClearQuery);
                p.circle(clear.0 + 15, 15, 10, if on { BLUE } else { 0x000000 });
                p.icon_sized(clear.0 + 15, 15, 12, Icon::Close, LIGHT, 0x000000);
            }
        } else {
            let on = self.zone(field, Go(View::Search));
            let ink = if on { LIGHT } else { SUB };
            if on {
                p.block(field, PANEL);
            }
            p.icon_sized(field.0 + 17, 15, 14, Icon::Search, ink, TOPBAR);
            p.ital(Rect(field.0 + 31, 0, field.2 - 39, TOPBAR_H), 12, ink, "Search for games or profiles...");
            self.close_button(p);
        }
    }
    fn close_button(&mut self, p: &Pen) {
        let r = Rect(W as i32 - 32, 0, 32, TOPBAR_H);
        if self.zone(r, Close) {
            p.round(r, FOCUS, 2);
            p.icon_sized(r.0 + 16, 15, 16, Icon::Close, INK, FOCUS);
        }
    }
    /// The page's own buttons, for the top bar to draw.
    pub(super) fn actions(&mut self, _: &Pen, list: &[(Icon, &'static str, Command)]) {
        self.page_buttons.extend_from_slice(list);
    }
    /// The dock; `alone` is the bar shown over a running game, where names have no room above their icon.
    pub(super) fn dock(&mut self, p: &Pen, alone: bool) {
        if self.vr_stream_active && !alone {
            return self.link_dock(p);
        }
        let Rect(x, y, w, h) = LAYOUT.dock;
        let mid = x + w / 2;
        let right = x + w;
        p.shade(LAYOUT.dock, DOCK, 0.90, 4);
        p.fade(LAYOUT.dock, 0x41454b, 0.10, 4);
        let screen = if self.stream_active && !self.vr_stream_active { TheaterFocus } else { Go(View::Link) };
        for (cx, width, icon, label, cmd, active) in [
            (x + 33, 42, Icon::Menu, "Menu", Menu, self.menu),
            (x + 75, 42, Icon::Recenter, "Bring the dashboard here", ResetPanel, false),
            (x + 117, 42, Icon::Sound, "Mute", Run(Action::Mute), false),
            (mid - 28, 56, Icon::Steam, "Home", Go(View::Home), !alone && self.section() != View::Link),
            (mid + 28, 56, Icon::Screen, "VR & My PC", screen, !alone && self.section() == View::Link),
            (right - 252, 40, Icon::Person, "Your profile", Go(View::Profile), false),
            (right - 212, 40, Icon::Bell, "Notifications", Go(View::Notifications), false),
        ] {
            let r = Rect(cx - width / 2, y, width, h);
            let on = self.zone(r, cmd);
            let (base, ink) = if on { (FOCUS, INK) } else if active { (0xdcdee1, 0x24272e) } else { (DOCK, 0xa5a6ae) };
            if on || active {
                p.block(r, base);
            }
            if icon == Icon::Person {
                self.profile_mark(p, cx, y + h / 2, 17, false);
            } else {
                let size = match icon { Icon::Steam => 22, Icon::Screen => 21, Icon::Bell => 16, _ => 18 };
                p.icon_sized(cx, y + h / 2, size, icon, ink, base);
            }
            if icon == Icon::Bell && self.notices.iter().any(|n| n.active) {
                p.circle(cx + 7, y + 16, 3, BLUE);
            }
            if on && !alone {
                self.hint = Some((r, label));
            }
        }
        let devices = Rect(right - 192, y, 65, h);
        if self.zone(devices, Go(View::Power)) {
            p.round(devices, CONTROL, 3);
            self.hint = Some((devices, "Batteries and power"));
        }
        for (i, level) in self.ctrl_bat.into_iter().enumerate() {
            let cx = devices.0 + 18 + i as i32 * 28;
            let ink = if level.is_some() { 0xb4b5bc } else { DIM };
            p.icon_sized(cx, y + 17, 18, if i == 0 { Icon::LeftHand } else { Icon::RightHand }, ink, DOCK);
            p.outline(Rect(cx - 9, y + 27, 17, 10), ink, 1, 1);
            p.block(Rect(cx + 8, y + 30, 2, 4), ink);
            if let Some(v) = level {
                let tone = if v <= 20 { RED } else { 0x92d84c };
                let fill = (i32::from(v.min(100)) * 13 + 50) / 100;
                if fill > 0 {
                    p.block(Rect(cx - 7, y + 29, fill, 6), tone);
                }
            }
        }
        let time = Rect(right - 127, y, 127, h);
        let on = self.zone(time, Glance);
        if on || self.glance {
            p.round(time, CONTROL, 4);
        }
        let clock = if self.clock.is_empty() { "—:—" } else { &self.clock };
        p.put(time, 18, if on { LIGHT } else { 0xc4c5cc }, false, Align::Center, clock);
        if on && !alone {
            self.hint = Some((time, "Quick settings"));
        }
        if alone {
            p.round(Rect(mid - w / 8, y + h + 5, w / 4, 3), MUTED, 2);
        }
    }

    fn link_dock(&mut self, p: &Pen) {
        let Rect(x, y, _, h) = LINK_DOCK;
        for (offset, w) in [(0, 36), (46, 70), (126, 30)] {
            p.shade(Rect(x + offset, y, w, h), 0x191e2a, 0.94, 5);
        }
        for (offset, w, icon, label, cmd) in [
            (0, 36, Icon::Keyboard, "Search", Go(View::Search)),
            (46, 35, Icon::Share, "PC games", Go(View::Pc)),
            (81, 35, Icon::Project, "VR & My PC", Go(View::Link)),
            (126, 30, Icon::Dots, "Quick settings", Glance),
        ] {
            let r = Rect(x + offset, y, w, h);
            let on = self.zone(r, cmd);
            let (base, ink) = if on { (FOCUS, INK) } else { (DOCK, MUTED) };
            if on {
                p.round(r, base, 4);
                self.hint = Some((r, label));
            }
            p.icon_sized(r.0 + w / 2, r.1 + h / 2, 18, icon, ink, base);
        }
    }
    /// The name of the icon pointed at, beside it; or what the last action did, at the bottom of the page.
    pub(super) fn messages(&mut self, p: &Pen) {
        if let Some((r, text)) = self.hint.take() {
            let w = p.width(14, true, text) + 24;
            let b = if r.2 == 0 {
                Rect(r.0, r.1 + r.3 / 2 - 16, w, 32)
            } else {
                Rect((r.0 + r.2 / 2 - w / 2).clamp(MAIN_X + 4, RIGHT - w), SURFACE - 38, w, 32)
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
        // A pinned rail uses the same rows and hit regions as a hover.
        self.targets.retain(|(r, _)| r.right() == RAIL_X + RAIL_W);
        p.shade(LAYOUT.page, 0x05080c, 0.55, CORNER);
        self.push_target(Rect(0, 0, W as i32, H as i32), MenuDismiss);
    }
    pub(super) fn store_notice(&mut self, p: &Pen) {
        // The disconnected menu and dock stay usable during a Steam Link warning.
        self.targets.retain(|(r, _)| r.right() <= MAIN_X || r.1 >= SURFACE);
        p.shade(Rect(MAIN_X, TOPBAR_H, MAIN_W, SURFACE - TOPBAR_H), 0, 0.84, 0);
        let r = Rect(MAIN_X + (MAIN_W - 390) / 2, 198, 390, 146);
        p.round(r, BG, 2);
        p.outline(r, 0x2d343d, 2, 1);
        p.title(Rect(r.0 + 26, r.1 + 15, 340, 24), 16, LIGHT, "Store Not Available");
        p.wrap(Rect(r.0 + 26, r.1 + 45, 315, 36), 12, BODY, 15, 2,
            "Access to the store is unavailable while running through this Steam Link client.");
        self.button(p, Rect(r.0 + 26, r.1 + 94, 338, 30), Look::Plain, None, "OK", DismissStore);
        self.push_target(LAYOUT.page, DismissStore);
    }
    /// The compact dock leaves account and hardware controls in Quick settings.
    fn quick_shortcuts(&mut self, p: &Pen, r: Rect) {
        p.round(r, PANEL, 3);
        let clock = if self.clock.is_empty() { "—:—" } else { &self.clock };
        p.title(Rect(r.0 + 18, r.1 + 10, r.2 - 36, 32), 19, LIGHT, clock);
        let battery = |level: Option<u8>| level.map_or_else(|| "–".to_string(), |v| format!("{v}%"));
        let pads = format!("L  {}     R  {}", battery(self.ctrl_bat[0]), battery(self.ctrl_bat[1]));
        p.label(Rect(r.0 + 18, r.1 + 42, r.2 - 36, 22), 12, SUB, &pads);
        for (i, (icon, text, cmd)) in [
            (Icon::Person, "Your profile", Go(View::Profile)),
            (Icon::Bell, "Notifications", Go(View::Notifications)),
            (Icon::Sound, "Mute", Run(Action::Mute)),
            (Icon::Menu, "Menu", Menu),
            (Icon::Power, "Power", Go(View::Power)),
            (Icon::Steam, "Steam dashboard", Steam),
        ].into_iter().enumerate() {
            if cmd == Steam && !self.steam {
                continue;
            }
            let row = Rect(r.0 + 10, r.1 + 78 + 56 * i as i32, r.2 - 20, 48);
            let on = self.zone(row, cmd);
            let (back, ink) = if on { (FOCUS, INK) } else { (RAISED, BODY) };
            p.round(row, back, 3);
            if cmd == Go(View::Profile) && let Some(path) = self.avatar.clone() {
                let art = self.covers.file(&path, 26, 26);
                self.picture(p, Rect(row.0 + 9, row.1 + 11, 26, 26), &art);
            } else {
                p.icon_sized(row.0 + 22, row.1 + 24, 18, icon, ink, back);
            }
            p.medium(Rect(row.0 + 44, row.1, row.2 - 50, row.3), 13, ink, text);
            if cmd == Go(View::Notifications) && self.notices.iter().any(|n| n.active) {
                p.circle(row.right() - 14, row.1 + 24, 4, BLUE);
            }
        }
    }
    /// The quick settings, over the page: what is changed often, one tap away from anywhere.
    pub(super) fn glance_popup(&mut self, p: &Pen) {
        use crate::options::{BRIGHTNESS, Store, VOLUME, index};
        self.targets.clear();
        self.hint = None;
        p.shade(Rect(MAIN_X, 0, MAIN_W, SURFACE), 0x05080c, 0.58, 2);
        let r = Rect(608, 92, 400, 430);
        self.quick_shortcuts(p, Rect(396, r.1, 204, r.3));
        p.round(r, 0x181e26, 2);
        p.outline(r, BORDER, 2, 1);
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
                Some(v) => self.slider(p, i, Rect(r.0 + 108, y + 5, r.2 - 140, 36), v),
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
        self.button(p, Rect(r.0 + 16, y, 180, 46), Look::Plain, Some(Icon::Settings), "All settings", Go(SYSTEM));
        self.button(p, Rect(r.0 + 204, y, 180, 46), Look::Plain, Some(Icon::Chart), "Performance", Go(View::Performance));
        // nothing beside it is pressed, a press there closes it
        self.push_target(r, Glance);
        self.push_target(Rect(0, 0, W as i32, H as i32), CloseGlance);
    }
    pub(super) fn warning_page(&mut self, p: &Pen) {
        p.round(Rect(MAIN_X, 0, MAIN_W, SURFACE), BG, 2);
        let Rect(x, y, w, h) = Rect(242, 118, 560, 290);
        p.round(Rect(x, y, w, h), 0x181e26, 2);
        p.outline(Rect(x, y, w, h), BORDER, 2, 1);
        p.icon(x + 42, y + 48, Icon::Steam, BLUE, 0x181e26);
        p.title(Rect(x + 70, y + 30, 460, 36), 21, LIGHT, "Open Steam's own dashboard?");
        let text = "It uses much more memory than this one, and may slow down the headset or make VR stutter.";
        p.wrap(Rect(x + 32, y + 86, 496, 80), 15, 0xc6ccd4, 24, 3, text);
        p.label(Rect(x + 32, y + 158, 496, 24), 13, DIM, "You stay here if you don't answer in 15 seconds.");
        self.button(p, Rect(x + 32, y + 206, 240, 46), Look::Primary, None, "Stay here", Cancel);
        self.button(p, Rect(x + 288, y + 206, 240, 46), Look::Plain, Some(Icon::Steam), "Open Steam", AcceptSteam);
    }
}
