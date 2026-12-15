//! Your account, a game's page and a game's store page, laid out by eye from Big Picture captures of Steam
//! (2026-12-14): their structure and order, at the panel's own sizes. What buys, signs out or posts is Steam's.
use super::*;
use crate::library::Game;
use games::ways;
use home::{now, unique};
use kit::{Look, Tab, is_playing, presence};

const WIDE: i32 = RIGHT - LEFT;
const BOX: u32 = 0x23262e;
const STORE_PAGE: u32 = 0x1b2838;
const STORE_BOX: u32 = 0x16202d;

/// The first row q1-ui gave under this key.
fn fact<'a>(rows: &'a [Row], key: &str) -> Option<&'a Row> {
    rows.iter().find(|r| r.key == key)
}
fn text(rows: &[Row], key: &str) -> String {
    fact(rows, key).map_or(String::new(), |r| r.title.clone())
}
/// "Jun 24, 2025", of a time in seconds (UTC).
fn date(time: u64) -> String {
    // civil-from-days (H. Hinnant's algorithm), years counted from March
    let z = (time / 86_400) as i64 + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{} {day}, {year}", names[(month - 1) as usize])
}
fn hours(minutes: u64) -> String {
    match minutes {
        0 => "None".into(),
        m if m < 60 => format!("{m} minutes"),
        m => format!("{:.1} hours", m as f64 / 60.),
    }
}
/// Everything the game can be asked to do: the ways to play it, then installing or removing it here.
fn deeds(g: &Game) -> Vec<(Look, Icon, &'static str, Command)> {
    let mut list: Vec<_> = ways(g).into_iter().map(|(l, i, t, a)| (l, i, t, Run(a))).collect();
    if g.installed {
        list.push((Look::Plain, Icon::Close, "Uninstall", Uninstall(g.id)));
    } else {
        let look = if list.is_empty() { Look::Primary } else { Look::Plain };
        list.push((look, Icon::Downloads, "Install here", Install(g.id)));
    }
    list
}

impl Panel {
    /// A button that hands over to Steam; dim and dead when Steam's own screens cannot be opened.
    fn to_steam(&mut self, p: &Pen, r: Rect, icon: Option<Icon>, label: &str) {
        if self.steam {
            return self.button(p, r, Look::Plain, icon, label, Steam);
        }
        p.round(r, mix(BOX, CONTROL, 0.4), 3);
        p.put(r, 13, mix(BOX, 0xffffff, 0.4), true, Align::Center, label);
    }

