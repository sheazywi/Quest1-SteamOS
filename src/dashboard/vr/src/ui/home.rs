//! The first page: the recent games, then what is new, the friends, and the store's picks.
use super::*;
use crate::{art::Art, library::Game};
use games::ways;
use kit::{Look, is_playing, presence};

// Measured on Steam's own dashboard at 1024x608: the row of recent games starts at y 108, is 253 high, its first
// cover 442x253 (430x201 art), the others 146 wide (134x201 art); the tabs sit at y 399, their text 12 px bold.
const CARDS: i32 = 108; // the Recent Games row
const CARD_H: i32 = 253;
const FIRST: i32 = 442;
const NEXT: i32 = 146;
const TABS_Y: i32 = 391;
const BELOW: i32 = 430; // what the active tab shows

// Two posts of the same app can share a gid.
pub(super) fn unique(posts: &[crate::news::Post]) -> Vec<crate::news::Post> {
    let mut seen = std::collections::HashSet::new();
    posts.iter().filter(|p| seen.insert(p.gid)).cloned().collect()
}
pub(super) fn ago(then: u64, now: u64) -> String {
    let s = |n: u64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match now.saturating_sub(then) {
        _ if then == 0 => "Steam news".into(),
        d if d < 3600 => s((d / 60).max(1), "minute"),
        d if d < 86_400 => s(d / 3600, "hour"),
        d if d < 60 * 86_400 => s(d / 86_400, "day"),
        d if d < 730 * 86_400 => s(d / (30 * 86_400), "month"),
        d => s(d / (365 * 86_400), "year"),
    }
}
pub(super) fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
pub(super) fn played(minutes: u64) -> String {
    match minutes {
        0 => "Not played yet".into(),
        m if m < 60 => format!("{m} min played"),
        m => format!("{:.1} h played", m as f64 / 60.),
    }
}
pub(super) fn place(g: &Game) -> &'static str {
    match (g.installed, g.pc) {
        (true, true) => "On this headset and your PC",
        (true, _) => "On this headset",
        (_, true) => "On your PC",
        _ => "Not installed",
    }
}
/// The store writes "-40%  ·  $11.99": the discount, then the price.
fn sale(row: &Row) -> (&str, &str) {
    row.detail.split_once("  ·  ").unwrap_or(("", &row.detail))
}
/// Playing first, then online, then the rest, each with its place in the list it came from.
pub(super) fn in_order(rows: &[Row]) -> Vec<(usize, Row)> {
    let mut out: Vec<_> = rows.iter().cloned().enumerate().collect();
    out.sort_by_key(|(_, r)| (!is_playing(&r.detail), !r.active));
    out
}

