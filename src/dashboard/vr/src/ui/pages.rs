//! The store, the friends, the downloads, the news and the screenshots.
use super::*;
use crate::{art::Art, library::Game};
use home::{ago, in_order, now, unique};
use kit::{Look, is_playing, presence};

/// Steam's level colours, a new one every ten levels.
fn level_colour(level: u64) -> u32 {
    const TENS: [u32; 10] =
        [0x9b9b9b, 0xc02942, 0xd95b43, 0xfecc23, 0x467a3c, 0x4e8ddb, 0x7652c9, 0xc252c9, 0x8a3d5b, 0x997c52];
    TENS[(level / 10 % 10) as usize]
}

// four across the page
const COL: i32 = (RIGHT - LEFT + 12) / 4;
const AREA: Rect = Rect(LEFT, 48, RIGHT - LEFT, SURFACE - 48);

impl Panel {
    /// The store front: today's offer large, then its lists in fours. Steam's store is a web browser, which this panel
    /// cannot draw: buying and a game's store page are Steam's.
    pub(super) fn store_page(&mut self, p: &Pen) {
        p.block(Rect(MAIN_X, TOPBAR_H, MAIN_W, H as i32 - TOPBAR_H), 0x000000);
        let rows = self.rows.clone();
        let Some(top) = rows.first() else {
            return self.empty(p, AREA, Icon::Store, "The store is not answering");
        };
        const HERO: i32 = 190;
        const HEAD: i32 = 38;
        const PITCH: i32 = 166;
        let lists: Vec<(&str, Vec<&Row>)> =
            [("Special", "Special Offers"), ("New release", "New Releases"), ("Top seller", "Top Sellers")]
                .into_iter()
                .map(|(key, name)| (name, rows[1..].iter().filter(|r| r.saved == key).collect::<Vec<_>>()))
                .filter(|v| !v.1.is_empty())
                .collect();
        let height = HERO + lists.iter().map(|v| HEAD + v.1.len().div_ceil(4) as i32 * PITCH).sum::<i32>();
        let scroll = self.set_scroll_max((height - AREA.3).max(0) as f32);
        let clip = Rect(AREA.0 - 4, AREA.1 - 4, AREA.2 + 8, AREA.3 + 4);
        // a game you own opens its page; another, its page in Steam
        let owned: std::collections::HashSet<u32> = self.catalog.iter().map(|g| g.id).collect();
        let to = |row: &Row| if owned.contains(&row.app) { Go(View::Game(row.app)) } else { Steam };
        self.with_clip(p, clip, |this| {
            let mut y = AREA.1 - scroll;
            if y + HERO > AREA.1 {
                let r = Rect(LEFT, y, AREA.2, HERO - 18);
                let cmd = to(top);
                let on = (cmd != Steam || this.steam) && this.zone(r, cmd);
                p.block(r, 0x1b2838);
                let picture = Rect(r.0, r.1, 368, r.3);
                if !matches!(this.photo(p, picture, &top.key), Art::Ready(_)) {
                    p.icon(picture.0 + 184, picture.1 + 86, Icon::Store, DIM, CARD);
                }
                let x = picture.right() + 28;
                let w = r.right() - x - 16;
                p.title(Rect(x, y + 22, w, 20), 13, BLUE, "FEATURED TODAY");
                p.title(Rect(x, y + 46, w, 40), 26, LIGHT, &top.title);
                this.sale_tag(p, x, y + 98, w, 17, top);
                if on {
                    this.ring(p, r);
                }
            }
            y += HERO;
            for (name, list) in &lists {
                if y + HEAD > clip.1 && y < clip.bottom() {
                    p.title(Rect(LEFT, y, AREA.2, 24), 18, LIGHT, name);
                }
                y += HEAD;
                for (i, row) in list.iter().enumerate() {
                    let i = i as i32;
                    let r = Rect(LEFT + i % 4 * COL, y + i / 4 * PITCH, COL - 12, 100);
                    if r.1 < clip.bottom() && r.1 + PITCH > clip.1 {
                        this.store_card(p, r, row, to(row));
                    }
                }
                y += list.len().div_ceil(4) as i32 * PITCH;
            }
        });
        p.scrollbar(Rect(RIGHT + 5, AREA.1, 4, AREA.3 - 12), self.scroll, self.scroll_max);
    }

