//! The first page: the recent games, then what is new, the friends, and the store's picks.
use super::*;
use crate::{art::Art, device::Action, library::Game};
use kit::{Look, is_playing, presence};

const CARDS: i32 = 66; // the games' row
const CARD_H: i32 = 178;
const FIRST: i32 = 380;
const NEXT: i32 = 119;
const BELOW: i32 = 354; // what the tab shows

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
            // the surface's own corner at the right; the rail hides the left one
            p.clip(Rect(68, 0, 956, 330), || p.fade(Rect(40, 0, 984, 330), self.tint, 0.34, 18));
        }
    }
    pub(super) fn home_page(&mut self, p: &Pen) {
        let n = self.catalog.len() as i32;
        let clip = Rect(LEFT - 4, CARDS - 4, W as i32 - LEFT + 4, CARD_H + 8);
        let width = if n == 0 { 0 } else { FIRST + (n - 1) * (NEXT + 12) };
        let scroll = self.set_scroll_max((width - (RIGHT - LEFT)).max(0) as f32);
        let spot = |i: i32| {
            if i == 0 {
                Rect(LEFT - scroll, CARDS, FIRST, CARD_H)
            } else {
                Rect(LEFT + FIRST + 12 + (i - 1) * (NEXT + 12) - scroll, CARDS, NEXT, CARD_H)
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
        self.with_clip(p, clip, |this| {
            for &(i, r) in &seen {
                let g = this.catalog[i as usize].clone();
                this.cover(p, r, &g, Go(View::Game(g.id)));
            }
        });
        if let Some((i, _)) = chosen {
            let g = self.catalog[i as usize].clone();
            p.title(Rect(LEFT, 251, 560, 26), 19, LIGHT, &g.title);
            p.circle(LEFT + 5, 287, 4, if g.installed || g.pc { GREEN } else { DIM });
            let time = if g.recent > 0 {
                format!("{:.1} h in the last two weeks", g.recent as f64 / 60.)
            } else {
                played(g.minutes)
            };
            p.label(Rect(LEFT + 18, 277, 540, 20), 14, SUB, &format!("{}  ·  {time}", place(&g)));
            let mut right = RIGHT;
            if g.pc {
                right -= 156;
                let r = Rect(right, 254, 156, 40);
                self.button(p, r, Look::Play, Some(Icon::Play), "Play on PC", Run(Action::Stream(g.id)));
                right -= 10;
            }
            if g.installed {
                let look = if g.pc { Look::Plain } else { Look::Play };
                let r = Rect(right - 156, 254, 156, 40);
                self.button(p, r, look, Some(Icon::Headset), "Play here", Run(Action::Start(g.id)));
            }
        } else {
            let text = if self.status.is_empty() {
                "No games yet. Sign in to Steam to see your library."
            } else {
                self.status
            };
            p.round(Rect(LEFT, CARDS, RIGHT - LEFT, CARD_H), PANEL, 12);
            p.put(Rect(LEFT, CARDS + 40, RIGHT - LEFT, 40), 17, SUB, false, Align::Center, text);
            let r = Rect(448, CARDS + 92, 200, 44);
            self.button(p, r, Look::Plain, Some(Icon::Library), "Library", Go(View::Library));
        }

        for (x, icon, right, some) in [
            (628, Icon::Back, false, self.scroll_target > 1.0),
            (670, Icon::Next, true, self.scroll_target + 1.0 < self.scroll_max),
        ] {
            let r = Rect(x, 11, 36, 36);
            if some {
                self.knob(p, r, icon, Turn(right));
            } else if self.scroll_max > 0. {
                p.round(r, PANEL, 18);
                p.icon(x + 18, 29, icon, 0x3a4552, PANEL);
            }
        }

        let playing = self.home_friends.iter().filter(|r| is_playing(&r.detail)).count();
        let friends = if playing > 0 { format!("Friends  ·  {playing} playing") } else { "Friends".into() };
        let tabs = [("What's new", HomeTab(0)), (&friends, HomeTab(1)), ("From the store", HomeTab(2))];
        self.choices(p, LEFT, 308, 34, &tabs, self.home_tab);
        let all = [View::News, View::Friends, View::Store][self.home_tab.min(2)];
        self.button(p, Rect(RIGHT - 92, 308, 92, 34), Look::Plain, None, "See all", Go(all));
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
            let r = Rect(LEFT + i as i32 * 233, BELOW, 221, 103);
            let game = self.game_title(post.id);
            let on = self.zone(Rect(r.0, r.1, r.2, 152), Go(View::Article(post.gid)));
            self.game_art(p, r, post.id, &game);
            if on {
                self.ring(p, r);
            }
            p.title(Rect(r.0, r.bottom() + 8, r.2, 20), 14, LIGHT, &post.title);
            p.label(Rect(r.0, r.bottom() + 29, r.2, 18), 13, SUB, &ago(post.time, time));
        }
    }
    pub(super) fn game_title(&self, id: u32) -> String {
        self.catalog.iter().find(|g| g.id == id).map_or_else(|| "Steam".into(), |g| g.title.clone())
    }
    fn home_none(&mut self, p: &Pen, icon: Icon, text: &str) {
        let r = Rect(LEFT, BELOW, RIGHT - LEFT, 152);
        p.round(r, PANEL, 12);
        p.icon(r.0 + r.2 / 2, r.1 + 54, icon, SUB, PANEL);
        p.put(Rect(r.0, r.1 + 78, r.2, 30), 15, SUB, false, Align::Center, text);
    }
    fn home_friends_tab(&mut self, p: &Pen) {
        let friends = in_order(&self.home_friends);
        if friends.is_empty() {
            return self.home_none(p, Icon::Friends, "Your friends show up here once Steam is signed in");
        }
        for (i, (_, row)) in friends.iter().take(8).enumerate() {
            let i = i as i32;
            let r = Rect(LEFT + i % 4 * 233, BELOW + i / 4 * 82, 221, 72);
            let on = self.zone(r, Go(View::Friends));
            p.round(r, PANEL, 10);
            self.avatar(p, Rect(r.0 + 12, r.1 + 12, 48, 48), row);
            p.title(Rect(r.0 + 74, r.1 + 14, r.2 - 84, 22), 15, LIGHT, &row.title);
            p.label(Rect(r.0 + 74, r.1 + 37, r.2 - 84, 20), 13, presence(row), &row.detail);
            if on {
                self.ring(p, r);
            }
        }
    }
    fn home_store(&mut self, p: &Pen) {
        let rows: Vec<Row> = self.home_recommended.iter().take(4).cloned().collect();
        if rows.is_empty() {
            return self.home_none(p, Icon::Store, "Looking at the store…");
        }
        for (i, row) in rows.iter().enumerate() {
            self.store_card(p, Rect(LEFT + i as i32 * 233, BELOW, 221, 103), row, Go(View::Store));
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
