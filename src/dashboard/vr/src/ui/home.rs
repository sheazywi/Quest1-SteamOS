//! The first page: the recent games, then what is new, the friends, and the store's picks.
use super::*;
use crate::{art::Art, library::Game};
use kit::{Look, Tab, is_playing};

// 2026-12-16 headset captures, normalized against the 948 x 542 page.
// The banner and the portrait covers share a baseline. Metadata sits below
// the entire shelf and follows the game pointed at last.
const CARDS: i32 = 81;
const CARD_H: i32 = 193;
const FIRST: i32 = 419;
const NEXT: i32 = 136;
const STRIP_Y: i32 = 326;
const STRIP_H: i32 = 42;
const BODY_Y: i32 = STRIP_H + 7;
const DOCKED: i32 = STRIP_Y - TOPBAR_H; // how far the page goes before the strip stays put
const FOOT: i32 = SURFACE; // the page is cut above our dock
// Offsets in the body, from the DOM: a heading of 22 and 10 under it, sections 24 apart.
const HEAD: i32 = 24;
const UPDATE_H: i32 = 106;
/// Recently updated is available below the news.
const UPDATES: i32 = HEAD + UPDATE_H + GAP;
const GAP: i32 = 16;
const FRIEND_W: i32 = 281;
const FRIEND_H: i32 = 114;
const FAVORITES: i32 = HEAD + 46 + GAP;
const PLAYING: i32 = HEAD + FRIEND_H + GAP;
const ACTIVITY: i32 = HEAD + 80 + 12;
const CALENDAR: i32 = 310;
const QUEUE: i32 = 110 + 16;
const PICKS: i32 = 50 + 201;
const WIDTH: i32 = 895; // the body's 894.9

/// The friends in a game, game by game, in the order they come.
fn by_game(friends: &[(usize, Row)]) -> Vec<(String, Vec<Row>)> {
    let mut games: Vec<(String, Vec<Row>)> = Vec::new();
    for (_, row) in friends.iter().filter(|(_, row)| is_playing(&row.detail)) {
        match games.iter_mut().find(|game| game.0 == row.detail) {
            Some(game) => game.1.push(row.clone()),
            None => games.push((row.detail.clone(), vec![row.clone()])),
        }
    }
    games
}

// Two posts of the same app can share a gid.
pub(super) fn unique(posts: &[crate::news::Post]) -> Vec<crate::news::Post> {
    let mut seen = std::collections::HashSet::new();
    posts
        .iter()
        .filter(|post| seen.insert(post.gid))
        .cloned()
        .collect()
}
/// "5 minutes ago", "2 days ago"; a zero timestamp is labelled "Steam news".
pub(super) fn ago(then: u64, now: u64) -> String {
    let phrase =
        |value: u64, unit: &str| format!("{value} {unit}{} ago", if value == 1 { "" } else { "s" });
    match now.saturating_sub(then) {
        _ if then == 0 => "Steam news".into(),
        seconds if seconds < 3600 => phrase((seconds / 60).max(1), "minute"),
        seconds if seconds < 86_400 => phrase(seconds / 3600, "hour"),
        seconds if seconds < 60 * 86_400 => phrase(seconds / 86_400, "day"),
        seconds if seconds < 730 * 86_400 => phrase(seconds / (30 * 86_400), "month"),
        seconds => phrase(seconds / (365 * 86_400), "year"),
    }
}
/// "POSTED Mon, September 11", or the time ago for a post without a date (2026-12-15 pictures of SteamVR's dashboard).
pub(super) fn posted(then: u64, now: u64) -> String {
    if then == 0 {
        return ago(then, now).to_uppercase();
    }
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let days = (then / 86_400) as i64;
    // days to a civil date (H. Hinnant's algorithm)
    let shifted_days = days + 719_468;
    let era = shifted_days.div_euclid(146_097);
    let day_of_era = shifted_days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_phase = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_phase + 2) / 5 + 1;
    let month = if month_phase < 10 {
        month_phase + 3
    } else {
        month_phase - 9
    };
    format!(
        "POSTED {}, {} {day}",
        DAYS[days.rem_euclid(7) as usize],
        MONTHS[month as usize - 1]
    )
}
/// Seconds since the Unix epoch, or 0 if the clock is before it.
pub(super) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}
/// Where the game is available, in Steam's words ("On this headset and your PC", ...).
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
    let (off, price, _) = sale_was(row);
    (off, price)
}
/// The discount, the price, and the price before the sale ("" when unknown).
pub(super) fn sale_was(row: &Row) -> (&str, &str, &str) {
    let mut parts = row.detail.split("  ·  ");
    match (parts.next(), parts.next(), parts.next()) {
        (Some(off), Some(price), was) => (off, price, was.unwrap_or("")),
        _ => ("", &row.detail, ""),
    }
}
/// Playing first, then online, then the rest, each with its place in the list it came from.
pub(super) fn in_order(rows: &[Row]) -> Vec<(usize, Row)> {
    let mut ordered: Vec<_> = rows.iter().cloned().enumerate().collect();
    ordered.sort_by_key(|(_, row)| (!is_playing(&row.detail), !row.active));
    ordered
}

