//! The store, the friends, the downloads, the news and the screenshots.
use super::*;
use crate::{art::Art, library::Game};
use home::{ago, in_order, now, unique};
use kit::{Look, is_playing, presence};

const AREA: Rect = Rect(LEFT, 48, RIGHT - LEFT, SURFACE - 48);

impl Panel {
    pub(super) fn store_page(&mut self, p: &Pen) {
        self.actions(p, &[(Icon::Steam, "Open Steam", Steam), (Icon::Refresh, "Refresh", RefreshPage)]);
        let rows = self.rows.clone();
        let Some(top) = rows.first() else {
            return self.empty(p, AREA, Icon::Store, "The store is not answering");
        };
        // The first one large, the others in fours under it; all of it scrolls.
        let cards = &rows[1..];
        const HERO: i32 = 190;
        const PITCH: i32 = 168;
        let lines = cards.len().div_ceil(4) as i32;
        let scroll = self.set_scroll_max((HERO + lines * PITCH - AREA.3).max(0) as f32);
        let clip = Rect(AREA.0 - 4, AREA.1 - 4, AREA.2 + 8, AREA.3 + 4);
        self.with_clip(p, clip, |this| {
            let y = AREA.1 - scroll;
            if y + HERO > AREA.1 {
                let r = Rect(LEFT, y, AREA.2, HERO - 18);
                let on = this.steam && this.zone(r, Steam);
                p.round(r, PANEL, 2);
                p.outline(r, BORDER, 2, 1);
                let picture = Rect(r.0, r.1, 368, r.3);
                if !matches!(this.photo(p, picture, &top.key), Art::Ready(_)) {
                    p.icon(picture.0 + 184, picture.1 + 86, Icon::Store, DIM, CARD);
                }
                let x = picture.right() + 28;
                p.title(Rect(x, y + 22, 490, 20), 13, BLUE, "FEATURED TODAY");
                p.title(Rect(x, y + 46, 490, 40), 26, LIGHT, &top.title);
                this.sale_tag(p, x, y + 98, 490, 17, top);
                if on {
                    this.ring(p, r);
                }
            }
            for (i, row) in cards.iter().enumerate() {
                let i = i as i32;
                let r = Rect(LEFT + i % 4 * 233, y + HERO + i / 4 * PITCH, 221, 103);
                if r.1 < clip.bottom() && r.1 + PITCH > clip.1 {
                    this.store_card(p, r, row, Steam);
                }
            }
        });
        p.scrollbar(Rect(RIGHT + 5, AREA.1, 4, AREA.3 - 12), self.scroll, self.scroll_max);
    }