    /// Steam's account page: who you are, your status, funds, privacy and account, the friend code and the account.
    /// The panel shows the states and changes none: every button is Steam's.
    pub(super) fn profile_page(&mut self, p: &Pen) {
        self.actions(p, &[(Icon::Refresh, "Refresh", RefreshPage)]);
        let rows = self.rows.clone();
        let Some(me) = rows.first() else {
            return self.empty(p, Rect(LEFT, 48, WIDE, SURFACE - 48), Icon::Friends, "Steam is not answering");
        };
        let (x, w) = (LEFT + 20, WIDE - 40);
        p.round(Rect(x, 54, w, 108), 0x383b43, 2);
        let face = Rect(x + 12, 66, 84, 84);
        self.avatar(p, face, me);
        p.title(Rect(x + 112, 80, 420, 28), 20, 0xbfe2ff, &me.title);
        p.label(Rect(x + 112, 112, 420, 22), 16, presence(me), &me.detail);
        let view = Rect(x + w - 232, 70, 220, 38);
        let on = self.steam && self.zone(view, Steam);
        p.round(view, 0xffffff, 2);
        if on {
            self.ring(p, view);
        }
        p.put(view, 14, 0x0e141b, false, Align::Center, "View Profile");

        let row = |p: &Pen, y: i32, name: &str, what: &str| {
            p.round(Rect(x, y, w, 54), BOX, 2);
            p.label(Rect(x + 12, y + 8, 420, 20), 15, 0xffffff, name);
            p.label(Rect(x + 12, y + 31, 420, 16), 11, 0xb8bcbf, what);
        };
        row(p, 168, "Your Status", "How you appear to other people");
        let state = if is_playing(&me.detail) { "Online" } else { me.detail.as_str() };
        self.to_steam(p, Rect(x + w - 232, 175, 220, 40), Some(Icon::Down), state);
        row(p, 228, "Do Not Disturb", "Disables all chat notifications");
        let knob = Rect(x + w - 52, 244, 40, 22);
        let on = self.steam && self.zone(knob, Steam);
        p.round(knob, if me.active { BLUE } else { CONTROL }, 11);
        p.circle(if me.active { knob.right() - 11 } else { knob.0 + 11 }, knob.1 + 11, 10, 0xffffff);
        if on {
            self.ring(p, knob);
        }

        let third = (w - 16) / 3;
        for (i, (icon, name, what)) in [
            (Icon::Card, "Add Funds", ""),
            (Icon::Hidden, "Privacy Settings", "Profile, Games, Inventory, Etc"),
            (Icon::Pencil, "Account Details", "Store, Security, Family, Devices"),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(x + i as i32 * (third + 8), 288, third, 112);
            let on = self.steam && self.zone(r, Steam);
            let back = if on { CONTROL } else { BOX };
            p.round(r, back, 2);
            p.icon(r.0 + r.2 / 2, r.1 + 32, icon, 0xffffff, back);
            p.put(Rect(r.0, r.1 + 58, r.2, 22), 15, 0xffffff, false, Align::Center, name);
            p.put(Rect(r.0, r.1 + 82, r.2, 18), 11, 0xb8bcbf, false, Align::Center, what);
        }

        p.round(Rect(x, 406, w, 56), BOX, 2);
        p.label(Rect(x + 12, 406, 420, 56), 15, 0xffffff, &format!("Friend Code: {}", me.time));
        self.to_steam(p, Rect(x + w - 232, 414, 220, 40), None, "Add Friends");
        p.round(Rect(x, 468, w, 56), BOX, 2);
        p.label(Rect(x + 12, 468, 320, 56), 15, 0xffffff, &format!("Account:  {}", me.saved));
        self.to_steam(p, Rect(x + w - 464, 476, 220, 40), Some(Icon::Leave), "Sign Out");
        self.to_steam(p, Rect(x + w - 232, 476, 220, 40), None, "Change Account");
    }

    /// Steam's game page: the art, the bar that plays it with what you have done in it, then four tabs.
    pub(super) fn game_page(&mut self, p: &Pen, id: u32) {
        let Some(g) = self.catalog.iter().find(|g| g.id == id).cloned() else {
            return self.empty(p, Rect(LEFT, 64, WIDE, 400), Icon::Library, "This game is not in the library");
        };
        const HERO: i32 = 222;
        const BAR: i32 = 64;
        const STRIP: i32 = 58;
        let facts = self.rows.clone();
        let tall = match self.game_tab {
            0 => 150 + unique(&self.posts).iter().filter(|v| v.id == id).count() as i32 * 84,
            1 => 326,
            2 => 130,
            _ => 330,
        };
        let scroll = self.set_scroll_max((HERO + BAR + STRIP + tall - (SURFACE - TOPBAR_H)).max(0) as f32);
        let top = TOPBAR_H - scroll;
        let bar = top + HERO;
        // the strip stays under the top bar once the page has gone past it
        let strip = (bar + BAR).max(TOPBAR_H);
        let below = strip + STRIP;
        self.with_clip(p, Rect(MAIN_X, below, MAIN_W, SURFACE - below), |this| {
            this.game_tab_body(p, &g, &facts, bar + BAR + STRIP);
        });

        let art = self.covers.game(id, MAIN_W, HERO);
        self.glow(p, &art);
        if bar > TOPBAR_H {
            self.with_clip(p, Rect(MAIN_X, TOPBAR_H, MAIN_W, SURFACE - TOPBAR_H), |this| {
                this.game_art(p, Rect(MAIN_X, top, MAIN_W, HERO), id, &g.title);
            });
        }
        if matches!(art, crate::art::Art::Missing) {
            self.tint = 0;
        }
        if bar + BAR > TOPBAR_H {
            p.block(Rect(MAIN_X, bar, MAIN_W, BAR), BOX);
            self.play_bar(p, &g, &facts, bar + 10);
        }
        p.glass(Rect(MAIN_X, strip, MAIN_W, STRIP), SURFACE2, 0);
        let tab = self.game_tab;
        let tabs: Vec<Tab> = ["ACTIVITY", "YOUR STUFF", "COMMUNITY", "GAME INFO"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| Tab { name, width: 0, count: None, badge: None, chosen: tab == i, cmd: GameTab(i) })
            .collect();
        self.tab_strip(p, strip, &tabs, (GameTab((tab + 3) % 4), GameTab((tab + 1) % 4)));
        if self.ways_open && bar >= TOPBAR_H - 10 {
            self.ways_list(p, &g, bar + 58);
        }
        p.scrollbar(Rect(RIGHT + 5, TOPBAR_H + 8, 4, SURFACE - TOPBAR_H - 16), self.scroll, self.scroll_max);
    }