impl Panel {
    /// The page is lit by the picture at its top, as SteamOS lights its home.
    pub(super) fn glow(&mut self, p: &Pen, art: &Art) {
        if let Art::Ready(picture) = art {
            self.tint = picture.tint;
        }
        if self.tint != 0 {
            p.clip(Rect(MAIN_X + 1, TOPBAR_H + 1, MAIN_W - 2, 276), || {
                p.fade(
                    Rect(MAIN_X + 1, TOPBAR_H + 1, MAIN_W - 2, 276),
                    self.tint,
                    0.30,
                    0,
                )
            });
        }
    }
    pub(super) fn home_page(&mut self, p: &Pen) {
        let friends = if self.home_tab == 1 {
            in_order(&self.home_friends)
        } else {
            vec![]
        };
        let games = by_game(&friends);
        let picks: Vec<Game> = if self.home_tab == 2 {
            self.catalog
                .iter()
                .filter(|g| g.minutes == 0 && !g.soundtrack)
                .take(12)
                .cloned()
                .collect()
        } else {
            vec![]
        };
        let link = self.vr_stream_active;
        if !link {
            p.hgrad(
                Rect(MAIN_X, TOPBAR_H, MAIN_W, SURFACE - TOPBAR_H),
                0x182834,
                0x202b44,
                0,
            );
        }
        // How far the tab's body reaches under the strip's top: the page stops when its end shows above the dock.
        let tall = match self.home_tab {
            1 if !friends.is_empty() => {
                BODY_Y + FAVORITES + if games.is_empty() { 0 } else { PLAYING } + ACTIVITY
            }
            2 if !self.home_recommended.is_empty() => {
                BODY_Y + CALENDAR + QUEUE + if picks.is_empty() { 0 } else { PICKS }
            }
            _ => {
                let fresh = self
                    .updated
                    .iter()
                    .any(|u| now().saturating_sub(u.2) < 7 * 86_400);
                BODY_Y + 184 + if fresh { UPDATES } else { 0 }
            }
        };
        let scroll = self.set_scroll_max((DOCKED + (tall + 8 - (FOOT - TOPBAR_H)).max(0)) as f32);
        for shelf in &mut self.shelves {
            shelf.band = (0, 0);
        }
        let strip = (STRIP_Y - scroll).max(TOPBAR_H);
        if strip > TOPBAR_H {
            self.recent_games(p, scroll, strip);
        }
        let playing = self
            .home_friends
            .iter()
            .filter(|r| is_playing(&r.detail))
            .count();
        self.home_strip(p, strip, playing);
        // The body goes under the strip once it is docked.
        let top = strip + STRIP_H;
        if top < FOOT {
            let y = STRIP_Y + BODY_Y - scroll;
            self.with_clip(
                p,
                Rect(MAIN_X, top, MAIN_W, FOOT - top),
                |this| match this.home_tab {
                    1 => this.home_friends_tab(p, y, &friends, &games),
                    2 => this.home_store(p, y, &picks),
                    _ => this.home_news(p, y),
                },
            );
        }
    }
    fn recent_games(&mut self, p: &Pen, scroll: i32, strip: i32) {
        let up = |y: i32| y - scroll;
        let n = self.catalog.iter().filter(|g| !g.soundtrack).count() as i32;
        let width = if n == 0 { 0 } else { FIRST + (n - 1) * NEXT };
        let band = (
            up(CARDS - 4).max(TOPBAR_H),
            up(CARDS + CARD_H + 4).min(strip),
        );
        let turn = self.shelf(0, band, width - (RIGHT - LEFT));
        let spot = |i: i32| {
            if i == 0 {
                Rect(LEFT - turn, up(CARDS), FIRST - 6, CARD_H)
            } else {
                Rect(
                    LEFT + FIRST + (i - 1) * NEXT - turn,
                    up(CARDS),
                    NEXT - 7,
                    CARD_H,
                )
            }
        };
        let clip = Rect(
            LEFT - 4,
            band.0,
            W as i32 - LEFT + 4,
            (band.1 - band.0).max(0),
        );
        let first = 1 + ((turn - FIRST - 4) / NEXT).max(0);
        let seen: Vec<(i32, Rect)> = std::iter::once(0)
            .chain(first..n.min(first + 9))
            .filter(|i| *i < n)
            .map(|i| (i, spot(i)))
            .filter(|(_, r)| r.intersect(clip).is_some())
            .collect();
        // The line under the row is about the game pointed at last, or the first in sight.
        if let Some((i, _)) = seen
            .iter()
            .find(|(_, r)| self.hover.is_some() && self.hover == r.intersect(clip))
        {
            self.chosen = self.catalog[*i as usize].id;
        }
        let chosen = seen
            .iter()
            .find(|(i, _)| self.catalog[*i as usize].id == self.chosen)
            .or_else(|| seen.iter().find(|(_, r)| r.0 >= LEFT - 8))
            .copied();
        let above = Rect(MAIN_X, TOPBAR_H, MAIN_W, strip - TOPBAR_H);
        self.with_clip(p, above, |this| {
            if let Some((i, _)) = chosen {
                let id = this.catalog[i as usize].id;
                let hero = Rect(MAIN_X, up(TOPBAR_H), MAIN_W, 300);
                let back = if this.vr_stream_active {
                    SURFACE2
                } else {
                    0x1b2a3c
                };
                if let Art::Ready(img) = this.covers.game(id, hero.2 / 3, hero.3 / 3) {
                    p.backdrop(&img.px, hero);
                    p.shade(hero, SURFACE2, 0.47, 0);
                    p.vshade(Rect(MAIN_X, hero.1 + 105, MAIN_W, 195), back, 0., 1., 0);
                    p.fade(Rect(LEFT, up(CARDS + CARD_H), FIRST, 45), img.tint, 0.26, 0);
                }
            }
            p.title(Rect(LEFT, up(44), 420, 28), 16, LIGHT, "Recent Games");
            this.with_clip(p, clip, |this| {
                for &(i, r) in &seen {
                    let g = this.catalog[i as usize].clone();
                    let art = r;
                    p.shade(Rect(r.0, r.1 + 4, r.2, r.3), 0, 0.24, 2);
                    let on = this.zone(r, Go(View::Game(g.id)));
                    this.game_art(p, art, g.id, &g.title);
                    // a VR game carries a small dark "VR" tag in the art's bottom right corner, as in SteamVR's own
                    if g.vr {
                        let tag = Rect(art.right() - 32, art.bottom() - 20, 26, 16);
                        p.shade(tag, 0x04070a, 0.9, 8);
                        p.put(tag, 10, LIGHT, true, Align::Center, "VR");
                    }
                    if on {
                        this.ring(p, art);
                    }
                }
            });
            if let Some((i, _)) = chosen {
                let g = this.catalog[i as usize].clone();
                p.title(
                    Rect(LEFT, up(CARDS + CARD_H + 6), 700, 19),
                    14,
                    LIGHT,
                    &g.title,
                );
                let meta = if g.recent > 0 {
                    format!("LAST TWO WEEKS: {} MIN", g.recent)
                } else if g.minutes > 0 {
                    format!(
                        "PLAYED {:.1} HRS  ·  {}",
                        g.minutes as f64 / 60.,
                        place(&g).to_uppercase()
                    )
                } else {
                    place(&g).to_uppercase()
                };
                // SteamVR's dashboard (2026-12-15 pictures): a green play mark before the playtime, a download mark
                // before "NOT INSTALLED"; no buttons under the row (the game's page has them).
                let (mark, ink) = if g.installed || g.pc {
                    (Icon::Play, GREEN)
                } else {
                    (Icon::Downloads, SUB)
                };
                let meta_y = up(CARDS + CARD_H + 30);
                p.icon_sized(LEFT + 5, meta_y, 10, mark, ink, SURFACE2);
                p.spaced(
                    Rect(LEFT + 13, meta_y - 7, 620, 14),
                    9,
                    SUB,
                    0.4,
                    Align::Left,
                    &meta,
                );
            } else {
                let text = if this.status.is_empty() {
                    "No games yet. Sign in to Steam to see your library."
                } else {
                    this.status
                };
                p.round(Rect(LEFT, up(CARDS), RIGHT - LEFT, CARD_H), PANEL, 3);
                p.put(
                    Rect(LEFT, up(CARDS + 36), RIGHT - LEFT, 36),
                    16,
                    SUB,
                    false,
                    Align::Center,
                    text,
                );
                let r = Rect(448, up(CARDS + 86), 188, 40);
                this.button(
                    p,
                    r,
                    Look::Plain,
                    Some(Icon::Library),
                    "Library",
                    Go(View::Library),
                );
            }
        });
    }
    fn home_strip(&mut self, p: &Pen, y: i32, playing: usize) {
        let now = self.home_tab;
        let tabs: Vec<Tab> = ["WHAT'S NEW", "FRIENDS", "RECOMMENDED"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| Tab {
                name,
                width: 0,
                count: None,
                badge: (i == 1 && playing > 0).then_some(playing),
                chosen: i == now,
                cmd: HomeTab(i),
            })
            .collect();
        self.tab_strip(
            p,
            y,
            &tabs,
            (HomeTab(now.saturating_sub(1)), HomeTab((now + 1).min(2))),
        );
    }
    fn heading(&self, p: &Pen, y: i32, text: &str) {
        p.title(Rect(LEFT, y, WIDTH, 20), 14, LIGHT, text);
    }
    fn home_news(&mut self, p: &Pen, y: i32) {
        let time = now();
        let fresh: Vec<_> = self
            .updated
            .iter()
            .filter(|u| time.saturating_sub(u.2) < 7 * 86_400)
            .take(6)
            .copied()
            .collect();
        if self.posts.is_empty() && fresh.is_empty() {
            return self.home_none(p, y, Icon::News, "No news from your games yet");
        }
        let total = self.posts.len().min(16);
        let turn = self.shelf(1, (y, y + 177), total as i32 * 226 - 8 - WIDTH);
        for i in 0..total {
            let x = LEFT + i as i32 * 226 - turn;
            if x + 218 <= MAIN_X || x >= W as i32 {
                continue;
            }
            let post = &self.posts[i];
            let (id, gid, at) = (post.id, post.gid, post.time);
            let caption = if self.vr_stream_active {
                post.title.clone()
            } else {
                posted(at, time)
            };
            let label = Rect(x, y, 218, 16);
            if self.vr_stream_active {
                let date = match (time / 86400).saturating_sub(at / 86400) {
                    _ if at == 0 => "Steam news".into(),
                    0 => "Today".into(),
                    1 => "Yesterday".into(),
                    2..=6 => "This week".into(),
                    7..=13 => "1 week ago".into(),
                    d if d < 35 => format!("{} weeks ago", d / 7),
                    _ => ago(at, time),
                };
                p.medium(label, 10, SUB, &date);
            } else {
                let (kind, ink) = post.heading();
                p.title(label, 9, ink, kind);
            }
            let pic = Rect(x, y + 16, 218, 121);
            let card = Rect(x, pic.1, 218, 160);
            let on = self.zone(card, Go(View::Article(gid)));
            let game = self.game_title(id);
            self.game_art(p, pic, id, &game);
            let foot = Rect(x, pic.bottom(), 218, 39);
            p.block(foot, if on { CONTROL } else { 0x303c50 });
            if self.vr_stream_active {
                p.wrap(Rect(x + 8, foot.1 + 4, 202, 32), 11, LIGHT, 15, 2, &caption);
            } else {
                p.label(Rect(x + 8, foot.1 + 3, 202, 17), 10, SUB, &caption);
                p.title(
                    Rect(x + 8, foot.1 + 19, 202, 16),
                    10,
                    LIGHT,
                    &self.posts[i].title,
                );
            }
            if on {
                self.ring(p, card);
            }
        }
        if !fresh.is_empty() {
            let y = y + if total > 0 { 184 } else { 0 };
            self.heading(p, y, "Recently updated on this device");
            let cards = y + HEAD;
            let turn = self.shelf(
                3,
                (cards, cards + UPDATE_H),
                fresh.len() as i32 * 304 - 10 - WIDTH,
            );
            for (i, &(id, size, when)) in fresh.iter().enumerate() {
                let r = Rect(LEFT + i as i32 * 304 - turn, cards, 294, UPDATE_H);
                if r.right() <= MAIN_X || r.0 >= W as i32 || r.1 >= FOOT {
                    continue;
                }
                let on = self.zone(r, Go(View::Game(id)));
                p.shade(r, 0xffffff, 0.12, 0);
                let title = self.game_title(id);
                self.game_art(p, Rect(r.0 + 12, r.1 + 13, 40, 40), id, &title);
                p.medium(Rect(r.0 + 62, r.1 + 12, 220, 40), 14, LIGHT, &title);
                let band = Rect(r.0, r.1 + 64, r.2, 42);
                p.shade(band, 0xffffff, 0.05, 0);
                p.label(Rect(r.0 + 12, band.1, 72, 42), 12, BODY, &gigabytes(size));
                p.label(
                    Rect(r.0 + 86, band.1, 202, 42),
                    12,
                    SUB,
                    &updated(when, time),
                );
                if on {
                    self.ring(p, r);
                }
            }
        }
    }
    pub(super) fn game_title(&self, id: u32) -> String {
        self.catalog
            .iter()
            .find(|g| g.id == id)
            .map_or_else(|| "Steam".into(), |g| g.title.clone())
    }
    fn home_none(&mut self, p: &Pen, y: i32, icon: Icon, text: &str) {
        let r = Rect(LEFT, y, WIDTH, 152);
        p.round(r, PANEL, 3);
        p.icon(r.0 + r.2 / 2, r.1 + 54, icon, SUB, PANEL);
        p.put(
            Rect(r.0, r.1 + 78, r.2, 30),
            15,
            SUB,
            false,
            Align::Center,
            text,
        );
    }
    fn home_friends_tab(
        &mut self,
        p: &Pen,
        y: i32,
        friends: &[(usize, Row)],
        games: &[(String, Vec<Row>)],
    ) {
        if friends.is_empty() {
            return self.home_none(
                p,
                y,
                Icon::Friends,
                "Your friends show up here once Steam is signed in",
            );
        }
        // 2026-12-15: no Favorites row; the web copy (Pier's screenshots) starts with the friends playing.
        let mut y = y;
        if !games.is_empty() {
            let playing: usize = games.iter().map(|g| g.1.len()).sum();
            let friends = if playing == 1 {
                "friend is"
            } else {
                "friends are"
            };
            self.heading(p, y, &format!("{playing} {friends} playing now"));
            let cards = y + HEAD;
            let turn = self.shelf(
                1,
                (cards, cards + FRIEND_H),
                games.len() as i32 * 388 - 10 - WIDTH,
            );
            for (i, (title, who)) in games.iter().enumerate() {
                let r = Rect(LEFT + i as i32 * 388 - turn, cards, FRIEND_W, FRIEND_H);
                if r.right() <= MAIN_X || r.0 >= W as i32 {
                    continue;
                }
                // Pointed at, Steam lights the friend's chip, not the card (2026-12-14).
                let chip = Rect(r.0 + 108, r.1 + 66, 238, 52);
                let on = self.zone(chip, Go(View::Friends));
                self.zone(r, Go(View::Friends));
                p.shade(r, 0xacb2c9, 0.14, 0);
                if on {
                    p.shade(chip, 0x6789a1, 0.2, 0);
                }
                let id = self
                    .catalog
                    .iter()
                    .find(|g| g.title.eq_ignore_ascii_case(title))
                    .map_or(0, |g| g.id);
                self.game_art(p, Rect(r.0 + 12, r.1 + 11, 86, 129), id, title);
                let x = r.0 + 108;
                p.put(
                    Rect(x, r.1 + 34, 248, 18),
                    16,
                    LIGHT,
                    false,
                    Align::Left,
                    title,
                );
                let count = format!(
                    "{} Friend{} Playing",
                    who.len(),
                    if who.len() == 1 { "" } else { "s" }
                );
                p.label(Rect(x, r.1 + 52, 248, 14), 12, GREEN, &count);
                let face = Rect(x + 9, r.1 + 76, 31, 31);
                self.avatar(p, face, &who[0]);
                p.label(Rect(x + 48, r.1 + 82, 184, 20), 13, 0xc2ffb3, &who[0].title);
                if id != 0 {
                    p.label(Rect(x, r.1 + 122, 248, 14), 11, MUTED, "In library");
                }
            }
            y += PLAYING;
        }
        // The panel has no activity feed to read: Steam's own words for an empty one.
        self.heading(p, y, "Activity");
        let banner = Rect(LEFT, y + HEAD, WIDTH, 80);
        p.dashed(banner, 0x616970, 0.6);
        let text =
            "There's no recent activity from the developers of this title or from your friends.";
        p.put(banner, 12, 0x616970, false, Align::Center, text);
    }
    fn home_store(&mut self, p: &Pen, y: i32, picks: &[Game]) {
        let rows: Vec<Row> = self.home_recommended.clone();
        if rows.is_empty() {
            return self.home_none(p, y, Icon::Store, "Looking at the store…");
        }
        // The headset's "Your Personal Calendar": columns of two pictures under a blue head. The store's list has no
        // release dates, so the heads stay blank.
        self.heading(p, y, "Your Personal Calendar");
        let about = "A personalized-for-you list of new and upcoming games";
        p.label(Rect(LEFT, y + 24, WIDTH, 18), 13, MUTED, about);
        let top = y + 56;
        let columns: Vec<&[Row]> = rows.chunks(2).collect();
        let turn = self.shelf(1, (top, top + 228), columns.len() as i32 * 220 - 10 - WIDTH);
        for (i, column) in columns.iter().enumerate() {
            let x = LEFT + i as i32 * 220 - turn;
            if x + 210 <= MAIN_X || x >= W as i32 {
                continue;
            }
            p.block(Rect(x, top, 210, 228), PANEL);
            p.block(Rect(x, top, 210, 28), 0x223b52);
            for (j, row) in column.iter().enumerate() {
                let pic = Rect(x + 4, top + 34 + j as i32 * 100, 202, 94);
                let on = self.zone(pic, Go(View::Store));
                if !matches!(self.photo(p, pic, &row.key), Art::Ready(_)) {
                    p.block(pic, CARD);
                    p.put(pic, 12, LIGHT, true, Align::Center, &row.title);
                }
                if on {
                    p.outline(pic, FOCUS, 2, 2);
                }
            }
        }
        let banner = Rect(LEFT, y + CALENDAR, WIDTH, 150);
        let on = self.zone(banner, Go(View::Store));
        p.block(banner, 0x386483);
        p.hgrad(
            Rect(banner.0, banner.1, 480, banner.3),
            0x56326e,
            0x386483,
            0,
        );
        let title = Rect(banner.0 + 28, banner.1 + 34, 600, 29);
        p.title(title, 22, 0xffffff, "Explore Your Discovery Queue");
        let text = "Click to open your queue of top-selling, new, and recommended titles";
        p.wrap(
            Rect(banner.0 + 28, banner.1 + 67, 540, 52),
            19,
            0xdcdedf,
            25,
            2,
            text,
        );
        if on {
            p.outline(banner, FOCUS, 2, 2);
        }
        if picks.is_empty() {
            return;
        }
        let mut y = y + CALENDAR + QUEUE;
        self.heading(p, y, "Play next from your library");
        p.label(
            Rect(LEFT, y + 22, WIDTH, 18),
            13,
            MUTED,
            "Unplayed games in your library",
        );
        y += 50;
        let turn = self.shelf(2, (y, y + 201), picks.len() as i32 * 150 - 16 - WIDTH);
        for (i, g) in picks.iter().enumerate() {
            let r = Rect(LEFT + i as i32 * 150 - turn, y, 134, 201);
            if r.right() <= MAIN_X || r.0 >= W as i32 {
                continue;
            }
            let on = self.zone(r, Go(View::Game(g.id)));
            self.game_art(p, r, g.id, &g.title);
            if on {
                self.ring(p, r);
            }
        }
    }
    /// The picture is `r`; the name and the price take 49 px under it.
    /// The web store's card: the picture, then a 30 px black strip with the price on its right.
    pub(super) fn store_card(&mut self, p: &Pen, r: Rect, row: &Row, cmd: Command) {
        let strip = Rect(r.0, r.bottom(), r.2, 30);
        let on = (cmd != Steam || self.steam) && self.zone(Rect(r.0, r.1, r.2, r.3 + strip.3), cmd);
        if !matches!(self.photo(p, r, &row.key), Art::Ready(_)) {
            p.block(r, CARD);
            p.icon(r.0 + r.2 / 2, r.1 + r.3 / 2, Icon::Store, DIM, CARD);
        }
        p.block(strip, 0x000000);
        self.price_box(p, strip, row);
        if on {
            p.outline(Rect(r.0, r.1, r.2, r.3 + strip.3), FOCUS, 0, 2);
        }
    }
    /// New & Trending's row: the picture on the left, the name, the price on the right, on the web store's grey-blue.
    pub(super) fn store_line(&mut self, p: &Pen, r: Rect, row: &Row, cmd: Command) {
        let on = (cmd != Steam || self.steam) && self.zone(r, cmd);
        p.block(r, if on { 0x6a7a89 } else { 0x546270 });
        let pic = Rect(r.0 + 4, r.1 + 4, (r.3 - 8) * 460 / 215, r.3 - 8);
        if !matches!(self.photo(p, pic, &row.key), Art::Ready(_)) {
            p.block(pic, CARD);
        }
        p.title(
            Rect(
                pic.right() + 18,
                r.1 + 14,
                r.right() - pic.right() - 150,
                24,
            ),
            18,
            0xffffff,
            &row.title,
        );
        let strip = Rect(r.right() - 170, r.bottom() - 34, 166, 30);
        self.price_box(p, strip, row);
    }
    /// The price at the right of `strip`: "Free To Play", a plain price, or the lime sale box with the old price
    /// struck out above the new one.
    fn price_box(&self, p: &Pen, strip: Rect, row: &Row) {
        let (off, price, was) = sale_was(row);
        let price = if price == "Free" {
            "Free To Play"
        } else {
            price
        };
        if off.is_empty() {
            p.put(
                Rect(strip.0, strip.1, strip.2 - 8, strip.3),
                13,
                0xffffff,
                false,
                Align::Right,
                price,
            );
            return;
        }
        let pw = p.width(13, false, price).max(p.width(10, false, was)) + 8;
        let money = Rect(strip.right() - pw - 4, strip.1, pw, strip.3);
        if was.is_empty() {
            p.put(money, 13, 0xffffff, false, Align::Left, price);
        } else {
            p.put(
                Rect(money.0, money.1 + 2, money.2, 12),
                10,
                0x8b929a,
                false,
                Align::Left,
                was,
            );
            let ww = p.width(10, false, was);
            p.block(Rect(money.0, money.1 + 8, ww, 1), 0x8b929a);
            p.put(
                Rect(money.0, money.1 + 13, money.2, 15),
                13,
                0xffffff,
                false,
                Align::Left,
                price,
            );
        }
        let ow = p.width(14, true, off) + 10;
        let tag = Rect(money.0 - ow - 2, strip.1 + 3, ow, strip.3 - 6);
        p.block(tag, 0xa1cd44);
        p.put(tag, 14, 0x121708, true, Align::Center, off);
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
        p.label(
            Rect(x + lead, y, w - lead, size + 7),
            size,
            if off.is_empty() { SUB } else { LIGHT },
            price,
        );
    }
}