    /// Your profile, shaped like the card Steam shows over a friend: picture, name and status, level ring and featured
    /// badge; under it what the panel knows of your games. Steam's own profile page is a web page.
    pub(super) fn profile_page(&mut self, p: &Pen) {
        self.actions(p, &[(Icon::Friends, "Friends", Go(View::Friends)), (Icon::Refresh, "Refresh", RefreshPage)]);
        let rows = self.rows.clone();
        let Some(me) = rows.first() else {
            return self.empty(p, AREA, Icon::Friends, "Steam is not answering");
        };
        p.block(Rect(MAIN_X, TOPBAR_H, MAIN_W, 188), 0x151a21);
        let face = Rect(LEFT, 62, 144, 144);
        self.avatar(p, face, me);
        let x = face.right() + 28;
        p.title(Rect(x, 78, 420, 36), 28, LIGHT, &me.title);
        let state = if is_playing(&me.detail) { format!("In-Game · {}", me.detail) } else { me.detail.clone() };
        p.label(Rect(x, 120, 420, 22), 16, presence(me), &state);
        if let Some(badge) = rows.get(1) {
            p.block(Rect(x, 156, 420, 50), 0x23262e);
            p.title(Rect(x + 14, 162, 392, 20), 14, LIGHT, &badge.title);
            p.label(Rect(x + 14, 183, 392, 18), 12, SUB, &badge.detail);
        }
        if me.time > 0 {
            let (cx, cy) = (RIGHT - 70, 118);
            p.circle(cx, cy, 36, level_colour(me.time));
            p.circle(cx, cy, 32, 0x151a21);
            p.put(Rect(cx - 36, cy - 18, 72, 36), 24, LIGHT, true, Align::Center, &me.time.to_string());
            p.put(Rect(cx - 70, cy + 46, 140, 20), 13, SUB, false, Align::Center, "Steam Level");
        }

        let friends = &self.home_friends;
        let online = friends.iter().filter(|f| f.detail != "Offline").count();
        let hours = self.catalog.iter().map(|g| g.recent).sum::<u64>() as f64 / 60.;
        let tiles = [
            ("Games", self.catalog.len().to_string()),
            ("Friends", friends.len().to_string()),
            ("Online now", online.to_string()),
            ("Hours, last two weeks", format!("{hours:.1}")),
        ];
        for (i, (name, value)) in tiles.into_iter().enumerate() {
            let r = Rect(LEFT + i as i32 * COL, 244, COL - 12, 70);
            p.block(r, 0x151a21);
            p.title(Rect(r.0 + 14, r.1 + 10, r.2 - 28, 30), 22, LIGHT, &value);
            p.label(Rect(r.0 + 14, r.1 + 43, r.2 - 28, 18), 12, SUB, name);
        }

        let mut played: Vec<Game> = self.catalog.iter().filter(|g| g.last > 0).cloned().collect();
        played.sort_by_key(|g| std::cmp::Reverse(g.last));
        if played.is_empty() {
            return;
        }
        p.title(Rect(LEFT, 334, 400, 24), 18, LIGHT, "Recent Activity");
        for (i, g) in played.iter().take(4).enumerate() {
            let r = Rect(LEFT + i as i32 * COL, 370, COL - 12, 100);
            let on = self.zone(r, Go(View::Game(g.id)));
            self.game_art(p, r, g.id, &g.title);
            p.title(Rect(r.0, 480, r.2, 20), 13, LIGHT, &g.title);
            p.label(Rect(r.0, 501, r.2, 18), 12, SUB, &home::played(g.minutes));
            if on {
                self.ring(p, r);
            }
        }
    }