    fn play_bar(&mut self, p: &Pen, g: &Game, facts: &[Row], y: i32) {
        let deeds = deeds(g);
        let (look, icon, label, cmd) = deeds[0];
        // scrolled partly under the top bar it cannot be pressed
        let visible = y >= TOPBAR_H;
        if visible {
            self.button(p, Rect(LEFT, y, 190, 44), look, Some(icon), label, cmd);
            if deeds.len() > 1 {
                let caret = Rect(LEFT + 192, y, 34, 44);
                let on = self.zone(caret, Ways(!self.ways_open));
                let back = if on { FOCUS } else { CONTROL };
                p.round(caret, back, 3);
                p.icon(caret.0 + 17, y + 22, Icon::Down, if on { INK } else { LIGHT }, back);
            }
        }
        let mut x = LEFT + 250;
        let mut stats = vec![];
        if let Some(space) = fact(facts, "space").filter(|_| !g.installed) {
            stats.push(("SPACE REQUIRED", format!("{:.2} GB", space.time as f64 / 1e9)));
        }
        stats.push(("LAST PLAYED", if g.last == 0 { "Never".into() } else { date(g.last) }));
        stats.push(("PLAY TIME", hours(g.minutes)));
        for (name, value) in stats {
            let w = p.width(15, false, &value).max(p.width(11, true, name) + 6);
            p.title(Rect(x, y + 2, w + 8, 16), 11, MUTED, name);
            p.label(Rect(x, y + 22, w + 8, 20), 15, LIGHT, &value);
            x += w + 28;
        }
        if fact(facts, "controller").is_some() && x + 90 < RIGHT - 100 {
            p.title(Rect(x, y + 2, 90, 16), 11, MUTED, "CONTROLLER");
            p.icon(x + 12, y + 32, Icon::Pad, LIGHT, BOX);
        }
        if !visible {
            return;
        }
        if self.steam {
            self.knob(p, Rect(RIGHT - 44, y, 44, 44), Icon::Settings, Steam);
        }
        if let Some(gid) = self.posts.iter().find(|post| post.id == g.id).map(|post| post.gid) {
            self.knob(p, Rect(RIGHT - 94, y, 44, 44), Icon::News, Go(View::Article(gid)));
        }
    }
    /// The caret's list: the other ways to play, and installing or removing.
    fn ways_list(&mut self, p: &Pen, g: &Game, y: i32) {
        let deeds = deeds(g);
        let r = Rect(LEFT, y, 226, (deeds.len() as i32 - 1) * 46 + 6);
        // over the page: what is under it cannot be hit
        self.targets.retain(|t| t.0.intersect(r).is_none());
        p.round(r, 0x3d4450, 3);
        for (i, (_, icon, label, cmd)) in deeds.into_iter().skip(1).enumerate() {
            self.button(p, Rect(r.0 + 4, y + 4 + i as i32 * 46, 218, 42), Look::Plain, Some(icon), label, cmd);
        }
    }
    fn game_tab_body(&mut self, p: &Pen, g: &Game, facts: &[Row], y: i32) {
        let head = |p: &Pen, y: i32, name: &str| p.medium(Rect(LEFT, y, WIDE, 30), 18, LIGHT, name);
        match self.game_tab {
            0 => {
                head(p, y, "Friends");
                let playing: Vec<Row> = self.home_friends.iter().filter(|f| f.detail == g.title).cloned().collect();
                p.round(Rect(LEFT, y + 34, WIDE, 54), BOX, 2);
                if playing.is_empty() {
                    p.label(Rect(LEFT + 12, y + 34, WIDE, 54), 13, SUB, "No friend is playing it now");
                }
                for (i, f) in playing.iter().take(18).enumerate() {
                    self.avatar(p, Rect(LEFT + 10 + i as i32 * 48, y + 42, 38, 38), f);
                }
                head(p, y + 100, "Activity");
                let posts: Vec<_> = unique(&self.posts).into_iter().filter(|v| v.id == g.id).collect();
                if posts.is_empty() {
                    p.label(Rect(LEFT, y + 136, WIDE, 20), 13, SUB, "No news for this game yet");
                }
                let time = now();
                for (i, post) in posts.iter().enumerate() {
                    let at = y + 136 + i as i32 * 84;
                    if at < SURFACE && at + 72 > TOPBAR_H {
                        self.post_line(p, at, post, time);
                    }
                }
            }
            1 => {
                head(p, y, "Achievements");
                p.round(Rect(LEFT, y + 34, WIDE, 54), BOX, 2);
                if let Some(a) = fact(facts, "achievements") {
                    let total: u64 = a.title.parse().unwrap_or(0).max(1);
                    let got = a.time.min(total);
                    let line = format!("You've unlocked {got}/{total}  ({}%)", got * 100 / total);
                    p.label(Rect(LEFT + 12, y + 34, 320, 54), 14, LIGHT, &line);
                    let bar = Rect(LEFT + 340, y + 57, WIDE - 356, 8);
                    p.round(bar, 0x0e141b, 4);
                    let done = (bar.2 as u64 * got / total) as i32;
                    if done > 0 {
                        p.round(Rect(bar.0, bar.1, done.max(8), bar.3), BLUE, 4);
                    }
                } else {
                    p.label(Rect(LEFT + 12, y + 34, WIDE, 54), 13, SUB, "No achievements to show");
                }
                head(p, y + 100, "Media");
                let shots: Vec<_> = (0..self.shots.len())
                    .filter(|&i| self.shots[i].0 == g.id)
                    .take(4)
                    .map(|i| (i, self.shots[i].2.clone()))
                    .collect();
                p.round(Rect(LEFT, y + 134, WIDE, 180), BOX, 2);
                if shots.is_empty() {
                    let about = "Screenshots you take while in game show up here.";
                    p.put(Rect(LEFT, y + 190, WIDE, 20), 13, SUB, false, Align::Center, about);
                }
                for (i, (at, path)) in shots.into_iter().enumerate() {
                    let r = Rect(LEFT + 10 + i as i32 * 220, y + 142, 212, 119);
                    let on = self.zone(r, Go(View::Shot(at)));
                    let art = self.covers.file(&path, r.2, r.3);
                    self.picture(p, r, &art);
                    if on {
                        self.ring(p, r);
                    }
                }
                let to = Go(View::Shots);
                self.button(p, Rect(LEFT + 10, y + 268, 220, 38), Look::Plain, None, "Go to my media library", to);
            }
            2 => {
                head(p, y, "Community Content");
                p.round(Rect(LEFT, y + 34, WIDE, 80), BOX, 2);
                p.label(Rect(LEFT + 16, y + 34, 500, 80), 14, SUB, "Videos, pictures and guides are in Steam");
                self.to_steam(p, Rect(RIGHT - 176, y + 54, 160, 40), Some(Icon::Steam), "Open");
            }
            _ => self.game_info(p, g, facts, y),
        }
    }
    fn game_info(&mut self, p: &Pen, g: &Game, facts: &[Row], y: i32) {
        self.game_art(p, Rect(LEFT, y + 4, 112, 168), g.id, &g.title);
        let x = LEFT + 128;
        p.wrap(Rect(x, y + 2, 500, 80), 13, LIGHT, 19, 4, &text(facts, "about"));
        let released = fact(facts, "released").map_or(String::new(), |r| date(r.time));
        let mut at = y + 86;
        for (name, value) in [
            ("Developer:", text(facts, "developer")),
            ("Publisher:", text(facts, "publisher")),
            ("Franchise:", text(facts, "franchise")),
            ("Release Date:", released),
        ] {
            if !value.is_empty() {
                p.label(Rect(x, at, 110, 20), 13, MUTED, name);
                p.label(Rect(x + p.width(13, false, name) + 6, at, 380, 20), 13, LIGHT, &value);
                at += 22;
            }
        }
        let mut at = y + 4;
        let features = [
            fact(facts, "achievements").map(|_| (Icon::News, "Achievements".to_owned())),
            fact(facts, "controller").map(|r| (Icon::Pad, r.title.clone())),
            g.vr.then(|| (Icon::Headset, "VR Supported".to_owned())),
        ];
        for (icon, label) in features.into_iter().flatten() {
            p.icon(RIGHT - 214, at + 11, icon, MUTED, BG);
            p.label(Rect(RIGHT - 194, at, 200, 22), 12, MUTED, &label);
            at += 26;
        }
        let (mut x, mut row) = (LEFT, y + 186);
        for (label, cmd) in [
            ("Store Page", Go(View::StoreItem(g.id))),
            ("DLC", Steam),
            ("Community Hub", Steam),
            ("Points Shop", Steam),
            ("Discussions", Steam),
            ("Guides", Steam),
            ("Support", Steam),
        ] {
            let w = p.width(13, true, label) + 32;
            if x + w > RIGHT {
                (x, row) = (LEFT, row + 46);
            }
            if cmd == Steam {
                self.to_steam(p, Rect(x, row, w, 38), None, label);
            } else {
                self.button(p, Rect(x, row, w, 38), Look::Plain, None, label, cmd);
            }
            x += w + 8;
        }
        let note = match (g.pc, g.installed) {
            (true, _) if g.vr && !g.vr_only => "VR: in the game, through SteamVR on your PC. Theater: a big screen and a gamepad.",
            (true, _) if g.vr => "Your PC runs the game in SteamVR, and you are in it here.",
            (true, _) => "Your PC runs the game, on a big screen here; your controllers are a gamepad.",
            (_, true) => "This game runs on the headset itself.",
            _ => "Install it on your PC to play it through Steam Link, or here if it can run on the headset.",
        };
        p.label(Rect(LEFT, row + 52, WIDE, 20), 12, DIM, note);
    }

