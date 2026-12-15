//! What surrounds the pages: the rail, the header, the dock, the menu and the messages.
use super::*;
use crate::device::Action;
use kit::Look;

const RAIL: u32 = 0x171d25;
/// SteamVR's dock is a lighter grey than the page (2026-12-15 pictures)
const DOCK: u32 = 0x262b32;
const TOPBAR: u32 = 0x04070a;

/// The screenshots of Steam Link VR's dashboard (2026-12-15): eight entries in one box, Power apart under it.
const RAIL_ITEMS: [(&str, View, Icon); 9] = [
    ("Home", View::Home, Icon::Home),
    ("Library", View::Library, Icon::Library),
    ("Store", View::Store, Icon::Store),
    ("Friends & Chat", View::Friends, Icon::Friends),
    ("Media", View::Shots, Icon::Media),
    ("Downloads", View::Downloads, Icon::Downloads),
    ("Steam Settings", View::Controls, Icon::Settings),
    ("VR Settings", View::VrSettings, Icon::Headset),
    ("Power", View::Power, Icon::Power),
];
/// the avatar and the eight pages (Power is only in the menu)
/// how far the side menu extends past its icons while it is pointed at
const PEEK_W: i32 = 190;
const RAIL_MAIN: usize = RAIL_ITEMS.len();

