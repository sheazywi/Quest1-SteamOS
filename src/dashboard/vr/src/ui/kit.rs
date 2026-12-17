//! The controls every page is made of. What the laser points at turns white, or gets a white outline when it is a
//! picture: the same mark everywhere, as SteamOS does.
use super::*;
use crate::{art::Art, library::Game};

/// The visual role of a button.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Look {
    Plain,
    Primary,
    Play,
    Danger,
}
/// True when a friend's status text names the game they are playing (rather than a presence state).
pub(super) fn is_playing(detail: &str) -> bool {
    !detail.is_empty()
        && !matches!(
            detail,
            "Offline"
                | "Online"
                | "Busy"
                | "Away"
                | "Snooze"
                | "Looking to trade"
                | "Looking to play"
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
    /// Makes `rect` clickable; true when it is pointed at.
    pub(super) fn zone(&mut self, rect: Rect, cmd: Command) -> bool {
        self.push_target(rect, cmd);
        self.is_hovered(rect)
    }
    /// A rounded text button with an optional leading icon, centred inside `rect`.
    pub(super) fn button(
        &mut self,
        p: &Pen,
        rect: Rect,
        look: Look,
        icon: Option<Icon>,
        text: &str,
        cmd: Command,
    ) {
        let hovered = self.zone(rect, cmd);
        let background = match look {
            _ if hovered => FOCUS,
            Look::Plain => CONTROL, // Steam's button, on a card or on the page
            Look::Primary => BLUE,
            Look::Play => PLAY,
            Look::Danger => RED,
        };
        let ink = if hovered { INK } else { LIGHT };
        p.round(rect, background, 3);
        let font_size = if rect.3 >= 48 { 16 } else { 13 };
        let icon_lead = if icon.is_some() { 28 } else { 0 };
        let available_width = rect.2 - 16 - icon_lead;
        let content_x = rect.0 + 8 + (available_width - p.width(font_size, true, text)).max(0) / 2;
        if let Some(icon) = icon {
            p.icon(content_x + 10, rect.1 + rect.3 / 2, icon, ink, background);
        }
        p.title(
            Rect(content_x + icon_lead, rect.1, available_width, rect.3),
            font_size,
            ink,
            text,
        );
    }
    /// A compact square/rounded-square button with only an icon (SteamOS uses 4 px corners).
    pub(super) fn knob(&mut self, p: &Pen, rect: Rect, icon: Icon, cmd: Command) {
        let hovered = self.zone(rect, cmd);
        let background = if hovered { FOCUS } else { RAISED };
        p.round(rect, background, 4);
        p.icon(
            rect.0 + rect.2 / 2,
            rect.1 + rect.3 / 2,
            icon,
            if hovered { INK } else { LIGHT },
            background,
        );
    }
    /// SteamOS pill toggle switch (38x20 track, white circular thumb; blue when on).
    pub(super) fn toggle(&mut self, p: &Pen, r: Rect, cmd: Command, is_on: bool) {
        let hovered = self.zone(r, cmd);
        let track = if hovered {
            FOCUS
        } else if is_on {
            BLUE
        } else {
            CONTROL
        };
        p.round(r, track, r.3 / 2);
        let thumb_radius = (r.3 - 4) / 2;
        let thumb_x = if is_on {
            r.right() - thumb_radius - 2
        } else {
            r.0 + thumb_radius + 2
        };
        p.circle(
            thumb_x,
            r.1 + r.3 / 2,
            thumb_radius,
            if hovered { INK } else { FOCUS },
        );
    }
    /// Choices side by side in one pill, the current one lit; returns its width.
    pub(super) fn choices(
        &mut self,
        p: &Pen,
        x: i32,
        y: i32,
        h: i32,
        list: &[(&str, Command)],
        current: usize,
    ) -> i32 {
        let widths: Vec<i32> = list
            .iter()
            .map(|(text, _)| p.width(13, true, text) + 26)
            .collect();
        let total = widths.iter().sum::<i32>();
        p.round(Rect(x, y, total, h), PANEL, h / 2);
        let mut cursor_x = x;
        for (index, ((text, cmd), width)) in list.iter().zip(widths).enumerate() {
            let choice = Rect(cursor_x, y, width, h);
            let hovered = self.zone(choice, *cmd);
            let ink = if hovered {
                p.round(choice, FOCUS, h / 2);
                INK
            } else if index == current {
                p.round(choice, PILL_ON, h / 2);
                LIGHT
            } else {
                SUB
            };
            p.put(choice, 13, ink, true, Align::Center, text);
            cursor_x += width;
        }
        total
    }
    /// Library and Home share a 42 px strip. Derive widths from the selected
    /// face, including counts, before centring the group between the arrows.
    pub(super) fn tab_strip(&mut self, p: &Pen, y: i32, tabs: &[Tab], step: (Command, Command)) {
        let font_size = if self.view == View::Home { 9 } else { 10 };
        let spaced_width =
            |text: &str| p.width(font_size, true, text) + (text.chars().count() as i32 * 3 / 10);
        let has_unread =
            self.vr_stream_active && self.posts.iter().any(|post| post.time > self.news_seen);
        let shows_dot = |tab: &Tab| tab.cmd == HomeTab(0) && has_unread;
        let width = |tab: &Tab| {
            let count_width = tab
                .count
                .as_deref()
                .map_or(0, |text| 6 + spaced_width(text));
            let badge_width = tab
                .badge
                .map_or(0, |count| 31 + spaced_width(&count.to_string()));
            (22 + spaced_width(tab.name)
                + count_width
                + badge_width
                + if shows_dot(tab) { 12 } else { 0 })
            .max(tab.width)
        };
        let total = tabs.iter().map(width).sum::<i32>() + 2 * (tabs.len() as i32 - 1);
        let mut x = MAIN_X + (MAIN_W - total) / 2;
        for tab in tabs {
            let tab_width = width(tab);
            let pill = Rect(x, y + 9, tab_width, 25);
            x += tab_width + 2;
            let pointed = self.zone(pill, tab.cmd);
            if pointed || tab.chosen {
                p.shade(pill, 0xffffff, if pointed { 0.27 } else { 0.15 }, 13);
            }
            let ink = if pointed || tab.chosen {
                0xffffff
            } else {
                BODY
            };
            let label = Rect(pill.0 + 11, pill.1, tab_width - 11, pill.3);
            let label_end = label.0 + p.spaced(label, font_size, ink, 0.30, Align::Left, tab.name);
            if let Some(count) = &tab.count {
                p.spaced(
                    Rect(label_end + 6, pill.1, tab_width, pill.3),
                    font_size,
                    MUTED,
                    0.3,
                    Align::Left,
                    count,
                );
            }
            if shows_dot(tab) {
                p.circle(pill.right() - 10, pill.1 + 12, 4, BLUE);
            }
            if let Some(playing) = tab.badge {
                let badge = Rect(label_end + 6, pill.1 + 4, pill.right() - label_end - 12, 17);
                p.round(badge, if tab.chosen { GREEN } else { 0x236c39 }, 9);
                p.icon_sized(badge.0 + 11, badge.1 + 8, 12, Icon::Friends, LIGHT, GREEN);
                p.put(
                    Rect(badge.0 + 18, badge.1, badge.2 - 20, badge.3),
                    10,
                    LIGHT,
                    true,
                    Align::Center,
                    &playing.to_string(),
                );
            }
        }
        for (x, icon, cmd) in [(LEFT, Icon::Prev, step.0), (RIGHT - 32, Icon::Next, step.1)] {
            let arrow = Rect(x, y + 5, 32, 32);
            let hovered = self.zone(arrow, cmd);
            // On the local Home page the arrows appear only on focus.
            if self.view != View::Home || self.vr_stream_active || hovered {
                p.icon_sized(
                    arrow.0 + 16,
                    arrow.1 + 16,
                    22,
                    icon,
                    if hovered { LIGHT } else { MUTED },
                    BG,
                );
            }
        }
    }
    /// A segmented radio bar, `(text, width, command)` per choice, with the selected segment lit.
    pub(super) fn radio_bar(
        &mut self,
        p: &Pen,
        y: i32,
        list: &[(&str, i32, Command)],
        current: usize,
    ) {
        let total: i32 = list.iter().map(|(_, width, _)| width).sum();
        let mut x = MAIN_X + (MAIN_W - total) / 2;
        let whole = Rect(x, y, total, 30);
        p.round(whole, 0x282c2f, 15);
        p.round(Rect(whole.0 + 2, y + 2, total - 4, 26), SURFACE2, 13);
        for (index, &(text, width, cmd)) in list.iter().enumerate() {
            let segment = Rect(x, y, width, 30);
            x += width;
            let lit = self.zone(segment, cmd) || index == current;
            if index > 0 {
                p.block(Rect(segment.0, y, 2, 30), 0x282c2f);
            }
            if lit {
                p.clip(segment, || {
                    let left_round = if index == 0 { 0 } else { 15 };
                    let right_round = if index + 1 == list.len() { 0 } else { 15 };
                    p.round(
                        Rect(
                            segment.0 - left_round,
                            y,
                            width + left_round + right_round,
                            30,
                        ),
                        0xffffff,
                        15,
                    );
                });
            }
            p.put(
                segment,
                10,
                if lit { INK } else { BODY },
                true,
                Align::Center,
                text,
            );
        }
    }
    /// SteamVR's switch: two equal halves, the one that holds lit.
    pub(super) fn switch(&mut self, p: &Pen, r: Rect, off: Command, on: Command, now: bool) {
        self.vr_pair(p, r, ["Off", "On"], Some([off, on]), now, 0x343945);
    }
    /// A key of the on-screen keyboards.
    pub(super) fn key(&mut self, p: &Pen, r: Rect, ch: char) {
        let hovered = self.zone(r, Key(ch));
        let latched = (ch == SHIFT && self.shift) || (ch == SYMBOLS && self.symbols);
        let (back, ink) = if hovered {
            (FOCUS, INK)
        } else if latched {
            (BLUE, LIGHT)
        } else {
            (RAISED, LIGHT)
        };
        p.round(r, back, 3);
        let (font_size, text) = match ch {
            DELETE => (13, "Delete".into()),
            SHIFT => (13, "Shift".into()),
            SYMBOLS => (13, if self.symbols { "abc" } else { "#+=" }.into()),
            ' ' => (13, "Space".into()),
            c => (18, c.to_string()),
        };
        p.put(r, font_size, ink, true, Align::Center, &text);
    }
    /// A list to choose from, over the page: at most 27 lines of text. `mark` may draw beside one, and says if it did.
    pub(super) fn picker(
        &mut self,
        p: &Pen,
        title: &str,
        list: &[(String, Command)],
        current: Option<usize>,
        close: Command,
        mark: impl Fn(&Self, usize, i32, i32) -> bool,
    ) {
        self.targets.clear();
        self.hint = None;
        p.shade(Rect(MAIN_X, 0, MAIN_W, SURFACE), 0x05080c, 0.65, 2);
        let columns = if list.len() > 12 { 3 } else { 2 };
        let lines = (list.len() as i32 + columns - 1) / columns;
        let pitch = ((SURFACE - 88) / lines.max(1)).min(46);
        let dialog_height = 76 + lines * pitch;
        let dialog = Rect(234, (SURFACE - dialog_height) / 2, 708, dialog_height);
        p.round(dialog, 0x181e26, 2);
        p.outline(dialog, BORDER, 2, 1);
        p.title(
            Rect(dialog.0 + 22, dialog.1 + 14, 400, 36),
            17,
            LIGHT,
            title,
        );
        self.knob(
            p,
            Rect(dialog.right() - 52, dialog.1 + 14, 36, 36),
            Icon::Close,
            close,
        );
        let item_width = (dialog.2 - 32 - (columns - 1) * 8) / columns;
        for (index, (name, cmd)) in list.iter().enumerate() {
            let slot = index as i32;
            let item = Rect(
                dialog.0 + 16 + slot / lines * (item_width + 8),
                dialog.1 + 60 + slot % lines * pitch,
                item_width,
                pitch - 6,
            );
            let (hovered, selected) = (self.zone(item, *cmd), current == Some(index));
            let (back, ink) = match (hovered, selected) {
                (true, _) => (FOCUS, INK),
                (_, true) => (BLUE, LIGHT),
                _ => (RAISED, LIGHT),
            };
            p.round(item, back, 3);
            let mark_shift = if mark(self, index, item.0 + 12, item.1 + 12) {
                46
            } else {
                0
            };
            p.title(
                Rect(
                    item.0 + 16 + mark_shift,
                    item.1,
                    item_width - 24 - mark_shift,
                    item.3,
                ),
                14,
                ink,
                name,
            );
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
        p.title(
            Rect(r.0 + 28, r.1 + 22, r.2 - 56, 30),
            20,
            LIGHT,
            &ask.title,
        );
        p.wrap(
            Rect(r.0 + 28, r.1 + 64, r.2 - 56, 78),
            14,
            0xc6ccd4,
            22,
            3,
            &ask.text,
        );
        self.button(
            p,
            Rect(r.0 + 28, r.1 + 158, 234, 42),
            Look::Plain,
            None,
            "Cancel",
            No,
        );
        let look = if ask.danger {
            Look::Danger
        } else {
            Look::Primary
        };
        self.button(
            p,
            Rect(r.0 + 278, r.1 + 158, 234, 42),
            look,
            None,
            ask.yes,
            Yes,
        );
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
            p.round(
                r,
                COLORS[id as usize % COLORS.len()],
                crate::art::radius(r.2, r.3),
            );
            let size = if r.2 < 110 { 12 } else { 15 };
            let pitch = size + 6;
            let lines = ((r.3 - 12) / pitch).clamp(1, 4);
            p.wrap(
                Rect(r.0 + 10, r.1 + 8, r.2 - 20, r.3),
                size,
                LIGHT,
                pitch,
                lines,
                title,
            );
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
        let playing = self
            .home_friends
            .iter()
            .filter(|f| is_playing(&f.detail) && f.detail == g.title)
            .count();
        if playing > 0 {
            p.circle(r.0 + 7, r.bottom() - 10, 3, GREEN);
            p.put(
                Rect(r.0 + 13, r.bottom() - 18, 24, 16),
                11,
                LIGHT,
                true,
                Align::Left,
                &playing.to_string(),
            );
        }
    }
    pub(super) fn ring(&self, p: &Pen, r: Rect) {
        p.outline(r, FOCUS, crate::art::radius(r.2, r.3), 3);
    }
    pub(super) fn avatar(&mut self, p: &Pen, r: Rect, row: &Row) {
        if !matches!(self.photo(p, r, &row.key), Art::Ready(_)) {
            p.round(
                r,
                mix(presence(row), CARD, 0.68),
                crate::art::radius(r.2, r.3),
            );
            let first = row
                .title
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string();
            p.put(r, r.3 * 2 / 5, LIGHT, true, Align::Center, &first);
        }
        // Steam's status: a bar down the picture's right side, not a dot.
        p.block(Rect(r.right(), r.1, 3, r.3), presence(row));
    }
    /// A page with nothing to list.
    pub(super) fn empty(&mut self, p: &Pen, r: Rect, icon: Icon, text: &str) {
        self.set_scroll_max(0.0);
        let text = if self.status.is_empty() {
            text
        } else {
            self.status
        };
        let center_x = r.0 + r.2 / 2;
        let icon_y = r.1 + r.3 / 2 - 34;
        p.circle(center_x, icon_y, 28, PANEL);
        p.icon(center_x, icon_y, icon, SUB, PANEL);
        p.put(
            Rect(r.0, icon_y + 40, r.2, 30),
            16,
            SUB,
            false,
            Align::Center,
            text,
        );
    }
    /// A scrolled column of `rows` rows `pitch` apart inside `area`; `draw_row` draws the ones in sight.
    pub(super) fn list(
        &mut self,
        p: &Pen,
        area: Rect,
        pitch: i32,
        rows: usize,
        mut draw_row: impl FnMut(&mut Self, usize, i32),
    ) {
        let height = rows as i32 * pitch + 10; // a breath under the last row
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        // the outline of what is pointed at goes 3 px outside it
        let clip = Rect(area.0 - 4, area.1 - 4, area.2 + 8, area.3 + 4);
        self.with_clip(p, clip, |this| {
            let first = (scroll / pitch) as usize;
            for row in first..rows.min(first + (area.3 / pitch) as usize + 2) {
                draw_row(this, row, area.1 + row as i32 * pitch - scroll);
            }
        });
        p.scrollbar(
            Rect(area.right() + 5, area.1, 4, area.3 - 12),
            self.scroll,
            self.scroll_max,
        );
    }
}

#[test]
fn playing_status_distinguishes_games() {
    assert!(!is_playing("Offline"));
    assert!(!is_playing("Online"));
    assert!(!is_playing("Away"));
    assert!(is_playing("Half-Life: Alyx"));
}
