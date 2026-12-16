//! The controls every page is made of. What the laser points at turns white, or gets a white outline when it is a
//! picture: the same mark everywhere, as SteamOS does.
use super::*;
use crate::{art::Art, library::Game};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Look {
    Plain,
    Primary,
    Play,
    Danger,
}
pub(super) fn is_playing(detail: &str) -> bool {
    !detail.is_empty()
        && !matches!(
            detail,
            "Offline" | "Online" | "Busy" | "Away" | "Snooze" | "Looking to trade" | "Looking to play"
        )
}
/// Green in a game, blue online, grey otherwise: Steam's friend colours.
pub(super) fn presence(row: &Row) -> u32 {
    if is_playing(&row.detail) {
        GREEN
    } else if row.active {
        BLUE
    } else {
        SUB
    }
}
impl Rect {
    pub(super) fn right(self) -> i32 {
        self.0 + self.2
    }
    pub(super) fn bottom(self) -> i32 {
        self.1 + self.3
    }
}
/// The pill of the tab a page is on, or pointed at: white at 15 % over the page.
/// One tab of a strip. `width` 0: as wide as its words.
pub(super) struct Tab<'a> {
    pub name: &'a str,
    pub width: i32,
    pub count: Option<String>,
    /// Friends in a game, in a green badge.
    pub badge: Option<usize>,
    pub chosen: bool,
    pub cmd: Command,
}

