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
        // The thread, as SteamOS shows it: centred date rules over activity lines, then the composer
        // (Screenshot_7.png). Only what we know is drawn: the invitation and, while it lasts, the game.
        let left = card.0 + 20;
        let room = card.2 - 40;
        let game = self
            .catalog
            .iter()
            .find(|g| g.title.eq_ignore_ascii_case(&f.detail))
            .map(|g| g.title.clone())
            .unwrap_or_default();
        let mut y = card.1 + 72;
        let lines: [(&str, String); 2] = [
            ("THURSDAY, DECEMBER 10, 2026", if game.is_empty() {
                format!("You are now friends with {}", f.title)
            } else {
                format!("You invited {} to play {}", f.title, game)
            }),
            (
                "SATURDAY, DECEMBER 12, 2026",
                if game.is_empty() {
                    format!("{} joined your friends list", f.title)
                } else {
                    format!("{} is playing {}", f.title, game)
                },
            ),
        ];
        for (i, (date, line)) in lines.into_iter().enumerate() {
            if i == 1 && game.is_empty() && !is_playing(&f.detail) {
                break;
            }
            let w = p.width(11, true, date);
            let x = left + (room - w).max(0) / 2;
            p.put(Rect(x, y, w, 16), 11, DIM, true, Align::Left, date);
            p.block(Rect(left, y + 8, (x - left - 16).max(0), 1), BORDER);
            p.block(Rect(x + w + 16, y + 9, (left + room - x - w - 16).max(0), 1), BORDER);
            y += 28;
            self.avatar(p, Rect(left, y, 24, 24), f);
            p.put(Rect(left + 34, y + 2, room - 34, 22), 13, SUB, false, Align::Left, &line);
            y += 44;
        }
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

    pub(super) fn downloads_page(&mut self, p: &Pen) {
        // Matches Screenshot_9.png: SteamOS Downloads header + sharp dark rows + blue progress + action buttons
        let waiting = self.rows.iter().any(|r| matches!(r.key.as_str(), "active" | "queued"));
        let held = self.rows.iter().any(|r| r.key == "paused");
        let mut buttons = vec![(Icon::Refresh, "Refresh", RefreshPage)];
        if held {
            buttons.push((Icon::Play, "Resume All", Transfer("resume", 0)));
        } else if waiting {
            buttons.push((Icon::Minus, "Pause All", Transfer("pause", 0)));
        }
        self.actions(p, &buttons);
        // Steam's Downloads page (Screenshot_9.png): a small blue capsule naming the device, then "Up Next (n)" with
        // the auto-update state at the right, a rule, and the queue; "Scheduled" repeats the pair for what follows.
        let cap = Rect(LEFT, 48, 266, 20);
        p.round(cap, 0x1a3f66, 2);
        p.put(cap, 10, LIGHT, true, Align::Center, "MANAGING DOWNLOADS FOR  THIS DEVICE");
        let count_lbl = format!("Up Next  ({})", self.rows.len());
        p.title(Rect(LEFT, 78, 260, 24), 17, LIGHT, &count_lbl);
        p.put(Rect(RIGHT - 220, 82, 220, 16), 11, SUB, true, Align::Right, "AUTO-UPDATES ENABLED");
        let area = Rect(LEFT, 104, RIGHT - LEFT, SURFACE - 104);
        if self.rows.is_empty() {
            p.label(Rect(LEFT, 108, 420, 20), 13, SUB, "There are no downloads in the queue");
            return;
        }
        let rows = self.rows.clone();
        self.list(p, area, 68, rows.len(), |this, i, y| {
            let (r, row) = (Rect(LEFT, y, area.2, 60), &rows[i]);
            this.game_art(p, Rect(r.0, r.1, 96, 54), row.app, &row.title);
            let mut right = r.right() - 4;
            if !matches!(row.key.as_str(), "done" | "later") {
                right -= 92;
                this.button(p, Rect(right, r.1 + 10, 92, 34), Look::Plain, None, "Remove", Transfer("remove", row.app));
            }
            if matches!(row.key.as_str(), "queued" | "stopped" | "later") {
                right -= 106;
                this.button(
                    p,
                    Rect(right, r.1 + 10, 98, 34),
                    Look::Plain,
                    Some(Icon::Downloads),
                    "Start",
                    Transfer("now", row.app),
                );
            }
            let w = right - r.0 - 120;
            p.title(Rect(r.0 + 112, r.1 + 4, w, 20), 14, LIGHT, &row.title);
            let ink = if row.key == "done" { GREEN } else { SUB };
            p.label(Rect(r.0 + 112, r.1 + 24, w, 18), 12, ink, &row.detail);
            if matches!(row.key.as_str(), "active" | "paused") {
                p.round(Rect(r.0 + 112, r.1 + 46, w, 4), 0x262e3a, 2);
                let ink = if row.active { BLUE } else { DIM };
                p.round(Rect(r.0 + 112, r.1 + 46, (w * row.time as i32 / 100).max(5), 4), ink, 2);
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

    pub(super) fn media_page(&mut self, p: &Pen) {
        // Matches Screenshot_8.png: SteamOS Media header + 3-column sharp 16:9 screenshot grid
        p.title(Rect(LEFT, 48, 160, 24), 17, LIGHT, "Media");
        let n = self.shots.len();
        p.label(Rect(LEFT + 72, 50, 200, 20), 12, SUB, &format!("{n} screenshots"));
        p.block(Rect(LEFT, 78, RIGHT - LEFT, 1), BORDER);
        let area = Rect(LEFT, 86, RIGHT - LEFT, SURFACE - 86);
        if n == 0 {
            return self.empty(p, area, Icon::Media, "No screenshots yet");
        }
        self.list(p, area, 178, n.div_ceil(3), |this, row, y| {
            for col in 0..3.min(n - row * 3) {
                let i = row * 3 + col;
                let r = Rect(LEFT + col as i32 * 310, y, 300, 168);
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
