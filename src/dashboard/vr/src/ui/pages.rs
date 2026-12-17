//! The store, the friends, the downloads, the news and the screenshots.
use super::*;
use crate::{art::Art, library::Game};
use home::{ago, in_order, now, unique};
use kit::{Look, is_playing, presence};

// four across the page
const COL: i32 = (RIGHT - LEFT + 12) / 4;
const AREA: Rect = Rect(LEFT, 48, RIGHT - LEFT, SURFACE - 48);

impl Panel {
    /// The store front: today's offer large, then its lists in fours. Steam's store is a web browser, which this panel
    /// cannot draw: buying and a game's store page are Steam's.
    pub(super) fn store_page(&mut self, p: &Pen) {
        // 2026-12-15, after the web copy: Steam's store page (body #1c232f) under its menu strip
        p.block(Rect(MAIN_X, TOPBAR_H, MAIN_W, SURFACE - TOPBAR_H), 0x1c232f);
        self.store_menu(p);
        let area = Rect(AREA.0, AREA.1 + 48, AREA.2, AREA.3 - 48);
        let rows = self.rows.clone();
        let Some(top) = rows.first() else {
            let text = if self.store_loading || self.status == "Loading…" {
                "Loading store…"
            } else {
                "The store is not answering"
            };
            return self.empty(p, area, Icon::Store, text);
        };
        // 2026-12-15, after Pier's screenshots of the web copy's store: under the featured game, "Coming Soon" three
        // wide, "Popular Titles" two large then three a row, "New & Trending" as rows, then the specials. Every
        // picture sits on a black strip with its price on the right: a sale is a lime box (#a1cd44, dark text) and
        // the old price struck out above the new one.
        const HERO: i32 = 190;
        const HEAD: i32 = 40;
        const GAP: i32 = 12;
        const STRIP: i32 = 30;
        const ROW: i32 = 92;
        let pick = |key: &str| {
            rows[1..]
                .iter()
                .filter(|r| r.saved == key)
                .cloned()
                .collect::<Vec<Row>>()
        };
        let (soon, popular, trending, specials) = (
            pick("Coming soon"),
            pick("Top seller"),
            pick("New release"),
            pick("Special"),
        );
        let w3 = (area.2 - 2 * GAP) / 3;
        let w2 = (area.2 - GAP) / 2;
        let h = |w: i32| w * 215 / 460; // Steam's header pictures are 460x215
        // (section, cards: x, y, w) laid out once, drawn below
        let mut cards: Vec<(Rect, Row)> = vec![];
        let mut heads: Vec<(i32, &str)> = vec![];
        let mut lines: Vec<(Rect, Row)> = vec![];
        let mut y = HERO;
        let mut grid = |list: &[Row],
                        name: &'static str,
                        big: usize,
                        y: &mut i32,
                        heads: &mut Vec<(i32, &str)>| {
            if list.is_empty() {
                return;
            }
            heads.push((*y, name));
            *y += HEAD;
            let (first, rest) = list.split_at(big.min(list.len()));
            for (i, row) in first.iter().enumerate() {
                cards.push((
                    Rect(LEFT + i as i32 * (w2 + GAP), *y, w2, h(w2)),
                    row.clone(),
                ));
            }
            if !first.is_empty() {
                *y += h(w2) + STRIP + GAP;
            }
            for (i, row) in rest.iter().take(9).enumerate() {
                let i = i as i32;
                cards.push((
                    Rect(
                        LEFT + i % 3 * (w3 + GAP),
                        *y + i / 3 * (h(w3) + STRIP + GAP),
                        w3,
                        h(w3),
                    ),
                    row.clone(),
                ));
            }
            *y += rest.len().min(9).div_ceil(3) as i32 * (h(w3) + STRIP + GAP) + GAP;
        };
        grid(&soon, "Coming Soon", 0, &mut y, &mut heads);
        grid(&popular, "Popular Titles", 2, &mut y, &mut heads);
        if !trending.is_empty() {
            heads.push((y, "New & Trending"));
            y += HEAD;
            for row in trending.iter().take(8) {
                lines.push((Rect(LEFT, y, area.2, ROW - 8), row.clone()));
                y += ROW;
            }
            y += GAP;
        }
        grid(&specials, "Special Offers", 0, &mut y, &mut heads);
        let scroll = self.set_scroll_max((y - area.3).max(0) as f32);
        let clip = Rect(area.0 - 4, area.1 - 4, area.2 + 8, area.3 + 4);
        // a game you own opens its page; another, its page in Steam
        let owned: std::collections::HashSet<u32> = self.catalog.iter().map(|g| g.id).collect();
        let to = |row: &Row| match row.app {
            0 => Steam,
            id if owned.contains(&id) => Go(View::Game(id)),
            id => Go(View::StoreItem(id)),
        };
        let top = top.clone();
        self.with_clip(p, clip, |this| {
            let y0 = area.1 - scroll;
            if y0 + HERO > area.1 {
                let r = Rect(LEFT, y0, area.2, HERO - 18);
                let cmd = to(&top);
                let on = (cmd != Steam || this.steam) && this.zone(r, cmd);
                p.block(r, 0x1b2838);
                let picture = Rect(r.0, r.1, 368, r.3);
                if !matches!(this.photo(p, picture, &top.key), Art::Ready(_)) {
                    p.icon(picture.0 + 184, picture.1 + 86, Icon::Store, DIM, CARD);
                }
                let x = picture.right() + 28;
                let w = r.right() - x - 16;
                p.title(Rect(x, y0 + 22, w, 20), 13, BLUE, "FEATURED TODAY");
                p.title(Rect(x, y0 + 46, w, 40), 26, LIGHT, &top.title);
                this.sale_tag(p, x, y0 + 98, w, 17, &top);
                if on {
                    this.ring(p, r);
                }
            }
            for (at, name) in &heads {
                let r = Rect(LEFT, y0 + at, area.2, 24);
                if r.bottom() > clip.1 && r.1 < clip.bottom() {
                    p.title(r, 18, LIGHT, name);
                }
            }
            for (r, row) in &cards {
                let r = Rect(r.0, y0 + r.1, r.2, r.3);
                if r.1 < clip.bottom() && r.bottom() + STRIP > clip.1 {
                    this.store_card(p, r, row, to(row));
                }
            }
            for (r, row) in &lines {
                let r = Rect(r.0, y0 + r.1, r.2, r.3);
                if r.1 < clip.bottom() && r.bottom() > clip.1 {
                    this.store_line(p, r, row, to(row));
                }
            }
        });
        p.scrollbar(
            Rect(RIGHT + 5, area.1, 4, area.3 - 12),
            self.scroll,
            self.scroll_max,
        );
    }