impl View {
    #[allow(dead_code)]
    fn title(self) -> &'static str {        match self {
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
            View::Options(_) | View::Wifi | View::Blue | View::Performance | View::SteamSettings(_) => View::Controls,
            View::VrSection(_) => View::VrSettings,
            View::Pc => View::Link,
            view => view,
        }
    }
    pub(super) fn rail(&mut self, p: &Pen) {
        // The side menu, after the 2026-12-15 pictures of SteamVR's dashboard and Pier's ask: small, translucent, stuck
        // to the page's edge, and it extends to the right with the names while it is pointed at. The player's avatar
        // first, then Home, Library, Store, Friends, Media, Downloads, Settings, VR Settings, 54 px each.
        self.peek = self.peek_next;
        self.peek_next = false;
        let cells = RAIL_MAIN as i32;
        let box_r = Rect(RAIL_X, RAIL_Y, RAIL_W, cells * RAIL_W);
        // The extension's zones go first: the first target under the laser wins, and they cover the page's edge.
        let mut places = vec![(Go(View::Profile), "Your profile")];
        places.extend(RAIL_ITEMS.into_iter().take(RAIL_MAIN - 1).map(|(name, view, _)| (Go(view), name)));
        let wide = |i: usize| Rect(RAIL_X, RAIL_Y + i as i32 * RAIL_W, RAIL_W + PEEK_W, RAIL_W);
        if self.peek {
            for (i, (cmd, _)) in places.iter().enumerate() {
                self.push_target(wide(i), *cmd);
            }
        }
        p.shade(box_r, 0x0e141b, 0.6, CORNER);

        let now = self.section();
        let hot = |this: &mut Self, i: usize, cmd: Command| {
            let cell = Rect(RAIL_X, RAIL_Y + i as i32 * RAIL_W, RAIL_W, RAIL_W);
            let on = this.zone(cell, cmd) || (this.peek && this.is_hovered(wide(i)));
            if on {
                this.peek_next = true;
            }
            on
        };
        // The avatar takes the first cell; it opens your profile.
        let cell = Rect(RAIL_X, RAIL_Y, RAIL_W, RAIL_W);
        let on = hot(self, 0, Go(View::Profile));
        if now == View::Profile {
            p.round(cell, 0xffffff, 6);
        }
        if let Some(path) = self.avatar.clone() {
            let me = Rect(cell.0 + 14, cell.1 + 14, 26, 26);
            let art = self.covers.file(&path, me.2, me.3);
            self.picture(p, me, &art);
            if on {
                self.ring(p, me);
            }
        } else {
            // No picture yet: Steam's default avatar is a 26 px #222 square with a light question mark.
            let box_r = Rect(cell.0 + 14, cell.1 + 14, 26, 26);
            p.round(box_r, 0x222222, 2);
            if on {
                p.outline(box_r, FOCUS, 2, 1);
            }
            p.put(Rect(box_r.0, box_r.1, box_r.2, box_r.3), 19, 0xdedede, false, Align::Center, "?");
        }
        for (i, (_, view, icon)) in RAIL_ITEMS.into_iter().take(RAIL_MAIN - 1).enumerate() {
            let cell = Rect(RAIL_X, RAIL_Y + (i as i32 + 1) * RAIL_W, RAIL_W, RAIL_W);
            let on = hot(self, i + 1, Go(view));
            let here = now == view;
            if here {
                p.round(cell, 0xffffff, 6);
            } else if on {
                p.shade(cell, 0xffffff, 0.16, 6);
            }
            let ink = if here { 0x3d4450 } else if on { LIGHT } else { MUTED };
            let back = if here { 0xffffff } else if on { 0x2d323d } else { 0 };
            // Steam scales the whole entry 1.1 when it is the page's own: the cell is 59 px and the glyph 22 px.
            p.icon_sized(cell.0 + 27, cell.1 + 27, if here { 22 } else { 20 }, icon, ink, back);
        }
    }
    /// The side menu extended: the names to the right of the icons, over the page's edge, while it is pointed at.
    pub(super) fn rail_peek(&mut self, p: &Pen) {
        if !self.peek {
            return;
        }
        let rows = RAIL_MAIN as i32;
        let r = Rect(MAIN_X, RAIL_Y, PEEK_W, rows * RAIL_W);
        p.shade(r, 0x0e141b, 0.88, CORNER);
        let now = self.section();
        let names = std::iter::once(("Your profile", View::Profile))
            .chain(RAIL_ITEMS.into_iter().take(RAIL_MAIN - 1).map(|(n, v, _)| (n, v)));
        for (i, (name, view)) in names.enumerate() {
            let wide = Rect(RAIL_X, RAIL_Y + i as i32 * RAIL_W, RAIL_W + PEEK_W, RAIL_W);
            let on = self.is_hovered(wide);
            let row = Rect(MAIN_X, wide.1, PEEK_W, RAIL_W);
            if on {
                p.shade(row, 0xffffff, 0.12, 0);
            }
            if now == view {
                p.block(Rect(MAIN_X, row.1 + 12, 3, RAIL_W - 24), BLUE);
            }
            let ink = if on || now == view { 0xffffff } else { 0xb8bcbf };
            p.put(Rect(MAIN_X + 14, row.1, PEEK_W - 20, RAIL_W), 16, ink, on || now == view, Align::Left, name);
        }
    }
    pub(super) fn header(&mut self, p: &Pen) {
        // Steam's top bar (measured): 40 px, #04070a; "Back" with a 24 px arrow in a 108 px block at 16 px #8b929a;
        // the search field takes the rest of the bar, its glyph at 18 px and the question in italics, #8b929a.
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
                let r = Rect(88 + i as i32 * 40, 4, 32, 32);
                let on = cmd.is_some_and(|cmd| self.zone(r, cmd));
                if on {
                    p.round(r, 0x171d25, 2);
                }
                let ink = if on { LIGHT } else if cmd.is_some() { 0x67707b } else { 0x3d4450 };
                p.icon_sized(r.0 + 16, r.1 + 16, 22, icon, ink, if on { 0x171d25 } else { 0x000000 });
            }
            let address = match self.view {
                View::StoreItem(id) => format!("https://store.steampowered.com/app/{id}/"),
                _ => "https://store.steampowered.com/".into(),
            };
            p.label(Rect(256, 0, 600, TOPBAR_H), 14, 0x8b929a, &address);
            return self.close_button(p);
        }
        let back_r = Rect(MAIN_X, 0, 108, TOPBAR_H);
        let back_on = self.zone(back_r, Back);
        if back_on {
            p.block(back_r, 0x171d25);
        }
        let back_ink = if back_on { LIGHT } else { MUTED };
        // DOM (1024): the arrow is a 24 px SVG 20 px into its block, the label 8 px after it; a 1 px #23262e line
        // separates the block from the search field.
        p.icon_sized(MAIN_X + 32, TOPBAR_H / 2, 24, Icon::Back, back_ink, if back_on { 0x171d25 } else { TOPBAR });
        p.label(Rect(MAIN_X + 52, 0, 52, TOPBAR_H), 16, back_ink, "Back");
        p.block(Rect(MAIN_X + 107, 0, 1, TOPBAR_H), BORDER);

        // The page's own buttons, from the right; before the search field, which ends where they start.
        let start = RIGHT - if self.avatar.is_some() { 70 } else { 36 };
        let (mut right, steam) = (start, self.steam);
        let mut buttons = vec![];
        for (icon, text, cmd) in std::mem::take(&mut self.page_buttons).into_iter().filter(|v| v.2 != Steam || steam) {
            let w = p.width(13, true, text) + 46; // the button writes at 13
            right -= w;
            buttons.push((Rect(right, 5, w, 28), icon, text, cmd));
            right -= 6;
        }
        // The search field: the whole rest of the bar; its 18 px glyph sits 15 px in, the text 42 px in.
        let end = if buttons.is_empty() { W as i32 } else { right };
        let field = Rect(MAIN_X + 108, 0, end - MAIN_X - 108, TOPBAR_H);
        let sr_on = self.view != View::Search && self.zone(field, Go(View::Search));
        let sback = if sr_on { 0x171d25 } else { TOPBAR };
        if sr_on {
            p.block(field, sback);
        }
        let sink = if sr_on { LIGHT } else { MUTED };
        if self.view != View::Search {
            p.icon_sized(field.0 + 24, TOPBAR_H / 2, 18, Icon::Search, sink, sback);
            p.ital(Rect(field.0 + 42, 0, field.2 - 72, TOPBAR_H), 16, sink, "Search for games or profiles...");
        }
        if self.view == View::Search {
            // Searching, the field is white with what is typed, and a black disc clears it (measured 2026-12-14).
            p.block(field, 0xffffff);
            p.icon_sized(field.0 + 24, TOPBAR_H / 2, 18, Icon::Search, MUTED, 0xffffff);
            let (text, ink) = if self.query.is_empty() { ("Search", MUTED) } else { (self.query.as_str(), INK) };
            let w = p.label(Rect(field.0 + 42, 0, field.2 - 90, TOPBAR_H), 16, ink, text);
            if !self.query.is_empty() {
                p.block(Rect(field.0 + 43 + w, 10, 1, 20), INK);
                let clear = Rect(W as i32 - 36, 6, 28, 28);
                let on = self.zone(clear, ClearQuery);
                p.circle(clear.0 + 14, clear.1 + 14, 13, if on { BLUE } else { 0x000000 });
                p.icon_sized(clear.0 + 14, clear.1 + 14, 14, Icon::Close, 0xffffff, 0x000000);
            }
            return;
        }
        for (r, icon, text, cmd) in buttons {
            self.button(p, r, Look::Plain, Some(icon), text, cmd);
        }
        self.close_button(p);
    }
    /// Steam's clear button sits 26 px from the field's right end (a 18 px glyph at x=904 in the 948 px frame)
    /// and only appears when there is text. Ours closes the panel; it rests hidden like Steam's and shows,
    /// on the focused pill, when pointed at.
    fn close_button(&mut self, p: &Pen) {
        let close_r = Rect(RIGHT - 24, 6, 28, 28);
        let close_on = self.zone(close_r, Close);
        if close_on {
            p.round(close_r, FOCUS, 2);
            p.icon_sized(close_r.0 + 14, close_r.1 + 14, 18, Icon::Close, INK, FOCUS);
        }
    }
    /// The page's own buttons, for the top bar to draw.
    pub(super) fn actions(&mut self, _: &Pen, list: &[(Icon, &'static str, Command)]) {
        self.page_buttons.extend_from_slice(list);
    }
    /// The dock; `alone` is the bar shown over a running game, where names have no room above their icon.
    pub(super) fn dock(&mut self, p: &Pen, alone: bool) {
        // SteamVR's own dock, after Pier's two pictures (2026-12-15): on the left the menu, the standing figure
        // (recentre) and the volume; in the middle the Steam block, white while Home is open, and the screen; on the
        // right the player's avatar, the bell, the two controllers with their batteries under them, and the clock.
        let bar = Rect(DOCK_X, DOCK_Y, BAR_W as i32, BAR_H as i32);
        p.round(bar, DOCK, CORNER);
        let (now, view) = (self.section(), self.view);
        let mut name = None;
        for (x, w, icon, label, cmd, here) in [
            (122, 42, Icon::Menu, "Menu", Menu, self.menu),
            (170, 42, Icon::Person, "Bring the dashboard here", ResetPanel, false),
            (218, 42, Icon::Sound, "Mute", Run(Action::Mute), false),
            (467, 52, Icon::Steam, "Home", Go(View::Home), now == View::Home),
            (525, 52, Icon::Screen, "VR & My PC", Go(View::Link), now == View::Link),
            (583, 52, Icon::Cast, "Steam's dashboard", Steam, false),
            (722, 38, Icon::Bell, "Notifications", Go(View::Notifications), view == View::Notifications),
        ] {
            if cmd == Steam && !self.steam {
                continue;
            }
            let r = Rect(x, DOCK_Y + 5, w, 40);
            let on = self.zone(r, cmd);
            // the page you are on is a white block with a dark glyph
            let back = match (on, here) {
                (true, _) => FOCUS,
                (_, true) => 0xffffff,
                _ => DOCK,
            };
            if on || here {
                p.round(r, back, 4);
            }
            // 2026-12-15 (option 2, Pier): the menu and the bell as in the web copy's bar: the bar's grey (#8b929a)
            // at 20 px, not the dock's light grey
            let webbar = matches!(icon, Icon::Menu | Icon::Bell);
            let ink = if here && !on { 0x3d4450 } else if on { INK } else if webbar { MUTED } else { LIGHT };
            if webbar {
                p.icon_sized(r.0 + w / 2, r.1 + 20, 20, icon, ink, back);
            } else {
                p.icon(r.0 + w / 2, r.1 + 20, icon, ink, back);
            }
            if on {
                name = Some((r, label));
            }
        }
        if self.live() {
            p.circle(571, DOCK_Y + 13, 4, GREEN);
        }
        if self.notices.iter().any(|n| n.active) {
            p.circle(750, DOCK_Y + 13, 4, BLUE);
        }
        // The player's avatar, a small picture before the bell; it opens the profile.
        let r = Rect(678, DOCK_Y + 5, 40, 40);
        let on = self.zone(r, Go(View::Profile));
        if on || now == View::Profile {
            p.round(r, if on { FOCUS } else { RAISED }, 4);
        }
        let me = Rect(r.0 + 8, r.1 + 8, 24, 24);
        if let Some(path) = self.avatar.clone() {
            let art = self.covers.file(&path, me.2, me.3);
            self.picture(p, me, &art);
        } else {
            p.round(me, 0x222222, 2);
            p.put(me, 16, 0xdedede, false, Align::Center, "?");
        }
        if on {
            name = Some((r, "Your profile"));
        }
        // The two controllers, each with its battery under it.
        let r = Rect(764, DOCK_Y + 5, 66, 40);
        if self.zone(r, Go(View::Power)) {
            p.round(r, RAISED, 4);
            name = Some((r, "Batteries and power"));
        }
        for (i, level) in self.ctrl_bat.into_iter().enumerate() {
            let x = 770 + i as i32 * 30;
            let ink = if level.is_some() { LIGHT } else { DIM };
            p.icon_sized(x + 11, DOCK_Y + 15, 18, Icon::Wand, ink, DOCK);
            // SteamVR's battery: an outline in the level's colour with a nub on the right, filled to the level.
            let tone = match level {
                Some(v) if v <= 20 => RED,
                Some(_) => GREEN,
                None => DIM,
            };
            let body = Rect(x, DOCK_Y + 28, 20, 11);
            p.outline(body, tone, 2, 1);
            p.block(Rect(body.right(), body.1 + 3, 2, 5), tone);
            if let Some(v) = level {
                let fill = (v.min(100) as i32 * 16 / 100).max(2);
                p.block(Rect(x + 2, body.1 + 2, fill, 7), tone);
            }
        }
        let r = Rect(842, DOCK_Y + 5, 122, 40);
        let on = self.zone(r, Glance);
        if on || self.glance {
            p.round(r, if on { FOCUS } else { RAISED }, 4);
        }
        if on {
            name = Some((r, "Quick settings"));
        }
        let clock = if self.clock.is_empty() { "—:—" } else { &self.clock };
        p.put(r, 18, if on { INK } else { LIGHT }, false, Align::Center, clock);

        // Between the sound and the centre: what is streaming; in the bar alone, the messages and names too
        let r = Rect(274, DOCK_Y + 7, 180, 36);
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
        let box_r = Rect(MAIN_X + 8, RAIL_Y, 212, box_h);
        p.round(box_r, RAIL, 2);
        p.outline(box_r, BORDER, 2, 1);
        let now = self.section();
        for (i, (name, view, icon)) in RAIL_ITEMS.into_iter().enumerate() {
            let extra = if i == RAIL_ITEMS.len() - 1 { gap } else { 0 };
            if i == RAIL_ITEMS.len() - 1 {
                let div_y = RAIL_Y + 4 + i as i32 * row_h + 4;
                p.block(Rect(box_r.0 + 2, div_y, box_r.2 - 4, 1), 0x1c3a5e);
            }
            let r = Rect(box_r.0 + 1, RAIL_Y + 4 + i as i32 * row_h + extra, box_r.2 - 2, row_h);
            let on = self.zone(r, Go(view));
            let here = now == view;
            let (back, ink) = match (on, here) {
                (true, _) => (0x48505e, LIGHT),
                (_, true) => (0x23262e, LIGHT),
                _ => (RAIL, if view == View::Power { DIM } else { 0xb8bcbf }),
            };
            if on || here {
                p.block(r, back);
            }
            if here {
                p.block(Rect(box_r.0, r.1 + 7, 3, row_h - 14), BLUE);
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