    /// Friends & Chat as on the headset: on the left the list under its icon tabs, on the right whom it is about, the
    /// chat's space and the quick message bar. Rows are Home's friend chips: a 31 px avatar, its status bar, two lines.
    pub(super) fn friends_page(&mut self, p: &Pen) {
        self.actions(p, &[(Icon::Refresh, "Refresh", RefreshPage)]);
        let source = if self.rows.is_empty() { &self.home_friends } else { &self.rows };
        let friends: Vec<Row> = in_order(source)
            .into_iter()
            .map(|v| v.1)
            .filter(|r| match self.friends_filter {
                1 => r.active,
                2 => is_playing(&r.detail),
                _ => true,
            })
            .collect();
        const LIST: i32 = 260;
        let pane = Rect(MAIN_X + LIST, TOPBAR_H, MAIN_W - LIST, SURFACE - TOPBAR_H);
        p.block(Rect(MAIN_X, TOPBAR_H, LIST, SURFACE - TOPBAR_H), 0x10141a);
        p.block(pane, 0x0a0d11);
        let heading = ["Friends", "Online", "Playing"][self.friends_filter.min(2)];
        p.title(Rect(MAIN_X + 14, 46, LIST - 28, 28), 20, LIGHT, heading);
        for (i, icon) in [Icon::Friends, Icon::Bell, Icon::Play].into_iter().enumerate() {
            let r = Rect(MAIN_X + 14 + i as i32 * 44, 78, 36, 28);
            let on = self.zone(r, FriendsFilter(i));
            if on {
                p.shade(r, 0xffffff, 0.15, 4);
            }
            let ink = if on || i == self.friends_filter { 0xffffff } else { DIM };
            p.icon(r.0 + 18, r.1 + 14, icon, ink, BG);
        }
        let area = Rect(MAIN_X + 8, 114, LIST - 16, SURFACE - 114);
        if friends.is_empty() {
            return self.empty(p, pane, Icon::Friends, "Nobody here right now");
        }
        let chosen = self.selected_friend.min(friends.len() - 1);
        self.list(p, area, 40, friends.len(), |this, i, y| {
            let (r, row) = (Rect(area.0, y, area.2, 38), &friends[i]);
            let on = this.zone(r, SelectFriend(i));
            if on || i == chosen {
                p.shade(r, 0xacb2c9, 0.14, 0);
            }
            this.avatar(p, Rect(r.0 + 6, r.1 + 4, 31, 31), row);
            p.title(Rect(r.0 + 48, r.1 + 3, r.2 - 54, 17), 13, LIGHT, &row.title);
            p.label(Rect(r.0 + 48, r.1 + 20, r.2 - 54, 15), 11, presence(row), &row.detail);
        });

        let f = &friends[chosen];
        let head = Rect(pane.0, pane.1, pane.2, 56);
        p.block(head, 0x1b2027);
        p.block(Rect(head.0, head.1, 3, head.3), BLUE);
        self.avatar(p, Rect(head.0 + 14, head.1 + 10, 36, 36), f);
        p.title(Rect(head.0 + 62, head.1 + 9, head.2 - 200, 20), 15, LIGHT, &f.title);
        let text = if is_playing(&f.detail) { format!("In-Game · {}", f.detail) } else { f.detail.clone() };
        p.label(Rect(head.0 + 62, head.1 + 30, head.2 - 200, 18), 12, presence(f), &text);
        // Steam's "more" and "invite" buttons, both of which open its chat.
        let steam = self.steam;
        for (i, icon) in [Icon::Menu, Icon::Friends].into_iter().enumerate() {
            if !steam {
                break;
            }
            let r = Rect(head.right() - 108 + i as i32 * 52, head.1 + 12, 44, 32);
            let on = self.zone(r, Steam);
            p.round(r, if on { FOCUS } else { RAISED }, 2);
            p.icon(r.0 + 22, r.1 + 16, icon, if on { INK } else { LIGHT }, RAISED);
        }
        // The panel cannot read the chat's history: it says so, rather than draw one.
        let empty = Rect(pane.0, pane.1 + 200, pane.2, 22);
        p.put(empty, 13, DIM, false, Align::Center, "Messages are read in Steam's chat");
        let bar = Rect(pane.0, SURFACE - 52, pane.2, 52);
        let on = steam && self.zone(bar, Steam);
        p.block(bar, if on { RAISED } else { 0x171b21 });
        p.put(bar, 12, if on { LIGHT } else { SUB }, false, Align::Center, "Hold Y to send a quick message");
        p.icon(bar.right() - 30, bar.1 + 26, Icon::Next, if on { LIGHT } else { DIM }, CARD);
    }