    /// The strip under the store's browser bar: its six menus and the search field (13 px, measured on the web copy).
    fn store_menu(&mut self, p: &Pen) {
        let strip = Rect(MAIN_X, TOPBAR_H, MAIN_W, 46);
        p.block(strip, 0x182535);
        p.shade(Rect(MAIN_X, strip.bottom(), MAIN_W, 6), 0x000000, 0.25, 0);
        let mut x = LEFT;
        for name in [
            "Browse",
            "Recommendations",
            "Categories",
            "Hardware",
            "Ways to Play",
            "Special Sections",
        ] {
            let w = p.width(13, false, name);
            let r = Rect(x - 6, strip.1 + 8, w + 34, 30);
            let on = self.steam && self.zone(r, Steam);
            p.label(
                Rect(x, strip.1 + 14, w + 2, 18),
                13,
                if on { 0xffffff } else { 0xdcdedf },
                name,
            );
            p.icon_sized(
                x + w + 12,
                strip.1 + 23,
                10,
                Icon::Down,
                if on { 0xffffff } else { 0x8b929a },
                0x182535,
            );
            x += w + 34;
        }
        let search = Rect(RIGHT - 232, strip.1 + 6, 232, 34);
        let on = self.zone(search, Go(View::Search));
        p.round(search, if on { 0x3a4452 } else { 0x2a3441 }, 2);
        p.label(
            Rect(search.0 + 10, search.1 + 8, 170, 18),
            13,
            0x8b929a,
            "Search the store",
        );
        let go = Rect(search.right() - 34, search.1, 34, 34);
        p.round(go, BLUE, 2);
        p.icon_sized(go.0 + 17, go.1 + 17, 16, Icon::Search, 0xffffff, BLUE);
    }

