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
            Look::Plain => RAISED,
            Look::Primary => BLUE,
            Look::Play => PLAY,
            Look::Danger => RED,
        };
        let ink = if on { INK } else { LIGHT };
        p.round(r, back, 8);
        let size = if r.3 >= 48 { 17 } else { 14 };
        let lead = if icon.is_some() { 32 } else { 0 };
        let room = r.2 - 20 - lead;
        let x = r.0 + 10 + (room - p.width(size, true, text)).max(0) / 2;
        if let Some(icon) = icon {
            p.icon(x + 11, r.1 + r.3 / 2, icon, ink, back);
        }
        p.title(Rect(x + lead, r.1, room, r.3), size, ink, text);
    }
    /// A round button with only an icon.
    pub(super) fn knob(&mut self, p: &Pen, r: Rect, icon: Icon, cmd: Command) {
        let on = self.zone(r, cmd);
        let back = if on { FOCUS } else { RAISED };
        p.round(r, back, r.3 / 2);
        p.icon(r.0 + r.2 / 2, r.1 + r.3 / 2, icon, if on { INK } else { LIGHT }, back);
    }
    /// Choices side by side in one pill, the current one lit; returns its width.
    pub(super) fn choices(&mut self, p: &Pen, x: i32, y: i32, h: i32, list: &[(&str, Command)], now: usize) -> i32 {
        let widths: Vec<i32> = list.iter().map(|v| p.width(14, true, v.0) + 28).collect();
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
                p.round(r, 0x3a4757, h / 2);
                LIGHT
            } else {
                SUB
            };
            p.put(r, 14, ink, true, Align::Center, text);
            x += w;
        }
        total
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
    pub(super) fn cover(&mut self, p: &Pen, r: Rect, g: &Game, cmd: Command) -> bool {
        let on = self.zone(r, cmd);
        self.game_art(p, r, g.id, &g.title);
        let tag = match (g.pc, g.vr) {
            (true, true) => "PC · VR",
            (true, false) => "PC",
            (false, true) => "VR",
            _ => "",
        };
        if !tag.is_empty() {
            let w = p.width(11, true, tag) + 14;
            let b = Rect(r.0 + 8, r.bottom() - 28, w, 20);
            p.shade(b, 0x080b10, 0.8, 5);
            p.put(b, 11, LIGHT, true, Align::Center, tag);
        }
        if on {
            self.ring(p, r);
        }
        on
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
        let d = (r.2 / 9).clamp(4, 8);
        p.circle(r.right() - 2, r.bottom() - 2, d + 2, PANEL);
        p.circle(r.right() - 2, r.bottom() - 2, d, presence(row));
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