    pub(super) fn friends_page(&mut self, p: &Pen) {
        self.actions(p, &[(Icon::Steam, "Open Steam", Steam), (Icon::Refresh, "Refresh", RefreshPage)]);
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
        // Matches Screenshot_7.png: flush dark #0b1016 Friends List pane + right Chat / Profile pane
        let left_w = 276;
        p.block(Rect(MAIN_X + 1, TOPBAR_H + 1, left_w + 18, SURFACE - TOPBAR_H - 2), 0x0b1016);
        p.block(Rect(MAIN_X + left_w + 19, TOPBAR_H + 1, 1, SURFACE - TOPBAR_H - 2), 0x1c232d);
        p.title(Rect(LEFT - 8, 46, 180, 24), 16, LIGHT, "Friends");
        let tabs = [("ALL", FriendsFilter(0)), ("ONLINE", FriendsFilter(1)), ("PLAYING", FriendsFilter(2))];
        self.choices(p, LEFT - 8, 74, 26, &tabs, self.friends_filter);
        let area = Rect(LEFT - 8, 108, left_w, SURFACE - 108);
        if friends.is_empty() {
            return self.empty(p, AREA, Icon::Friends, "Nobody here right now");
        }
        let chosen = self.selected_friend.min(friends.len() - 1);
        self.list(p, area, 46, friends.len(), |this, i, y| {
            let (r, row) = (Rect(LEFT - 8, y, left_w, 42), &friends[i]);
            let on = this.zone(r, SelectFriend(i));
            if on || i == chosen {
                p.block(r, if i == chosen { 0x1d2530 } else { 0x141a22 });
            }
            if i == chosen {
                p.block(Rect(r.0, r.1, 3, r.3), BLUE);
            }
            this.avatar(p, Rect(r.0 + 10, r.1 + 5, 32, 32), row);
            p.title(Rect(r.0 + 50, r.1 + 4, left_w - 58, 17), 13, LIGHT, &row.title);
            p.label(Rect(r.0 + 50, r.1 + 21, left_w - 58, 15), 11, presence(row), &row.detail);
            if on {
                p.outline(r, FOCUS, 1, 1);
            }
        });

        let f = &friends[chosen];
        let card = Rect(MAIN_X + left_w + 20, TOPBAR_H + 1, MAIN_W - left_w - 21, SURFACE - TOPBAR_H - 2);
        p.block(card, 0x0e141b);
        p.block(Rect(card.0, card.1, card.2, 58), 0x181f28);
        p.block(Rect(card.0, card.1 + 58, card.2, 1), 0x222a35);
        p.block(Rect(card.0, card.1, 3, 58), BLUE);
        self.avatar(p, Rect(card.0 + 16, card.1 + 11, 36, 36), f);
        p.title(Rect(card.0 + 64, card.1 + 10, card.2 - 80, 20), 15, LIGHT, &f.title);
        let text = if is_playing(&f.detail) { format!("In-Game · {}", f.detail) } else { f.detail.clone() };
        p.label(Rect(card.0 + 64, card.1 + 31, card.2 - 80, 18), 12, presence(f), &text);
        // The panel cannot read the chat's history: it says so, rather than draw one.
        let (left, room) = (card.0 + 20, card.2 - 40);
        p.put(Rect(left, card.1 + 200, room, 22), 13, DIM, false, Align::Center, "Messages are read in Steam's chat");
        // The composer: SteamOS keeps the field at the bottom of the pane, an arrow at its end.
        let wide = if self.steam { room - 124 } else { room };
        let field = Rect(left, card.bottom() - 58, wide, 40);
        let on = self.steam && self.zone(field, Steam);
        p.round(field, CARD, 2);
        if on {
            p.outline(field, BORDER, 2, 1);
        }
        let hint = "Hold Y to send a quick message";
        p.put(
            Rect(field.0, field.1, field.2 - 44, field.3),
            12,
            if on { SUB } else { DIM },
            false,
            Align::Center,
            hint,
        );
        p.icon(field.right() - 20, field.1 + 20, Icon::Next, if on { LIGHT } else { DIM }, CARD);
        if self.steam {
            let r = Rect(field.right() + 10, field.1, 114, 40);
            self.button(p, r, Look::Primary, Some(Icon::Steam), "Chat", Steam);
        }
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
        p.put(cap, 10, LIGHT, true, Align::Center, "MANAGING DOWNLOADS FOR  THIS DEVICE");
        p.shade(Rect(MAIN_X, 240, MAIN_W, 1), 0xffffff, 0.1, 0);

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
                p.medium(Rect(LEFT - 3, y + 11, 200, 34), 19, LIGHT, name);
                let x = LEFT - 3 + p.width(19, false, name) + 10;
                let count = format!("({n})");
                p.label(Rect(x, y + 14, 60, 30), 14, MUTED, &count);
                let from = x + p.width(14, false, &count) + 10;
                let right = if name == "Up Next" { 834 } else { RIGHT };
                p.shade(Rect(from, y + 27, right - from, 2), 0x67707b, 0.3, 0);
                if name == "Up Next" {
                    let auto = Rect(844, y + 20, RIGHT - 844, 16);
                    p.put(auto, 11, MUTED, true, Align::Right, "AUTO-UPDATES ENABLED");
                }
            }
            Item::Nothing => {
                let r = Rect(LEFT + 1, y - 6, area.2, 22);
                p.label(r, 14, mix(0xffffff, SURFACE2, 0.5), "There are no downloads in the queue");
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
                    right -= 106;
                    let b = Rect(right, r.1 + 8, 98, 34);
                    this.button(p, b, Look::Plain, Some(Icon::Downloads), "Start", Transfer("now", row.app));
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
                p.put(Rect(x, y, width, 31), 22, 0xdcdedf, true, Align::Center, line);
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