    /// A game's store page, from Steam's own store service (q1-ui store). Buying and the wishlist are Steam's.
    pub(super) fn store_item_page(&mut self, p: &Pen, id: u32) {
        p.glass(Rect(MAIN_X, TOPBAR_H, MAIN_W, SURFACE - TOPBAR_H), STORE_PAGE, 0);
        let rows = self.rows.clone();
        let area = Rect(LEFT, 48, WIDE, SURFACE - 48);
        let Some(name) = fact(&rows, "name") else {
            return self.empty(p, area, Icon::Store, "The store is not answering");
        };
        let options: Vec<&Row> = rows.iter().filter(|r| r.key == "option").collect();
        // the tags, wrapped into lines
        let mut chips = vec![];
        let (mut x, mut line) = (LEFT + 12, 0);
        for tag in rows.iter().filter(|r| r.key == "tag") {
            let w = p.width(12, false, &tag.title) + 16;
            if x + w > RIGHT - 12 {
                (x, line) = (LEFT + 12, line + 1);
            }
            chips.push((x, line, w, tag.title.as_str()));
            x += w + 8;
        }
        let tags_tall = if chips.is_empty() { 0 } else { 46 + (line + 1) * 30 };
        let lines = (options.len() as i32 + 2) / 3;
        let height = 338 + 110 + tags_tall + 40 + lines * 128 + 60;
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        let owned = self.catalog.iter().any(|g| g.id == id);
        self.with_clip(p, Rect(MAIN_X, area.1, MAIN_W, area.3), |this| {
            let mut y = area.1 - scroll;
            let card = Rect(LEFT, y, 300, 326);
            p.block(card, 0x22364d);
            if let Some(h) = fact(&rows, "header") {
                this.photo(p, Rect(card.0, card.1, 300, 140), &h.title);
            }
            p.title(Rect(card.0 + 10, y + 148, 280, 26), 18, 0xffffff, &name.title);
            p.wrap(Rect(card.0 + 10, y + 178, 280, 110), 12, SUB, 17, 6, &text(&rows, "about"));
            if let Some(o) = options.first() {
                let price = o.detail.split('|').next().unwrap_or_default();
                let w = p.width(14, false, price) + 24;
                let r = Rect(card.right() - w - 10, y + 290, w, 28);
                p.block(r, 0x0f1c2e);
                p.put(r, 14, LIGHT, false, Align::Center, price);
            }
            let shot = Rect(LEFT + 312, y, WIDE - 312, 326);
            p.block(shot, 0x000000);
            if let Some(s) = fact(&rows, "shot") {
                this.photo(p, shot, &s.title);
            }
            y += 338;
            let half = (WIDE - 10) / 2;
            let (left, right) = (Rect(LEFT, y, half, 100), Rect(LEFT + half + 10, y, half, 100));
            for (r, title) in [(left, "REVIEWS"), (right, "GAME INFO")] {
                p.block(r, STORE_BOX);
                p.title(Rect(r.0 + 12, r.1 + 8, 200, 18), 13, LIGHT, title);
                p.block(Rect(r.0 + 12, r.1 + 30, r.2 - 24, 1), 0x2a475e);
            }
            if let Some(v) = fact(&rows, "reviews") {
                p.label(Rect(left.0 + 12, y + 40, half - 24, 20), 14, BLUE, &v.title);
                p.label(Rect(left.0 + 12, y + 64, half - 24, 20), 13, SUB, &format!("({})", v.detail));
            }
            let released = fact(&rows, "released").map_or(String::new(), |r| date(r.time));
            for (i, (what, value)) in [
                ("Developer", text(&rows, "developer")),
                ("Publisher", text(&rows, "publisher")),
                ("Released", released),
            ]
            .into_iter()
            .enumerate()
            {
                let at = y + 36 + i as i32 * 20;
                p.label(Rect(right.0 + 12, at, 110, 20), 12, SUB, what);
                p.label(Rect(right.0 + 130, at, half - 142, 20), 12, BLUE, &value);
            }
            y += 110;
            if !chips.is_empty() {
                p.block(Rect(LEFT, y, WIDE, tags_tall - 10), STORE_BOX);
                p.title(Rect(LEFT + 12, y + 8, 200, 18), 13, LIGHT, "USER TAGS");
                for &(x, line, w, tag) in &chips {
                    let r = Rect(x, y + 34 + line * 30, w, 24);
                    p.block(r, 0x0b3f6e);
                    p.put(r, 12, BLUE, false, Align::Center, tag);
                }
                y += tags_tall;
            }
            p.title(Rect(LEFT, y + 8, 300, 20), 13, LIGHT, "PURCHASE OPTIONS");
            y += 40;
            let third = (WIDE - 16) / 3;
            for (i, o) in options.iter().enumerate() {
                let r = Rect(LEFT + (i as i32 % 3) * (third + 8), y + i as i32 / 3 * 128, third, 120);
                p.block(r, 0x22364d);
                p.wrap(Rect(r.0 + 10, r.1 + 8, r.2 - 20, 44), 14, 0xffffff, 19, 2, &o.title);
                let (price, was) = o.detail.split_once('|').unwrap_or((o.detail.as_str(), ""));
                let cart = Rect(r.right() - 48, r.bottom() - 44, 38, 34);
                if this.steam {
                    let on = this.zone(cart, Steam);
                    let back = if on { FOCUS } else { 0x5c7e10 };
                    p.round(cart, back, 2);
                    p.icon(cart.0 + 19, cart.1 + 17, Icon::Cart, if on { INK } else { 0xffffff }, back);
                }
                let w = p.width(14, false, price).max(p.width(11, false, was)) + 20;
                let tag = Rect(cart.0 - w - 6, cart.1, w, 34);
                p.block(tag, 0x0f1c2e);
                if o.time > 0 {
                    p.put(Rect(tag.0, tag.1 + 2, w, 14), 11, MUTED, false, Align::Center, was);
                    p.put(Rect(tag.0, tag.1 + 15, w, 18), 14, 0xa4d007, false, Align::Center, price);
                    let off = Rect(tag.0 - 52, tag.1, 52, 34);
                    p.block(off, 0x4c6b22);
                    p.put(off, 14, 0xbeee11, true, Align::Center, &format!("-{}%", o.time));
                } else {
                    p.put(tag, 14, LIGHT, false, Align::Center, price);
                }
            }
            y += lines * 128 + 4;
            this.to_steam(p, Rect(LEFT, y, 260, 42), None, "Add to your wishlist");
            if owned {
                let r = Rect(LEFT + 270, y, 200, 42);
                this.button(p, r, Look::Plain, Some(Icon::Library), "In your library", Go(View::Game(id)));
            }
        });
        p.scrollbar(Rect(RIGHT + 5, area.1, 4, area.3 - 12), self.scroll, self.scroll_max);
    }
}

#[test]
fn dates_of_a_game() {
    assert_eq!(date(0), "Jan 1, 1970");
    assert_eq!(date(1_709_164_800), "Feb 29, 2024");
    assert_eq!(date(1_735_689_599), "Dec 31, 2024");
}