impl Panel {
    /// Makes `r` clickable; true when it is pointed at.
    pub(super) fn zone(&mut self, r: Rect, cmd: Command) -> bool {
        self.push_target(r, cmd);
        self.is_hovered(r)
    }
    pub(super) fn button(&mut self, p: &Pen, r: Rect, look: Look, icon: Option<Icon>, text: &str, cmd: Command) {
        let on = self.zone(r, cmd);
        let back = match look {
            _ if on => FOCUS,
            Look::Plain => CONTROL, // Steam's button, on a card or on the page
            Look::Primary => BLUE,
            Look::Play => PLAY,
            Look::Danger => RED,
        };
        let ink = if on { INK } else { LIGHT };
        p.round(r, back, 3);
        let size = if r.3 >= 48 { 16 } else { 13 };
        let lead = if icon.is_some() { 28 } else { 0 };
        let room = r.2 - 16 - lead;
        let x = r.0 + 8 + (room - p.width(size, true, text)).max(0) / 2;
        if let Some(icon) = icon {
            p.icon(x + 10, r.1 + r.3 / 2, icon, ink, back);
        }
        p.title(Rect(x + lead, r.1, room, r.3), size, ink, text);
    }
    /// A compact square/rounded-square button with only an icon (SteamOS uses 4 px corners).
    pub(super) fn knob(&mut self, p: &Pen, r: Rect, icon: Icon, cmd: Command) {
        let on = self.zone(r, cmd);
        let back = if on { FOCUS } else { RAISED };
        p.round(r, back, 4);
        p.icon(r.0 + r.2 / 2, r.1 + r.3 / 2, icon, if on { INK } else { LIGHT }, back);
    }
    /// SteamOS pill toggle switch (38x20 track, white circular thumb; blue when on).
    pub(super) fn toggle(&mut self, p: &Pen, r: Rect, cmd: Command, now: bool) {
        let on = self.zone(r, cmd);
        let track = if on {
            FOCUS
        } else if now {
            BLUE
        } else {
            CONTROL
        };
        p.round(r, track, r.3 / 2);
        let knob_r = (r.3 - 4) / 2;
        let cx = if now { r.right() - knob_r - 2 } else { r.0 + knob_r + 2 };
        p.circle(cx, r.1 + r.3 / 2, knob_r, if on { INK } else { FOCUS });
    }
    /// Choices side by side in one pill, the current one lit; returns its width.
    pub(super) fn choices(&mut self, p: &Pen, x: i32, y: i32, h: i32, list: &[(&str, Command)], now: usize) -> i32 {
        let widths: Vec<i32> = list.iter().map(|v| p.width(13, true, v.0) + 26).collect();
        let total = widths.iter().sum::<i32>();
        p.round(Rect(x, y, total, h), PANEL, h / 2);
        let mut x = x;
        for (i, ((text, cmd), w)) in list.iter().zip(widths).enumerate() {
            let r = Rect(x, y, w, h);
            let on = self.zone(r, *cmd);
            let ink = if on {
                p.round(r, FOCUS, h / 2);
                INK
            } else if i == now {
                p.round(r, PILL_ON, h / 2);
                LIGHT
            } else {
                SUB
            };
            p.put(r, 13, ink, true, Align::Center, text);
            x += w;
        }
        total
    }
    /// Library and Home share a 42 px strip. Derive widths from the selected
    /// face, including counts, before centring the group between the arrows.
    pub(super) fn tab_strip(&mut self, p: &Pen, y: i32, tabs: &[Tab], step: (Command, Command)) {
        let sz = if self.view == View::Home { 9 } else { 10 };
        let wide = |s: &str| p.width(sz, true, s) + (s.chars().count() as i32 * 3 / 10);
        let unread = self.vr_stream_active && self.posts.iter().any(|post| post.time > self.news_seen);
        let dot = |t: &Tab| t.cmd == HomeTab(0) && unread;
        let width = |t: &Tab| {
            let count = t.count.as_deref().map_or(0, |s| 6 + wide(s));
            let badge = t.badge.map_or(0, |n| 31 + wide(&n.to_string()));
            (22 + wide(t.name) + count + badge + if dot(t) { 12 } else { 0 }).max(t.width)
        };
        let total = tabs.iter().map(width).sum::<i32>() + 2 * (tabs.len() as i32 - 1);
        let mut x = MAIN_X + (MAIN_W - total) / 2;
        for t in tabs {
            let w = width(t);
            let r = Rect(x, y + 9, w, 25);
            x += w + 2;
            let pointed = self.zone(r, t.cmd);
            if pointed || t.chosen {
                p.shade(r, 0xffffff, if pointed { 0.27 } else { 0.15 }, 13);
            }
            let ink = if pointed || t.chosen { 0xffffff } else { BODY };
            let label = Rect(r.0 + 11, r.1, w - 11, r.3);
            let end = label.0 + p.spaced(label, sz, ink, 0.30, Align::Left, t.name);
            if let Some(count) = &t.count {
                p.spaced(Rect(end + 6, r.1, w, r.3), sz, MUTED, 0.3, Align::Left, count);
            }
            if dot(t) {
                p.circle(r.right() - 10, r.1 + 12, 4, BLUE);
            }
            if let Some(playing) = t.badge {
                let b = Rect(end + 6, r.1 + 4, r.right() - end - 12, 17);
                p.round(b, if t.chosen { GREEN } else { 0x236c39 }, 9);
                p.icon_sized(b.0 + 11, b.1 + 8, 12, Icon::Friends, LIGHT, GREEN);
                p.put(Rect(b.0 + 18, b.1, b.2 - 20, b.3), 10, LIGHT, true, Align::Center, &playing.to_string());
            }
        }
        for (x, icon, cmd) in [(LEFT, Icon::Prev, step.0), (RIGHT - 32, Icon::Next, step.1)] {
            let r = Rect(x, y + 5, 32, 32);
            let on = self.zone(r, cmd);
            // On the local Home page the arrows appear only on focus.
            if self.view != View::Home || self.vr_stream_active || on {
                p.icon_sized(r.0 + 16, r.1 + 16, 22, icon, if on { LIGHT } else { MUTED }, BG);
            }
        }
    }
    pub(super) fn radio_bar(&mut self, p: &Pen, y: i32, list: &[(&str, i32, Command)], now: usize) {
        let total: i32 = list.iter().map(|v| v.1).sum();
        let mut x = MAIN_X + (MAIN_W - total) / 2;
        let whole = Rect(x, y, total, 30);
        p.round(whole, 0x282c2f, 15);
        p.round(Rect(whole.0 + 2, y + 2, total - 4, 26), SURFACE2, 13);
        for (i, &(text, w, cmd)) in list.iter().enumerate() {
            let r = Rect(x, y, w, 30);
            x += w;
            let lit = self.zone(r, cmd) || i == now;
            if i > 0 {
                p.block(Rect(r.0, y, 2, 30), 0x282c2f);
            }
            if lit {
                p.clip(r, || {
                    let left = if i == 0 { 0 } else { 15 };
                    let right = if i + 1 == list.len() { 0 } else { 15 };
                    p.round(Rect(r.0 - left, y, w + left + right, 30), 0xffffff, 15);
                });
            }
            p.put(r, 10, if lit { INK } else { BODY }, true, Align::Center, text);
        }
    }
    /// SteamVR's switch: two equal halves, the one that holds lit.
    pub(super) fn switch(&mut self, p: &Pen, r: Rect, off: Command, on: Command, now: bool) {
        p.round(r, BG, 6);
        let half = (r.2 - 6) / 2;
        for (i, text, cmd) in [(0, "Off", off), (1, "On", on)] {
            let c = Rect(r.0 + 3 + i * half, r.1 + 3, half, r.3 - 6);
            let pointed = self.zone(c, cmd);
            let (back, ink) = match (pointed, now == (i == 1)) {
                (true, _) => (FOCUS, INK),
                (_, true) if now => (BLUE, LIGHT),
                (_, true) => (0x46566a, LIGHT),
                _ => (BG, SUB),
            };
            p.round(c, back, 4);
            p.put(c, 14, ink, true, Align::Center, text);
        }
    }
    /// A key of the on-screen keyboards.
    pub(super) fn key(&mut self, p: &Pen, r: Rect, ch: char) {
        let on = self.zone(r, Key(ch));
        let held = (ch == SHIFT && self.shift) || (ch == SYMBOLS && self.symbols);
        let (back, ink) = if on { (FOCUS, INK) } else if held { (BLUE, LIGHT) } else { (RAISED, LIGHT) };
        p.round(r, back, 3);
        let (size, text) = match ch {
            DELETE => (13, "Delete".into()),
            SHIFT => (13, "Shift".into()),
            SYMBOLS => (13, if self.symbols { "abc" } else { "#+=" }.into()),
            ' ' => (13, "Space".into()),
            c => (18, c.to_string()),
        };
        p.put(r, size, ink, true, Align::Center, &text);
    }
    /// A list to choose from, over the page: at most 27 lines of text. `mark` may draw beside one, and says if it did.
    pub(super) fn picker(
        &mut self,
        p: &Pen,
        title: &str,
        list: &[(String, Command)],
        now: Option<usize>,
        close: Command,
        mark: impl Fn(&Self, usize, i32, i32) -> bool,
    ) {
        self.targets.clear();
        self.hint = None;
        p.shade(Rect(MAIN_X, 0, MAIN_W, SURFACE), 0x05080c, 0.65, 2);
        let columns = if list.len() > 12 { 3 } else { 2 };
        let lines = (list.len() as i32 + columns - 1) / columns;
        let h = 76 + lines * 46;
        let r = Rect(234, (SURFACE - h) / 2, 708, h);
        p.round(r, 0x181e26, 2);
        p.outline(r, BORDER, 2, 1);
        p.title(Rect(r.0 + 22, r.1 + 14, 400, 36), 17, LIGHT, title);
        self.knob(p, Rect(r.right() - 52, r.1 + 14, 36, 36), Icon::Close, close);
        let w = (r.2 - 32 - (columns - 1) * 8) / columns;
        for (n, (name, cmd)) in list.iter().enumerate() {
            let at = n as i32;
            let c = Rect(r.0 + 16 + at / lines * (w + 8), r.1 + 60 + at % lines * 46, w, 40);
            let (on, here) = (self.zone(c, *cmd), now == Some(n));
            let (back, ink) = match (on, here) {
                (true, _) => (FOCUS, INK),
                (_, true) => (BLUE, LIGHT),
                _ => (RAISED, LIGHT),
            };
            p.round(c, back, 3);
            let shift = if mark(self, n, c.0 + 12, c.1 + 12) { 46 } else { 0 };
            p.title(Rect(c.0 + 16 + shift, c.1, w - 24 - shift, c.3), 14, ink, name);
        }
        self.push_target(Rect(0, 0, W as i32, SURFACE), close);
    }
    /// A question over the page (SteamOS sharp dark dialog with 1 px border).
    pub(super) fn ask_popup(&mut self, p: &Pen) {
        let Some(ask) = self.ask.clone() else { return };
        self.targets.clear();
        self.hint = None;
        p.shade(Rect(MAIN_X, 0, MAIN_W, SURFACE), 0x05080c, 0.72, 2);
        let r = Rect(262, 152, 540, 224);
        p.round(r, 0x181e26, 2);
        p.outline(r, BORDER, 2, 1);
        p.title(Rect(r.0 + 28, r.1 + 22, r.2 - 56, 30), 20, LIGHT, &ask.title);
        p.wrap(Rect(r.0 + 28, r.1 + 64, r.2 - 56, 78), 14, 0xc6ccd4, 22, 3, &ask.text);
        self.button(p, Rect(r.0 + 28, r.1 + 158, 234, 42), Look::Plain, None, "Cancel", No);
        let look = if ask.danger { Look::Danger } else { Look::Primary };
        self.button(p, Rect(r.0 + 278, r.1 + 158, 234, 42), look, None, ask.yes, Yes);
    }
    /// Draws a picture, or an empty card in its place; false for the card.
    pub(super) fn picture(&self, p: &Pen, r: Rect, art: &Art) -> bool {
        if let Art::Ready(picture) = art {
            p.image(&picture.px, r);
            true
        } else {
            p.round(r, CARD, crate::art::radius(r.2, r.3));
            false
        }
    }
    /// A picture file, which may not be there (yet).
    pub(super) fn photo(&mut self, p: &Pen, r: Rect, path: &str) -> Art {
        let art = if path.is_empty() {
            Art::Missing
        } else {
            self.covers.file(std::path::Path::new(path), r.2, r.3)
        };
        self.picture(p, r, &art);
        art
    }
    /// A game's picture; its name on a coloured card when Steam has none.
    pub(super) fn game_art(&mut self, p: &Pen, r: Rect, id: u32, title: &str) -> Art {
        let art = self.covers.game(id, r.2, r.3);
        if let Art::Missing = art {
            const COLORS: [u32; 5] = [0x254567, 0x234c50, 0x4a3559, 0x4d4037, 0x2f3b66];
            p.round(r, COLORS[id as usize % COLORS.len()], crate::art::radius(r.2, r.3));
            let size = if r.2 < 110 { 12 } else { 15 };
            let pitch = size + 6;
            let lines = ((r.3 - 12) / pitch).clamp(1, 4);
            p.wrap(Rect(r.0 + 10, r.1 + 8, r.2 - 20, r.3), size, LIGHT, pitch, lines, title);
        } else {
            self.picture(p, r, &art);
        }
        art
    }
    /// A game's cover, with where it can be played from.
    pub(super) fn cover_art(&mut self, p: &Pen, r: Rect, g: &Game) {
        self.game_art(p, r, g.id, &g.title);
        // 2026-12-15: the web copy's capsules carry no PC or VR tag; only, at the bottom left, a green dot and the
        // number of friends playing the game (Pier's screenshots).
        let playing = self.home_friends.iter().filter(|f| is_playing(&f.detail) && f.detail == g.title).count();
        if playing > 0 {
            p.circle(r.0 + 7, r.bottom() - 10, 3, GREEN);
            p.put(Rect(r.0 + 13, r.bottom() - 18, 24, 16), 11, LIGHT, true, Align::Left, &playing.to_string());
        }
    }
    pub(super) fn ring(&self, p: &Pen, r: Rect) {
        p.outline(r, FOCUS, crate::art::radius(r.2, r.3), 3);
    }
    pub(super) fn avatar(&mut self, p: &Pen, r: Rect, row: &Row) {
        if !matches!(self.photo(p, r, &row.key), Art::Ready(_)) {
            p.round(r, mix(presence(row), CARD, 0.68), crate::art::radius(r.2, r.3));
            let first = row.title.chars().next().unwrap_or('?').to_uppercase().to_string();
            p.put(r, r.3 * 2 / 5, LIGHT, true, Align::Center, &first);
        }
        // Steam's status: a bar down the picture's right side, not a dot.
        p.block(Rect(r.right(), r.1, 3, r.3), presence(row));
    }
    /// A page with nothing to list.
    pub(super) fn empty(&mut self, p: &Pen, r: Rect, icon: Icon, text: &str) {
        self.set_scroll_max(0.0);
        let text = if self.status.is_empty() { text } else { self.status };
        let y = r.1 + r.3 / 2 - 34;
        p.circle(r.0 + r.2 / 2, y, 28, PANEL);
        p.icon(r.0 + r.2 / 2, y, icon, SUB, PANEL);
        p.put(Rect(r.0, y + 40, r.2, 30), 16, SUB, false, Align::Center, text);
    }
    /// A scrolled column of `rows` rows `pitch` apart inside `area`; `f` draws the ones in sight.
    pub(super) fn list(
        &mut self,
        p: &Pen,
        area: Rect,
        pitch: i32,
        rows: usize,
        mut f: impl FnMut(&mut Self, usize, i32),
    ) {
        let height = rows as i32 * pitch + 10; // a breath under the last row
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        // the outline of what is pointed at goes 3 px outside it
        let clip = Rect(area.0 - 4, area.1 - 4, area.2 + 8, area.3 + 4);
        self.with_clip(p, clip, |this| {
            let first = (scroll / pitch) as usize;
            for i in first..rows.min(first + (area.3 / pitch) as usize + 2) {
                f(this, i, area.1 + i as i32 * pitch - scroll);
            }
        });
        p.scrollbar(Rect(area.right() + 5, area.1, 4, area.3 - 12), self.scroll, self.scroll_max);
    }
}

#[test]
fn playing_status_distinguishes_games() {
    assert!(!is_playing("Offline"));
    assert!(!is_playing("Online"));
    assert!(!is_playing("Away"));
    assert!(is_playing("Half-Life: Alyx"));
}