    /// Friends & Chat as on the headset: on the left the list under its icon tabs, on the right whom it is about, the
    /// chat's space and the quick message bar. Rows are Home's friend chips: a 31 px avatar, its status bar, two lines.
    pub(super) fn friends_page(&mut self, p: &Pen) {
        self.actions(p, &[(Icon::Refresh, "Refresh", RefreshPage)]);
        let source = if self.rows.is_empty() {
            &self.home_friends
        } else {
            &self.rows
        };
        let friends: Vec<Row> = in_order(source)
            .into_iter()
            .map(|v| v.1)
            .filter(|r| match self.friends_filter {
                1 => r.active,
                2 => is_playing(&r.detail),
                _ => true,
            })
            .collect();
        // 2026-12-15, after the web copy of Steam's dashboard (measured at its 1828 px width): a 300 px list, a
        // 140 px header with the heading and the icon tabs, then the friends in groups, 44 px a row.
        const LIST: i32 = 300;
        let pane = Rect(MAIN_X + LIST, TOPBAR_H, MAIN_W - LIST, SURFACE - TOPBAR_H);
        p.block(Rect(MAIN_X, TOPBAR_H, LIST, SURFACE - TOPBAR_H), 0x10141a);
        p.block(Rect(MAIN_X, TOPBAR_H, LIST, 140 - TOPBAR_H), 0x23262e);
        p.block(pane, 0x0a0d11);
        let heading = ["Friends", "Online", "Playing"][self.friends_filter.min(2)];
        p.title(Rect(MAIN_X + 16, 66, LIST - 70, 36), 22, 0xffffff, heading);
        if self.steam {
            let add = Rect(MAIN_X + 268, 70, 26, 26);
            let on = self.zone(add, Steam);
            p.round(
                add,
                if on {
                    0x4d5561
                } else {
                    mix(0x67707b, 0x23262e, 0.75)
                },
                3,
            );
            p.icon(
                add.0 + 13,
                add.1 + 13,
                Icon::Friends,
                0xdcdedf,
                if on {
                    0x4d5561
                } else {
                    mix(0x67707b, 0x23262e, 0.75)
                },
            );
        }
        for (i, icon) in [Icon::Friends, Icon::Bell, Icon::Play]
            .into_iter()
            .enumerate()
        {
            let r = Rect(MAIN_X + 10 + i as i32 * 46, 102, 40, 32);
            let on = self.zone(r, FriendsFilter(i));
            if on {
                p.shade(r, 0xffffff, 0.15, 4);
            }
            let ink = if on || i == self.friends_filter {
                0xffffff
            } else {
                0x67707b
            };
            p.icon(r.0 + 20, r.1 + 16, icon, ink, 0x23262e);
        }
        if friends.is_empty() {
            return self.empty(p, pane, Icon::Friends, "Nobody here right now");
        }
        let chosen = self.selected_friend.min(friends.len() - 1);
        enum Line {
            Group(&'static str, usize),
            Friend(usize),
        }
        let mut lines = vec![];
        let (playing, online) = (
            friends.iter().filter(|r| is_playing(&r.detail)).count(),
            friends
                .iter()
                .filter(|r| !is_playing(&r.detail) && r.active)
                .count(),
        );
        for (name, from, n) in [
            ("In Game", 0, playing),
            ("Online Friends", playing, online),
            (
                "Offline",
                playing + online,
                friends.len() - playing - online,
            ),
        ] {
            if n > 0 {
                lines.push(Line::Group(name, n));
                lines.extend((from..from + n).map(Line::Friend));
            }
        }
        let area = Rect(MAIN_X, 140, LIST - 8, SURFACE - 140);
        self.list(p, area, 44, lines.len(), |this, i, y| match lines[i] {
            Line::Group(name, n) => {
                let count = format!("( {n} )");
                if name == "In Game" {
                    p.shade(Rect(area.0, y + 4, area.2, 29), 0xffffff, 0.15, 0);
                }
                p.label(
                    Rect(area.0 + 16, y + 8, 180, 20),
                    14,
                    if name == "In Game" {
                        0xffffff
                    } else {
                        0xc5d6d4
                    },
                    name,
                );
                let x = area.0 + 16 + p.width(14, false, name) + 6;
                p.label(
                    Rect(x, y + 9, 60, 18),
                    12,
                    if name == "In Game" { 0x73c257 } else { MUTED },
                    &count,
                );
            }
            Line::Friend(i) => {
                let (r, row) = (Rect(area.0, y, area.2, 44), &friends[i]);
                let on = this.zone(r, SelectFriend(i));
                if on || i == chosen {
                    p.shade(r, 0xacb2c9, 0.14, 0);
                }
                this.avatar(p, Rect(r.0 + 17, r.1 + 6, 31, 31), row);
                let (name, sub) = if is_playing(&row.detail) {
                    (0xc2ffb3, GREEN)
                } else if row.active {
                    (0xb3dfff, 0x4cb4ff)
                } else {
                    (0xb8bcbf, MUTED)
                };
                let size = if is_playing(&row.detail) { 16 } else { 15 };
                p.label(
                    Rect(r.0 + 60, r.1 + 2, r.2 - 66, 20),
                    size,
                    name,
                    &row.title,
                );
                p.label(Rect(r.0 + 60, r.1 + 21, r.2 - 66, 16), 12, sub, &row.detail);
            }
        });

        let f = &friends[chosen];
        let head = Rect(pane.0, pane.1, pane.2, 56);
        p.block(head, 0x1b2027);
        p.block(Rect(head.0, head.1, 3, head.3), BLUE);
        self.avatar(p, Rect(head.0 + 14, head.1 + 10, 36, 36), f);
        p.title(
            Rect(head.0 + 62, head.1 + 9, head.2 - 200, 20),
            15,
            LIGHT,
            &f.title,
        );
        let text = if is_playing(&f.detail) {
            format!("In-Game · {}", f.detail)
        } else {
            f.detail.clone()
        };
        p.label(
            Rect(head.0 + 62, head.1 + 30, head.2 - 200, 18),
            12,
            presence(f),
            &text,
        );
        // Steam's "more" and "invite" buttons, both of which open its chat.
        let steam = self.steam;
        for (i, icon) in [Icon::Menu, Icon::Friends].into_iter().enumerate() {
            if !steam {
                break;
            }
            let r = Rect(head.right() - 108 + i as i32 * 52, head.1 + 12, 44, 32);
            let on = self.zone(r, Steam);
            p.round(r, if on { FOCUS } else { RAISED }, 2);
            p.icon(
                r.0 + 22,
                r.1 + 16,
                icon,
                if on { INK } else { LIGHT },
                RAISED,
            );
        }
        // The panel cannot read the chat's history: it says so, rather than draw one.
        let empty = Rect(pane.0, pane.1 + 200, pane.2, 22);
        p.put(
            empty,
            13,
            DIM,
            false,
            Align::Center,
            "Messages are read in Steam's chat",
        );
        let bar = Rect(pane.0, SURFACE - 52, pane.2, 52);
        let on = steam && self.zone(bar, Steam);
        p.block(bar, if on { RAISED } else { 0x171b21 });
        p.put(
            bar,
            12,
            if on { LIGHT } else { SUB },
            false,
            Align::Center,
            "Hold Y to send a quick message",
        );
        p.icon(
            bar.right() - 30,
            bar.1 + 26,
            Icon::Next,
            if on { LIGHT } else { DIM },
            CARD,
        );
    }

    /// Steam's Downloads page (measured 2026-12-14): the download under way fills the top down to a line at y 240,
    /// then "Up Next" and what waits for later, each under its own heading.
    pub(super) fn downloads_page(&mut self, p: &Pen) {
        // 2026-12-15, after Pier's screenshot of the web copy's Downloads: no buttons in the bar; a band with the game's
        // picture fading into the page on the left and, on the right, NETWORK, PEAK and DISK USAGE, "Downloading data"
        // with the bytes and a blue bar, "Installing files" with the percent and a green bar, the time left and a blue
        // pause square; then Up Next (with AUTO-UPDATES ENABLED) and Completed (with Clear All), no Remove buttons.
        let rows: Vec<Row> = self
            .rows
            .iter()
            .filter(|r| r.key != "overview")
            .cloned()
            .collect();
        let figures: Vec<u64> = self
            .rows
            .iter()
            .find(|r| r.key == "overview")
            .map(|r| r.saved.split(' ').filter_map(|n| n.parse().ok()).collect())
            .unwrap_or_default();
        let figure = |i: usize| figures.get(i).copied().unwrap_or(0);
        let bytes = |r: &Row| {
            let n: Vec<u64> = r.saved.split(' ').filter_map(|n| n.parse().ok()).collect();
            (
                n.first().copied().unwrap_or(0),
                n.get(1).copied().unwrap_or(0),
                n.get(2).copied().unwrap_or(0),
            )
        };
        let time = now();
        let live = rows
            .iter()
            .position(|r| matches!(r.key.as_str(), "active" | "paused"));
        if let Some(row) = live.map(|i| &rows[i]) {
            let art = Rect(MAIN_X, TOPBAR_H, 440, 236);
            self.game_art(p, art, row.app, &row.title);
            // the picture runs out into the page
            for i in 0..24 {
                p.shade(
                    Rect(art.right() - 192 + i * 8, art.1, 8, art.3),
                    SURFACE2,
                    (i + 1) as f64 / 24.,
                    0,
                );
            }
            p.shade(art, SURFACE2, 0.25, 0);
            let x = 556;
            let w = RIGHT - x;
            let third = w / 3;
            let rate = |b: u64| format!("{:.1} MB/s", b as f64 / 1e6);
            for (i, (name, b)) in [
                ("NETWORK", figure(0)),
                ("PEAK", figure(1)),
                ("DISK USAGE", figure(2)),
            ]
            .into_iter()
            .enumerate()
            {
                let fx = x + i as i32 * third;
                if i < 2 {
                    for (k, h) in [5, 9, 12].into_iter().enumerate() {
                        p.block(Rect(fx + k as i32 * 3, 70 - h, 2, h), BLUE);
                    }
                } else {
                    p.block(Rect(fx, 63, 10, 2), GREEN);
                }
                p.title(Rect(fx + 16, 56, third - 16, 14), 9, 0xb8bcbf, name);
                p.title(Rect(fx + 16, 71, third - 16, 16), 11, 0xffffff, &rate(b));
            }
            let (got, total, _) = bytes(row);
            p.title(
                Rect(x, 108, w - 140, 18),
                11,
                0xffffff,
                if row.active {
                    "Downloading data"
                } else {
                    "Paused"
                },
            );
            if total > 0 {
                let text = format!("{} / {}", gb(got), gb(total));
                p.put(
                    Rect(RIGHT - 220, 108, 200, 18),
                    11,
                    0xffffff,
                    true,
                    Align::Right,
                    &text,
                );
                p.icon_sized(RIGHT - 7, 117, 13, Icon::Downloads, 0xffffff, BG);
            }
            let share = |n: u64, of: u64| {
                if of == 0 {
                    0
                } else {
                    (w as u64 * n.min(of) / of) as i32
                }
            };
            p.block(Rect(x, 128, w, 3), 0x3d4450);
            p.block(
                Rect(
                    x,
                    128,
                    share(got, total.max(1)).max(if total == 0 {
                        w * row.time as i32 / 100
                    } else {
                        0
                    }),
                    3,
                ),
                BLUE,
            );
            p.title(Rect(x, 144, w - 60, 18), 11, 0xffffff, "Installing files");
            p.put(
                Rect(RIGHT - 60, 144, 60, 18),
                11,
                0xdcdedf,
                true,
                Align::Right,
                &format!("{}%", row.time),
            );
            p.block(Rect(x, 164, w, 3), 0x3d4450);
            p.block(Rect(x, 164, w * row.time as i32 / 100, 3), GREEN);
            let left = figure(3);
            if left > 0 && row.active {
                let text = format!("Estimated {:02}:{:02} remaining", left / 60, left % 60);
                p.label(Rect(x, 190, w - 60, 16), 11, 0xdcdedf, &text);
            }
            let pause = Rect(RIGHT - 34, 178, 34, 34);
            let cmd = if row.active {
                Transfer("pause", 0)
            } else {
                Transfer("resume", 0)
            };
            let on = self.zone(pause, cmd);
            p.block(pause, if on { 0x47b4ff } else { BLUE });
            if row.active {
                p.block(Rect(pause.0 + 11, pause.1 + 10, 4, 14), 0xffffff);
                p.block(Rect(pause.0 + 19, pause.1 + 10, 4, 14), 0xffffff);
            } else {
                p.icon(pause.0 + 17, pause.1 + 17, Icon::Play, 0xffffff, BLUE);
            }
        }

        // Headings and rows share one pitch, so the whole lower half scrolls as one list.
        enum Item {
            Head(&'static str, usize),
            Nothing,
            Game(usize, bool),
        }
        let mut items = Vec::new();
        for (name, keys) in [
            ("Up Next", &["queued"][..]),
            ("Scheduled", &["stopped", "later"]),
            ("Completed", &["done"]),
        ] {
            let these: Vec<usize> = (0..rows.len())
                .filter(|&i| keys.contains(&rows[i].key.as_str()))
                .collect();
            if these.is_empty() && name != "Up Next" {
                continue;
            }
            items.push(Item::Head(name, these.len()));
            if these.is_empty() {
                items.push(Item::Nothing);
            }
            items.extend(
                these
                    .into_iter()
                    .enumerate()
                    .map(|(k, i)| Item::Game(i, k == 0)),
            );
        }
        let area = Rect(LEFT - 4, 248, RIGHT - LEFT + 8, SURFACE - 248);
        self.list(p, area, 72, items.len(), |this, i, y| match items[i] {
            Item::Head(name, n) => {
                p.medium(Rect(LEFT - 4, y + 12, 220, 30), 20, 0xffffff, name);
                let x = LEFT - 4 + p.width(20, false, name) + 8;
                let count = format!("({n})");
                p.label(Rect(x, y + 18, 70, 24), 15, MUTED, &count);
                let from = x + p.width(15, false, &count) + 12;
                let mut to = RIGHT;
                if name == "Up Next" {
                    let note = "AUTO-UPDATES ENABLED";
                    let nw = p.width(11, true, note);
                    p.title(Rect(RIGHT - nw, y + 20, nw + 2, 16), 11, MUTED, note);
                    to = RIGHT - nw - 12;
                } else if name == "Completed" {
                    let b = Rect(RIGHT - 160, y + 8, 160, 40);
                    let on = this.zone(b, Transfer("clear", 0));
                    p.block(b, if on { 0x67707b } else { 0x3d4450 });
                    p.put(b, 16, 0xffffff, false, Align::Center, "Clear All");
                    to = b.0 - 10;
                }
                p.shade(Rect(from, y + 28, to - from, 1), 0x67707b, 0.6, 0);
            }
            Item::Nothing => {
                let r = Rect(LEFT - 4, y + 4, area.2, 22);
                p.label(
                    r,
                    15,
                    mix(0xffffff, SURFACE2, 0.5),
                    "There are no downloads in the queue",
                );
            }
            Item::Game(at, first) => {
                let (r, row) = (Rect(LEFT - 4, y, area.2, 72), &rows[at]);
                this.game_art(p, Rect(r.0, r.1 + 4, 136, 64), row.app, &row.title);
                let (got, total, done_at) = bytes(row);
                let mut right = r.right();
                if row.key == "done" {
                    let when = if done_at > 0 {
                        format!("COMPLETED: {}", when_done(done_at, time))
                    } else {
                        "COMPLETED".into()
                    };
                    p.put(
                        Rect(right - 260, r.1 + 26, 236, 18),
                        11,
                        MUTED,
                        true,
                        Align::Right,
                        &when,
                    );
                } else {
                    // Steam's one square button that starts it now; the first in line is marked NEXT
                    right -= 36;
                    this.knob(
                        p,
                        Rect(right, r.1 + 18, 36, 36),
                        Icon::Downloads,
                        Transfer("now", row.app),
                    );
                    right -= 8;
                    if first && row.key == "queued" {
                        let nw = p.width(11, true, "NEXT");
                        p.title(
                            Rect(right - nw - 16, r.1 + 28, nw + 2, 16),
                            11,
                            MUTED,
                            "NEXT",
                        );
                        right -= nw + 24;
                    }
                }
                let w = right - r.0 - 160;
                p.label(Rect(r.0 + 160, r.1 + 12, w, 24), 18, 0xffffff, &row.title);
                let line = match (row.key.as_str(), total) {
                    ("done", t) if t > 0 => format!("{} / {} DOWNLOADED", gb(got.max(t)), gb(t)),
                    (_, t) if t > 0 => gb(t),
                    _ => row.detail.to_uppercase(),
                };
                p.title(Rect(r.0 + 160, r.1 + 42, w, 14), 11, MUTED, &line);
            }
        });
    }

    /// A line with a picture on the left, a title, and a small text under it.
    fn line(&self, p: &Pen, r: Rect, on: bool, lead: i32, title: &str, text: &str, ink: u32) {
        p.title(
            Rect(r.0 + lead, r.1 + 14, r.2 - lead - 60, 24),
            16,
            LIGHT,
            title,
        );
        p.label(
            Rect(r.0 + lead, r.1 + 41, r.2 - lead - 60, 20),
            13,
            ink,
            text,
        );
        p.icon(r.right() - 28, r.1 + r.3 / 2, Icon::Next, DIM, PANEL);
        if on {
            self.ring(p, r);
        }
    }
    pub(super) fn post_line(&mut self, p: &Pen, y: i32, post: &crate::news::Post, time: u64) {
        let r = Rect(LEFT, y, AREA.2, 72);
        let on = self.zone(r, Go(View::Article(post.gid)));
        p.round(r, PANEL, 2);
        p.outline(r, BORDER, 2, 1);
        let game = self.game_title(post.id);
        self.game_art(p, Rect(r.0 + 8, r.1 + 8, 120, 56), post.id, &game);
        self.line(
            p,
            r,
            on,
            144,
            &post.title,
            &format!("{game}  ·  {}", ago(post.time, time)),
            SUB,
        );
    }
    pub(super) fn news_page(&mut self, p: &Pen) {
        let (posts, time) = (unique(&self.posts), now());
        if posts.is_empty() {
            return self.empty(p, AREA, Icon::News, "No news from your games yet");
        }
        self.list(p, AREA, 84, posts.len(), |this, i, y| {
            this.post_line(p, y, &posts[i], time)
        });
    }
    /// Steam's own notifications, as it keeps them in the account.
    pub(super) fn notifications_page(&mut self, p: &Pen) {
        let mut buttons = vec![(Icon::Refresh, "Refresh", RefreshPage)];
        if self.rows.iter().any(|r| r.active) {
            buttons.push((Icon::Bell, "Mark all as read", ReadAll));
        }
        self.actions(p, &buttons);
        if self.rows.is_empty() {
            return self.empty(p, AREA, Icon::Bell, "No notifications");
        }
        let (rows, time) = (self.rows.clone(), now());
        self.list(p, AREA, 84, rows.len(), |this, i, y| {
            let (r, row) = (Rect(LEFT, y, AREA.2, 76), &rows[i]);
            let to = match row.saved.as_str() {
                "friend" | "comment" => Some(View::Friends),
                "download" => Some(View::Downloads),
                _ if this.catalog.iter().any(|g| g.id == row.app) => Some(View::Game(row.app)),
                "sale" => Some(View::Store),
                _ => None,
            };
            let on = to.is_some_and(|to| this.zone(r, Go(to)));
            p.round(r, PANEL, 2);
            p.outline(r, BORDER, 2, 1);
            let face = matches!(row.saved.as_str(), "friend" | "comment" | "gift");
            let art = if face {
                Rect(r.0 + 42, r.1 + 10, 56, 56)
            } else {
                Rect(r.0 + 10, r.1 + 10, 120, 56)
            };
            if !matches!(this.photo(p, art, &row.key), Art::Ready(_)) {
                let icon = match row.saved.as_str() {
                    "sale" => Icon::Store,
                    "download" => Icon::Downloads,
                    "friend" | "comment" => Icon::Friends,
                    _ => Icon::Bell,
                };
                p.icon(art.0 + art.2 / 2, art.1 + art.3 / 2, icon, SUB, CARD);
            }
            let text = if row.detail.is_empty() {
                ago(row.time, time)
            } else {
                format!("{}  ·  {}", row.detail, ago(row.time, time))
            };
            let ink = if row.active { LIGHT } else { SUB };
            p.title(
                Rect(r.0 + 150, r.1 + 14, r.2 - 210, 24),
                16,
                ink,
                &row.title,
            );
            p.label(Rect(r.0 + 150, r.1 + 41, r.2 - 210, 20), 13, SUB, &text);
            if row.active {
                p.circle(r.right() - 24, r.1 + 38, 5, BLUE);
            }
            if on {
                this.ring(p, r);
            }
        });
    }
    pub(super) fn article_page(&mut self, p: &Pen, gid: u64) {
        let Some(post) = self.posts.iter().find(|post| post.gid == gid).cloned() else {
            return self.empty(p, AREA, Icon::News, "This news is gone");
        };
        let (game, id) = (self.game_title(post.id), post.id);
        let r = Rect(LEFT, 66, 368, 172);
        let art = self.covers.game(id, r.2, r.3);
        self.glow(p, &art);
        self.game_art(p, r, id, &game);
        let x = r.right() + 28;
        p.label(
            Rect(x, 72, RIGHT - x, 22),
            14,
            SUB,
            &format!("{game}  ·  {}", ago(post.time, now())),
        );
        p.wrap(Rect(x, 102, RIGHT - x, 80), 22, LIGHT, 32, 2, &post.title);
        self.button(
            p,
            Rect(x, 192, 180, 46),
            Look::Plain,
            Some(Icon::Library),
            "Open game",
            Go(View::Game(id)),
        );
        let text = if post.summary.is_empty() {
            "Steam gives no summary for this one."
        } else {
            &post.summary
        };
        p.wrap(
            Rect(LEFT, 264, RIGHT - LEFT, 250),
            17,
            0xc6d0db,
            29,
            8,
            text,
        );
    }

    /// Steam's Media: the pictures edge to edge in three columns, or a grey card that says what goes there
    /// (measured 2026-12-14). Its second half offers game recordings, which the headset has none of.
    pub(super) fn media_page(&mut self, p: &Pen) {
        let n = self.shots.len();
        if n == 0 {
            self.set_scroll_max(0.0);
            p.block(Rect(MAIN_X, 43, MAIN_W, SURFACE - 43), RAISED);
            let width = 720;
            let x = MAIN_X + (MAIN_W - width) / 2;
            for (y, line) in [
                (
                    83,
                    "Here's where you'll find the screenshots, clips, and game",
                ),
                (114, "recordings you've taken in game."),
            ] {
                p.put(
                    Rect(x - 20, y, width + 40, 31),
                    24,
                    0xdcdedf,
                    true,
                    Align::Center,
                    line,
                );
            }
            let about = "Screenshots you take while in game show up here.";
            p.put(
                Rect(x, 169, width, 16),
                14,
                0xb8bcbf,
                false,
                Align::Center,
                about,
            );
            p.block(Rect(MAIN_X + 47, 209, 855, 1), 0x353842);
            return;
        }
        let area = Rect(MAIN_X + 4, 44, MAIN_W - 8, SURFACE - 44);
        self.list(p, area, 179, n.div_ceil(3), |this, row, y| {
            for col in 0..3.min(n - row * 3) {
                let i = row * 3 + col;
                let r = Rect(area.0 + col as i32 * 314, y, 312, 175);
                let on = this.zone(r, Go(View::Shot(i)));
                let path = this.shots[i].2.clone();
                let art = this.covers.file(&path, r.2, r.3);
                this.picture(p, r, &art);
                // 2026-12-15, after the web copy: each picture carries its game's name and what it is
                for k in 0..8 {
                    p.shade(
                        Rect(r.0, r.bottom() - 48 + k * 6, r.2, 6),
                        0x000000,
                        0.08 * (k + 1) as f64,
                        0,
                    );
                }
                let game = this.game_title(this.shots[i].0);
                p.title(
                    Rect(r.0 + 10, r.bottom() - 38, r.2 - 20, 18),
                    14,
                    0xffffff,
                    &game,
                );
                p.label(
                    Rect(r.0 + 10, r.bottom() - 19, r.2 - 20, 15),
                    12,
                    0xb8bcbf,
                    "Screenshot",
                );
                if on {
                    p.outline(r, FOCUS, 2, 2);
                }
            }
        });
    }
    pub(super) fn shot_page(&mut self, p: &Pen, i: usize) {
        let Some((id, _, path)) = self.shots.get(i).cloned() else {
            return self.empty(p, AREA, Icon::Media, "This screenshot is gone");
        };
        let r = Rect(LEFT + 72, 66, 776, 436);
        let art = self.covers.file(&path, r.2, r.3);
        if !self.picture(p, r, &art) {
            p.icon(r.0 + r.2 / 2, r.1 + r.3 / 2, Icon::Media, DIM, CARD);
        }
        for (x, icon, to) in [
            (LEFT + 8, Icon::Back, i.checked_sub(1)),
            (RIGHT - 52, Icon::Next, Some(i + 1)),
        ] {
            if let Some(to) = to.filter(|to| *to < self.shots.len()) {
                self.knob(p, Rect(x, 262, 44, 44), icon, ShowShot(to));
            }
        }
        let title = self
            .catalog
            .iter()
            .find(|g: &&Game| g.id == id)
            .map_or("Screenshot", |g| &g.title);
        let text = format!("{title}  ·  {} of {}", i + 1, self.shots.len());
        p.put(
            Rect(r.0, 506, r.2, 22),
            14,
            SUB,
            false,
            Align::Center,
            &text,
        );
    }
}
/// Steam's sizes in the downloads: "11.5 GB", "640 MB".
fn gb(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{:.0} MB", bytes as f64 / 1e6)
    }
}
/// "TODAY 4:30 PM", "YESTERDAY", or the number of days.
fn when_done(at: u64, now: u64) -> String {
    match now / 86_400 - at.min(now) / 86_400 {
        0 => format!("TODAY {}", crate::clock_at(at as i64)),
        1 => "YESTERDAY".into(),
        d => format!("{d} DAYS AGO"),
    }
}