#[test]
fn posted_dates() {
    // 2023-09-11 was a Monday
    assert_eq!(
        posted(1_694_390_400, 1_800_000_000),
        "POSTED Mon, September 11"
    );
    assert_eq!(posted(0, 5), "STEAM NEWS");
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
    let post = |gid| crate::news::Post {
        id: 1,
        gid,
        title: String::new(),
        summary: String::new(),
        time: 0,
    };
    let gids: Vec<_> = unique(&[post(1), post(1), post(2), post(3)])
        .iter()
        .map(|p| p.gid)
        .collect();
    assert_eq!(gids, [1, 2, 3]);
}
#[test]
fn playing_friends_come_first() {
    let row = |t: &str, d: &str, active| Row {
        title: t.into(),
        detail: d.into(),
        active,
        ..Default::default()
    };
    let list = in_order(&[
        row("a", "Offline", false),
        row("b", "Online", true),
        row("c", "Portal 2", true),
    ]);
    assert_eq!(list.iter().map(|v| v.0).collect::<Vec<_>>(), [2, 1, 0]);
}
/// Steam's size: "18.6 GB", "640 MB".
fn gigabytes(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1. {
        format!("{gb:.1} GB")
    } else {
        format!("{:.0} MB", bytes as f64 / 1e6)
    }
}
/// "Updated Today at 4:31 PM", "Updated Yesterday", "Updated 3 days ago" (in the panel's own clock's zone).
fn updated(when: u64, now: u64) -> String {
    let days = now / 86_400 - when / 86_400;
    match days {
        0 => format!("Updated Today at {}", crate::clock_at(when as i64)),
        1 => "Updated Yesterday".into(),
        d => format!("Updated {d} days ago"),
    }
}
#[test]
fn update_lines() {
    assert_eq!(gigabytes(18_600_000_000), "18.6 GB");
    assert_eq!(gigabytes(640_000_000), "640 MB");
    assert_eq!(updated(86_400 * 10, 86_400 * 11 + 5), "Updated Yesterday");
    assert_eq!(updated(86_400 * 10, 86_400 * 13), "Updated 3 days ago");
}
