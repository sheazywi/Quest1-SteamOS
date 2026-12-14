//! The store, the friends, the downloads, the news and the screenshots.
use super::*;
use crate::{art::Art, library::Game};
use home::{ago, in_order, now, unique};
use kit::{Look, is_playing, presence};

const AREA: Rect = Rect(LEFT, 66, RIGHT - LEFT, SURFACE - 66);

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
                p.round(r, PANEL, 10);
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
        let tabs = [("All", FriendsFilter(0)), ("Online", FriendsFilter(1)), ("Playing", FriendsFilter(2))];
        self.choices(p, LEFT, 64, 34, &tabs, self.friends_filter);
        let area = Rect(LEFT, 110, 320, SURFACE - 110);
        if friends.is_empty() {
            return self.empty(p, AREA, Icon::Friends, "Nobody here right now");
        }
        let chosen = self.selected_friend.min(friends.len() - 1);
        self.list(p, area, 62, friends.len(), |this, i, y| {
            let (r, row) = (Rect(LEFT, y, 320, 58), &friends[i]);
            let on = this.zone(r, SelectFriend(i));
            if on || i == chosen {
                p.round(r, if i == chosen { RAISED } else { PANEL }, 10);
            }
            this.avatar(p, Rect(r.0 + 8, r.1 + 8, 42, 42), row);
            p.title(Rect(r.0 + 66, r.1 + 8, 244, 22), 15, LIGHT, &row.title);
            p.label(Rect(r.0 + 66, r.1 + 31, 244, 18), 13, presence(row), &row.detail);
            if on {
                this.ring(p, r);
            }
        });

        let f = &friends[chosen];
        let card = Rect(428, 110, RIGHT - 428, 406);
        p.round(card, PANEL, 12);
        self.avatar(p, Rect(card.0 + 24, card.1 + 24, 96, 96), f);
        p.title(Rect(card.0 + 146, card.1 + 34, 410, 36), 26, LIGHT, &f.title);
        let text = if is_playing(&f.detail) { format!("Playing {}", f.detail) } else { f.detail.clone() };
        p.label(Rect(card.0 + 146, card.1 + 74, 410, 26), 16, presence(f), &text);
        let game = self.catalog.iter().find(|g| g.title.eq_ignore_ascii_case(&f.detail)).cloned();
        if let Some(g) = game {
            let r = Rect(card.0 + 24, card.1 + 146, 368, 172);
            if self.zone(r, Go(View::Game(g.id))) {
                self.game_art(p, r, g.id, &g.title);
                self.ring(p, r);
            } else {
                self.game_art(p, r, g.id, &g.title);
            }
            p.wrap(Rect(r.right() + 18, r.1 + 10, 142, 120), 14, SUB, 22, 4, "You have this game too.");
        }
        if self.steam {
            let r = Rect(card.0 + 24, card.bottom() - 68, 250, 46);
            self.button(p, r, Look::Primary, Some(Icon::Steam), "Chat in Steam", Steam);
        }
    }

    pub(super) fn downloads_page(&mut self, p: &Pen) {
        self.actions(p, &[(Icon::Steam, "Open Steam", Steam), (Icon::Refresh, "Refresh", RefreshPage)]);
        if self.rows.is_empty() {
            return self.empty(p, AREA, Icon::Downloads, "Nothing to download: everything is up to date");
        }
        let rows = self.rows.clone();
        self.list(p, AREA, 84, rows.len(), |this, i, y| {
            let (r, row) = (Rect(LEFT, y, AREA.2, 76), &rows[i]);
            p.round(r, PANEL, 10);
            let game = this.catalog.iter().find(|g| g.title.eq_ignore_ascii_case(&row.title)).map(|g| g.id);
            let art = Rect(r.0 + 10, r.1 + 10, 120, 56);
            match game {
                Some(id) => {
                    this.game_art(p, art, id, &row.title);
                }
                None => {
                    p.round(art, CARD, 6);
                    p.icon(art.0 + 60, art.1 + 28, Icon::Downloads, DIM, CARD);
                }
            }
            p.title(Rect(r.0 + 150, r.1 + 14, 560, 24), 16, LIGHT, &row.title);
            let done = row.detail.trim_end_matches('%').parse::<i32>().ok().filter(|v| *v > 0);
            p.put(Rect(r.right() - 220, r.1 + 14, 200, 24), 15, SUB, done.is_some(), Align::Right, &row.detail);
            if let Some(v) = done {
                let w = AREA.2 - 170;
                p.round(Rect(r.0 + 150, r.1 + 50, w, 8), 0x2f3b48, 4);
                p.round(Rect(r.0 + 150, r.1 + 50, (w * v.min(100) / 100).max(8), 8), BLUE, 4);
            } else {
                p.label(Rect(r.0 + 150, r.1 + 42, 400, 20), 13, DIM, "Waiting for its turn");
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
        let r = Rect(LEFT, y, AREA.2, 76);
        let on = self.zone(r, Go(View::Article(post.gid)));
        p.round(r, PANEL, 10);
        let game = self.game_title(post.id);
        self.game_art(p, Rect(r.0 + 10, r.1 + 10, 120, 56), post.id, &game);
        self.line(p, r, on, 150, &post.title, &format!("{game}  ·  {}", ago(post.time, time)), SUB);
    }
    pub(super) fn news_page(&mut self, p: &Pen) {
        let (posts, time) = (unique(&self.posts), now());
        if posts.is_empty() {
            return self.empty(p, AREA, Icon::News, "No news from your games yet");
        }
        self.list(p, AREA, 84, posts.len(), |this, i, y| this.post_line(p, y, &posts[i], time));
    }
    pub(super) fn notifications_page(&mut self, p: &Pen) {
        let friends: Vec<Row> = in_order(&self.rows).into_iter().map(|v| v.1).filter(|r| r.active).take(6).collect();
        let (mut posts, time) = (unique(&self.posts), now());
        posts.truncate(6);
        if friends.is_empty() && posts.is_empty() {
            return self.empty(p, AREA, Icon::Bell, "No notifications");
        }
        self.list(p, AREA, 84, friends.len() + posts.len(), |this, i, y| {
            let Some(f) = friends.get(i) else {
                return this.post_line(p, y, &posts[i - friends.len()], time);
            };
            let r = Rect(LEFT, y, AREA.2, 76);
            let on = this.zone(r, Go(View::Friends));
            p.round(r, PANEL, 10);
            this.avatar(p, Rect(r.0 + 46, r.1 + 14, 48, 48), f);
            let text = if is_playing(&f.detail) { format!("is playing {}", f.detail) } else { f.detail.clone() };
            this.line(p, r, on, 150, &f.title, &text, presence(f));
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
        let n = self.shots.len();
        if n == 0 {
            return self.empty(p, AREA, Icon::Media, "No screenshots yet");
        }
        self.list(p, AREA, 182, n.div_ceil(3), |this, row, y| {
            for col in 0..3.min(n - row * 3) {
                let i = row * 3 + col;
                let r = Rect(LEFT + col as i32 * 310, y, 300, 170);
                let on = this.zone(r, Go(View::Shot(i)));
                let path = this.shots[i].2.clone();
                let art = this.covers.file(&path, r.2, r.3);
                this.picture(p, r, &art);
                if on {
                    this.ring(p, r);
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