impl Panel {
    /// The page is lit by the picture at its top, as SteamOS lights its home.
    pub(super) fn glow(&mut self, p: &Pen, art: &Art) {
        if let Art::Ready(picture) = art {
            self.tint = picture.tint;
        }
        if self.tint != 0 {
            p.clip(Rect(MAIN_X + 1, TOPBAR_H + 1, MAIN_W - 2, 276), || {
                p.fade(Rect(MAIN_X + 1, TOPBAR_H + 1, MAIN_W - 2, 276), self.tint, 0.30, 0)
            });
        }
    }
    pub(super) fn home_page(&mut self, p: &Pen) {
        let n = self.catalog.len() as i32;
        let clip = Rect(LEFT - 4, CARDS - 4, W as i32 - LEFT + 4, CARD_H + 8);
        let width = if n == 0 { 0 } else { FIRST + (n - 1) * NEXT };
        let scroll = self.set_scroll_max((width - (RIGHT - LEFT)).max(0) as f32);
        let spot = |i: i32| {
            if i == 0 {
                Rect(LEFT - scroll, CARDS, FIRST, CARD_H)
            } else {
                Rect(LEFT + FIRST + (i - 1) * NEXT - scroll, CARDS, NEXT, CARD_H)
            }
        };
        let seen: Vec<(i32, Rect)> =
            (0..n).map(|i| (i, spot(i))).filter(|(_, r)| r.intersect(clip).is_some()).collect();
        // The line under the row is about the game pointed at last, or the first in sight.
        if let Some((i, _)) = seen.iter().find(|(_, r)| self.hover.is_some() && self.hover == r.intersect(clip)) {
            self.chosen = self.catalog[*i as usize].id;
        }
        let chosen = seen
            .iter()
            .find(|(i, _)| self.catalog[*i as usize].id == self.chosen)
            .or_else(|| seen.iter().find(|(_, r)| r.0 >= LEFT - 8))
            .copied();
        if let Some((i, r)) = chosen {
            let art = self.covers.game(self.catalog[i as usize].id, r.2, r.3);
            self.glow(p, &art);
        }
        p.title(Rect(LEFT, 58, 420, 30), 22, 0xffffff, "Recent Games");
        self.with_clip(p, clip, |this| {
            for &(i, r) in &seen {
                let g = this.catalog[i as usize].clone();
                // The art 430x201 (small cards 134x201) carries Steam's blue underline at its bottom edge; the
                // game's name and playtime sit under it, on the page.
                let art = Rect(r.0, r.1, r.2 - 12, 201);
                let on = this.zone(r, Go(View::Game(g.id)));
                this.game_art(p, art, g.id, &g.title);
                p.block(Rect(art.0, art.bottom() - 3, art.2, 3), BLUE);
                if on {
                    this.ring(p, art);
                }
            }
        });
        if let Some((i, _)) = chosen {
            let g = self.catalog[i as usize].clone();
            p.title(Rect(LEFT, CARDS + 208, 700, 22), 16, 0xffffff, &g.title);
            // SteamOS green ▶ play triangle + the playtime, white at 50 %, uppercase 12 px bold (measured).
            let meta = if g.recent > 0 {
                format!("LAST TWO WEEKS: {} MIN", g.recent)
            } else if g.minutes > 0 {
                format!("PLAYED {:.1} HRS  ·  {}", g.minutes as f64 / 60., place(&g).to_uppercase())
            } else {
                place(&g).to_uppercase()
            };
            p.put(Rect(LEFT, CARDS + 234, 10, 16), 9, GREEN, true, Align::Left, "▶");
            p.spaced(Rect(LEFT + 14, CARDS + 234, 620, 16), 12, mix(0xffffff, SURFACE2, 0.45), 1, Align::Left, &meta);
            let mut right = RIGHT;
            for (look, icon, text, action) in ways(&g) {
                right -= 160;
                self.button(p, Rect(right, CARDS + 203, 160, 34), look, Some(icon), text, Run(action));
                right -= 8;
            }
        } else {
            let text = if self.status.is_empty() {
                "No games yet. Sign in to Steam to see your library."
            } else {
                self.status
            };
            p.round(Rect(LEFT, CARDS, RIGHT - LEFT, CARD_H), PANEL, 3);
            p.put(Rect(LEFT, CARDS + 36, RIGHT - LEFT, 36), 16, SUB, false, Align::Center, text);
            let r = Rect(448, CARDS + 86, 188, 40);
            self.button(p, r, Look::Plain, Some(Icon::Library), "Library", Go(View::Library));
        }

        // Centered SteamOS tab bar with < and > chevrons on the edges (image.webp / image1.webp / image2.webp)
        let prev_r = Rect(LEFT, TABS_Y, 28, 28);
        if self.scroll_target > 1.0 {
            let on = self.zone(prev_r, Turn(false));
            p.icon(prev_r.0 + 14, prev_r.1 + 14, Icon::Prev, if on { LIGHT } else { SUB }, BG);
        } else {
            p.icon(prev_r.0 + 14, prev_r.1 + 14, Icon::Prev, 0x3b434f, BG);
        }
        let next_r = Rect(RIGHT - 28, TABS_Y, 28, 28);
        if self.scroll_target + 1.0 < self.scroll_max {
            let on = self.zone(next_r, Turn(true));
            p.icon(next_r.0 + 14, next_r.1 + 14, Icon::Next, if on { LIGHT } else { SUB }, BG);
        } else {
            p.icon(next_r.0 + 14, next_r.1 + 14, Icon::Next, 0x3b434f, BG);
        }

        let playing = self.home_friends.iter().filter(|r| is_playing(&r.detail)).count();
        // Measured: the tab labels are 12 px bold, UPPERCASE (CSS text-transform) and tracked 0.5 px; the one a page
        // is on is a #303439 pill with white text, the others plain white text on the page.
        let w0 = p.width(12, true, "WHAT'S NEW") + 30;
        let badge_txt = if playing > 0 { playing.to_string() } else { String::new() };
        let badge = if playing > 0 { p.width(11, true, &badge_txt) + 16 } else { 0 };
        let w1 = p.width(12, true, "FRIENDS") + 24 + if badge > 0 { badge + 6 } else { 0 };
        let w2 = p.width(12, true, "RECOMMENDED") + 24;
        let total_w = w0 + 8 + w1 + 8 + w2;
        let mut tx = MAIN_X + (MAIN_W - total_w) / 2;
        let pill = 28;

        // Tab 0: WHAT'S NEW
        let r0 = Rect(tx, TABS_Y, w0, pill);
        let on0 = self.zone(r0, HomeTab(0));
        if on0 || self.home_tab == 0 {
            p.round(r0, if on0 { 0x40464d } else { PILL_ON }, pill / 2);
        }
        p.spaced(
            Rect(r0.0 + 15, r0.1, r0.2 - 22, r0.3),
            12,
            0xffffff,
            1,
            Align::Left,
            "WHAT'S NEW",
        );
        tx += w0 + 8;

        // Tab 1: FRIENDS [4]
        let r1 = Rect(tx, TABS_Y, w1, pill);
        let on1 = self.zone(r1, HomeTab(1));
        if on1 || self.home_tab == 1 {
            p.round(r1, if on1 { 0x40464d } else { PILL_ON }, pill / 2);
        }
        let f_w = p.width(12, true, "FRIENDS");
        p.spaced(Rect(r1.0 + 12, r1.1, f_w + 6, r1.3), 12, 0xffffff, 1, Align::Left, "FRIENDS");
        if playing > 0 {
            let br = Rect(r1.0 + 12 + f_w + 8, r1.1 + 7, badge, 16);
            p.round(br, PLAY, 8);
            p.put(br, 11, 0xffffff, true, Align::Center, &badge_txt);
        }
        tx += w1 + 8;

        // Tab 2: RECOMMENDED
        let r2 = Rect(tx, TABS_Y, w2, pill);
        let on2 = self.zone(r2, HomeTab(2));
        if on2 || self.home_tab == 2 {
            p.round(r2, if on2 { 0x40464d } else { PILL_ON }, pill / 2);
        }
        p.spaced(r2, 12, 0xffffff, 1, Align::Center, "RECOMMENDED");

        match self.home_tab {
            1 => self.home_friends_tab(p),
            2 => self.home_store(p),
            _ => self.home_news(p),
        }
    }
    fn home_news(&mut self, p: &Pen) {
        let posts = unique(&self.posts);
        if posts.is_empty() {
            return self.home_none(p, Icon::News, "No news from your games yet");
        }
        let time = now();
        for (i, post) in posts.iter().take(4).enumerate() {
            let x = LEFT + i as i32 * 233;
            // SteamOS puts the date label ABOVE the card, then sharp 16:9 art, then an attached dark caption strip
            p.label(Rect(x, BELOW, 221, 16), 11, SUB, &ago(post.time, time));
            let art_r = Rect(x, BELOW + 18, 221, 110);
            let card_r = Rect(x, BELOW + 18, 221, 152);
            let on = self.zone(card_r, Go(View::Article(post.gid)));
            let game = self.game_title(post.id);
            self.game_art(p, art_r, post.id, &game);
            let foot = Rect(x, art_r.bottom(), 221, 42);
            p.block(foot, CARD);
            p.wrap(Rect(foot.0 + 8, foot.1 + 4, foot.2 - 16, 34), 12, LIGHT, 16, 2, &post.title);
            if on {
                p.outline(card_r, FOCUS, 2, 2);
            }
        }
    }
    pub(super) fn game_title(&self, id: u32) -> String {
        self.catalog.iter().find(|g| g.id == id).map_or_else(|| "Steam".into(), |g| g.title.clone())
    }
    fn home_none(&mut self, p: &Pen, icon: Icon, text: &str) {
        let r = Rect(LEFT, BELOW + 12, RIGHT - LEFT, 152);
        p.round(r, PANEL, 3);
        p.icon(r.0 + r.2 / 2, r.1 + 54, icon, SUB, PANEL);
        p.put(Rect(r.0, r.1 + 78, r.2, 30), 15, SUB, false, Align::Center, text);
    }
    fn home_friends_tab(&mut self, p: &Pen) {
        let friends = in_order(&self.home_friends);
        if friends.is_empty() {
            return self.home_none(p, Icon::Friends, "Your friends show up here once Steam is signed in");
        }
        // Matches image1.webp: "Favorites" compact row + "N friends are playing now" wide game cards
        p.title(Rect(LEFT, BELOW, 220, 18), 13, LIGHT, "Favorites");
        for (i, (_, row)) in friends.iter().take(6).enumerate() {
            let r = Rect(LEFT + i as i32 * 155, BELOW + 22, 147, 42);
            let on = self.zone(r, Go(View::Friends));
            p.round(r, CARD, 2);
            self.avatar(p, Rect(r.0 + 6, r.1 + 6, 30, 30), row);
            p.title(Rect(r.0 + 44, r.1 + 6, r.2 - 50, 15), 12, LIGHT, &row.title);
            p.label(Rect(r.0 + 44, r.1 + 22, r.2 - 50, 14), 10, presence(row), &row.detail);
            if on {
                p.outline(r, FOCUS, 2, 2);
            }
        }
        let playing: Vec<&Row> = friends.iter().map(|(_, r)| r).filter(|r| is_playing(&r.detail)).collect();
        let heading = if playing.is_empty() {
            "Friends online".into()
        } else {
            format!("{} {} playing now", playing.len(), if playing.len() == 1 { "friend is" } else { "friends are" })
        };
        p.title(Rect(LEFT, BELOW + 74, 340, 18), 13, LIGHT, &heading);
        let cards: Vec<&Row> = if playing.is_empty() {
            friends.iter().map(|(_, r)| r).take(3).collect()
        } else {
            playing.into_iter().take(3).collect()
        };
        for (i, row) in cards.iter().enumerate() {
            let r = Rect(LEFT + i as i32 * 310, BELOW + 96, 300, 94);
            let on = self.zone(r, Go(View::Friends));
            p.round(r, 0x202630, 2);
            let game = self.catalog.iter().find(|g| g.title.eq_ignore_ascii_case(&row.detail)).cloned();
            if let Some(g) = game {
                self.game_art(p, Rect(r.0 + 6, r.1 + 6, 56, 82), g.id, &g.title);
                p.title(Rect(r.0 + 72, r.1 + 8, r.2 - 80, 18), 13, LIGHT, &g.title);
                p.label(Rect(r.0 + 72, r.1 + 26, r.2 - 80, 15), 11, GREEN, "1 Friend Playing");
                self.avatar(p, Rect(r.0 + 72, r.1 + 45, 22, 22), row);
                p.title(Rect(r.0 + 100, r.1 + 48, r.2 - 108, 16), 12, GREEN, &row.title);
                p.label(Rect(r.0 + 72, r.1 + 72, r.2 - 80, 14), 10, SUB, "In library");
            } else {
                self.avatar(p, Rect(r.0 + 12, r.1 + 21, 52, 52), row);
                p.title(Rect(r.0 + 76, r.1 + 22, r.2 - 86, 20), 14, LIGHT, &row.title);
                p.label(Rect(r.0 + 76, r.1 + 46, r.2 - 86, 18), 12, presence(row), &row.detail);
            }
            if on {
                p.outline(r, FOCUS, 2, 2);
            }
        }
    }
    fn home_store(&mut self, p: &Pen) {
        let rows: Vec<Row> = self.home_recommended.iter().take(4).cloned().collect();
        if rows.is_empty() {
            return self.home_none(p, Icon::Store, "Looking at the store…");
        }
        // Matches image.webp: "Your Personal Calendar" header + blue-topped cards + purple-to-teal Discovery Queue banner
        p.title(Rect(LEFT, BELOW, 340, 18), 14, LIGHT, "Your Personal Calendar");
        p.label(Rect(LEFT, BELOW + 18, 520, 15), 11, SUB, "A personalized-for-you list of new and upcoming games");
        let labels = ["FEATURED", "TOP SELLER", "ON SALE", "NEW & TRENDING"];
        for (i, row) in rows.iter().enumerate() {
            let x = LEFT + i as i32 * 233;
            let card = Rect(x, BELOW + 38, 221, 114);
            let on = self.zone(card, Go(View::Store));
            p.block(card, CARD);
            p.block(Rect(x, card.1, 221, 18), 0x223b52);
            p.put(Rect(x, card.1, 221, 18), 10, 0xc7d8e8, true, Align::Center, labels[i % labels.len()]);
            let pic = Rect(x + 4, card.1 + 20, 213, 66);
            if !matches!(self.photo(p, pic, &row.key), Art::Ready(_)) {
                p.icon(pic.0 + pic.2 / 2, pic.1 + pic.3 / 2, Icon::Store, DIM, CARD);
            }
            p.title(Rect(x + 6, pic.bottom() + 4, 128, 18), 11, LIGHT, &row.title);
            self.sale_tag(p, x + 136, pic.bottom() + 4, 80, 10, row);
            if on {
                p.outline(card, FOCUS, 2, 2);
            }
        }
        let banner = Rect(LEFT, BELOW + 158, RIGHT - LEFT, 34);
        let bon = self.zone(banner, Go(View::Store));
        p.hgrad(banner, 0x613b7a, 0x2a697c, 2);
        p.title(Rect(banner.0 + 16, banner.1 + 4, 340, 16), 13, LIGHT, "Explore Your Discovery Queue");
        p.label(
            Rect(banner.0 + 16, banner.1 + 18, 600, 14),
            11,
            0xd5e2ec,
            "Click to open your queue of top-selling, new, and recommended titles",
        );
        if bon {
            p.outline(banner, FOCUS, 2, 2);
        }
    }
    /// The picture is `r`; the name and the price take 49 px under it.
    pub(super) fn store_card(&mut self, p: &Pen, r: Rect, row: &Row, cmd: Command) {
        let on = (cmd != Steam || self.steam) && self.zone(Rect(r.0, r.1, r.2, r.3 + 49), cmd);
        if !matches!(self.photo(p, r, &row.key), Art::Ready(_)) {
            p.icon(r.0 + r.2 / 2, r.1 + r.3 / 2, Icon::Store, DIM, CARD);
        }
        if on {
            self.ring(p, r);
        }
        p.title(Rect(r.0, r.bottom() + 8, r.2, 20), 14, LIGHT, &row.title);
        self.sale_tag(p, r.0, r.bottom() + 28, r.2, 13, row);
    }
    pub(super) fn sale_tag(&self, p: &Pen, x: i32, y: i32, w: i32, size: i32, row: &Row) {
        let (off, price) = sale(row);
        let mut lead = 0;
        if !off.is_empty() {
            let tag = Rect(x, y, p.width(size, true, off) + 12, size + 7);
            p.round(tag, 0x3a5a1c, 4);
            p.put(tag, size, 0xb8ee4a, true, Align::Center, off);
            lead = tag.2 + 8;
        }
        p.label(Rect(x + lead, y, w - lead, size + 7), size, if off.is_empty() { SUB } else { LIGHT }, price);
    }
}

#[test]
fn dates_in_words() {
    let now = 1_700_000_000;
    assert_eq!(ago(0, now), "Steam news");
    assert_eq!(ago(now - 5, now), "1 minute ago");
    assert_eq!(ago(now - 7200, now), "2 hours ago");
    assert_eq!(ago(now - 86_400, now), "1 day ago");
    assert_eq!(ago(now - 90 * 86_400, now), "3 months ago");
    assert_eq!(ago(now + 50, now), "1 minute ago");
}
#[test]
fn news_is_listed_once() {
    let post = |gid| crate::news::Post { id: 1, gid, title: String::new(), summary: String::new(), time: 0 };
    let gids: Vec<_> = unique(&[post(1), post(1), post(2), post(3)]).iter().map(|p| p.gid).collect();
    assert_eq!(gids, [1, 2, 3]);
}
#[test]
fn playing_friends_come_first() {
    let row = |t: &str, d: &str, active| Row { title: t.into(), detail: d.into(), active, ..Default::default() };
    let list = in_order(&[row("a", "Offline", false), row("b", "Online", true), row("c", "Portal 2", true)]);
    assert_eq!(list.iter().map(|v| v.0).collect::<Vec<_>>(), [2, 1, 0]);
}