    /// Steam's Downloads page (measured 2026-12-14): the download under way fills the top down to a line at y 240,
    /// then "Up Next" and what waits for later, each under its own heading.
    pub(super) fn downloads_page(&mut self, p: &Pen) {
        let waiting = self.rows.iter().any(|r| matches!(r.key.as_str(), "active" | "queued"));
        let held = self.rows.iter().any(|r| r.key == "paused");
        let mut buttons = vec![(Icon::Refresh, "Refresh", RefreshPage)];
        if held {
            buttons.push((Icon::Play, "Resume All", Transfer("resume", 0)));
        } else if waiting {
            buttons.push((Icon::Minus, "Pause All", Transfer("pause", 0)));
        }
        self.actions(p, &buttons);
        // The top is a surface of its own, shadow under it, download or not.
        p.shade(Rect(MAIN_X, 240, MAIN_W, 8), 0, 0.3, 0);
        p.block(Rect(MAIN_X, TOPBAR_H, MAIN_W, 240 - TOPBAR_H), BG);
        let rows = self.rows.clone();
        let now = rows.iter().position(|r| matches!(r.key.as_str(), "active" | "paused"));
        if let Some(row) = now.map(|i| &rows[i]) {
            let art = Rect(LEFT, 58, 342, 160);
            self.game_art(p, art, row.app, &row.title);
            let (x, w) = (art.right() + 24, RIGHT - art.right() - 24);
            p.title(Rect(x, 70, w, 28), 20, LIGHT, &row.title);
            p.label(Rect(x, 104, w, 18), 13, SUB, &row.detail);
            p.round(Rect(x, 136, w, 6), RAISED, 3);
            let ink = if row.active { BLUE } else { DIM };
            p.round(Rect(x, 136, (w * row.time as i32 / 100).max(6), 6), ink, 3);
            let r = Rect(x, 172, 110, 36);
            self.button(p, r, Look::Plain, None, "Remove", Transfer("remove", row.app));
        }
        let cap = Rect(LEFT - 3, 220, 266, 20);
        p.block(cap, 0x1a3f66);
        let (lead, this) = ("MANAGING DOWNLOADS FOR ", "THIS DEVICE");
        let lead_w = p.width(10, true, lead) + 3;
        let x = cap.0 + (cap.2 - lead_w - p.width(10, true, this)) / 2;
        p.title(Rect(x, cap.1, lead_w + 4, cap.3), 10, LIGHT, lead);
        p.title(Rect(x + lead_w, cap.1, cap.2, cap.3), 10, BLUE, this);
        p.shade(Rect(MAIN_X, 240, MAIN_W, 1), 0xffffff, 0.06, 0);

        // Headings and rows share one pitch, so the whole lower half scrolls as one list.
        enum Item {
            Head(&'static str, usize),
            Nothing,
            Game(usize),
        }
        let mut items = Vec::new();
        for (name, keys) in [("Up Next", &["queued"][..]), ("Scheduled", &["stopped", "later"]), ("Completed", &["done"])] {
            let these: Vec<usize> = (0..rows.len()).filter(|&i| keys.contains(&rows[i].key.as_str())).collect();
            if these.is_empty() && name != "Up Next" {
                continue;
            }
            items.push(Item::Head(name, these.len()));
            if these.is_empty() {
                items.push(Item::Nothing);
            }
            items.extend(these.into_iter().map(Item::Game));
        }
        let area = Rect(LEFT, 242, RIGHT - LEFT, SURFACE - 242);
        self.list(p, area, 56, items.len(), |this, i, y| match items[i] {
            Item::Head(name, n) => {
                p.medium(Rect(LEFT - 3, y + 11, 200, 34), 21, LIGHT, name);
                let x = LEFT - 3 + p.width(21, false, name) + 8;
                let count = format!("({n})");
                p.label(Rect(x, y + 14, 60, 30), 13, MUTED, &count);
                let from = x + p.width(13, false, &count) + 10;
                p.shade(Rect(from, y + 27, RIGHT - from, 2), 0x67707b, 0.3, 0);
            }
            Item::Nothing => {
                let r = Rect(LEFT + 1, y - 9, area.2, 22);
                p.label(r, 15, mix(0xffffff, SURFACE2, 0.5), "There are no downloads in the queue");
            }
            Item::Game(at) => {
                let (r, row) = (Rect(LEFT, y, area.2, 50), &rows[at]);
                this.game_art(p, Rect(r.0, r.1 + 2, 96, 45), row.app, &row.title);
                let mut right = r.right() - 4;
                if row.key != "done" && row.key != "later" {
                    right -= 92;
                    let b = Rect(right, r.1 + 8, 92, 34);
                    this.button(p, b, Look::Plain, None, "Remove", Transfer("remove", row.app));
                }
                if row.key != "done" {
                    // Steam's one square button that starts it now
                    right -= 42;
                    this.knob(p, Rect(right, r.1 + 8, 34, 34), Icon::Downloads, Transfer("now", row.app));
                }
                let w = right - r.0 - 120;
                p.title(Rect(r.0 + 112, r.1 + 6, w, 20), 14, LIGHT, &row.title);
                let ink = if row.key == "done" { GREEN } else { SUB };
                p.label(Rect(r.0 + 112, r.1 + 27, w, 18), 12, ink, &row.detail);
            }
        });
    }

    /// A line with a picture on the left, a title, and a small text under it.
    fn line(&self, p: &Pen, r: Rect, on: bool, lead: i32, title: &str, text: &str, ink: u32) {
        p.title(Rect(r.0 + lead, r.1 + 14, r.2 - lead - 60, 24), 16, LIGHT, title);
        p.label(Rect(r.0 + lead, r.1 + 41, r.2 - lead - 60, 20), 13, ink, text);
        p.icon(r.right() - 28, r.1 + r.3 / 2, Icon::Next, DIM, PANEL);
        if on {
            self.ring(p, r);
        }
    }
    fn post_line(&mut self, p: &Pen, y: i32, post: &crate::news::Post, time: u64) {
        let r = Rect(LEFT, y, AREA.2, 72);
        let on = self.zone(r, Go(View::Article(post.gid)));
        p.round(r, PANEL, 2);
        p.outline(r, BORDER, 2, 1);
        let game = self.game_title(post.id);
        self.game_art(p, Rect(r.0 + 8, r.1 + 8, 120, 56), post.id, &game);
        self.line(p, r, on, 144, &post.title, &format!("{game}  ·  {}", ago(post.time, time)), SUB);
    }
    pub(super) fn news_page(&mut self, p: &Pen) {
        let (posts, time) = (unique(&self.posts), now());
        if posts.is_empty() {
            return self.empty(p, AREA, Icon::News, "No news from your games yet");
        }
        self.list(p, AREA, 84, posts.len(), |this, i, y| this.post_line(p, y, &posts[i], time));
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
            let art = if face { Rect(r.0 + 42, r.1 + 10, 56, 56) } else { Rect(r.0 + 10, r.1 + 10, 120, 56) };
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
            p.title(Rect(r.0 + 150, r.1 + 14, r.2 - 210, 24), 16, ink, &row.title);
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
        p.label(Rect(x, 72, RIGHT - x, 22), 14, SUB, &format!("{game}  ·  {}", ago(post.time, now())));
        p.wrap(Rect(x, 102, RIGHT - x, 80), 22, LIGHT, 32, 2, &post.title);
        self.button(p, Rect(x, 192, 180, 46), Look::Plain, Some(Icon::Library), "Open game", Go(View::Game(id)));
        let text = if post.summary.is_empty() { "Steam gives no summary for this one." } else { &post.summary };
        p.wrap(Rect(LEFT, 264, RIGHT - LEFT, 250), 17, 0xc6d0db, 29, 8, text);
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
                (83, "Here's where you'll find the screenshots, clips, and game"),
                (114, "recordings you've taken in game."),
            ] {
                p.put(Rect(x - 20, y, width + 40, 31), 24, 0xdcdedf, true, Align::Center, line);
            }
            let about = "Screenshots you take while in game show up here.";
            p.put(Rect(x, 169, width, 16), 14, 0xb8bcbf, false, Align::Center, about);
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
        for (x, icon, to) in [(LEFT + 8, Icon::Back, i.checked_sub(1)), (RIGHT - 52, Icon::Next, Some(i + 1))] {
            if let Some(to) = to.filter(|to| *to < self.shots.len()) {
                self.knob(p, Rect(x, 262, 44, 44), icon, ShowShot(to));
            }
        }
        let title = self.catalog.iter().find(|g: &&Game| g.id == id).map_or("Screenshot", |g| &g.title);
        let text = format!("{title}  ·  {} of {}", i + 1, self.shots.len());
        p.put(Rect(r.0, 506, r.2, 22), 14, SUB, false, Align::Center, &text);
    }
}
