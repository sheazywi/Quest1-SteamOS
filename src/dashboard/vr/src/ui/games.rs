//! The library, the PC's games, the search and a game's own page.
use super::*;
use crate::{art::Art, device::Action, library::Game};
use home::{place, played};
use kit::{Look, Tab};

// Measured on Steam's Library at 1024x608 (2026-12-14): the strip docked under the top bar, the radio row at y 98,
// then a grid from y 162: 134x201 covers, 5 columns 186.2 apart from x 111, rows 243 apart, the first at y 170.
const COLS: i32 = 5;
const COVER_W: i32 = 134;
const COVER_H: i32 = 201;
const ROW: i32 = 243;
const GRID_Y: i32 = 162;

/// How a game can be played, the best way first.
pub(super) fn ways(g: &Game) -> Vec<(Look, Icon, &'static str, Action)> {
    let mut list = vec![];
    if g.pc && g.vr {
        list.push((Icon::Headset, "Play in VR", Action::StreamVr(g.id)));
    }
    if g.pc && !g.vr_only {
        list.push((Icon::Screen, "Play in Theater", Action::Stream(g.id)));
    }
    if g.installed {
        list.push((Icon::Play, "Play here", Action::Start(g.id)));
    }
    list.into_iter()
        .enumerate()
        .map(|(i, (icon, text, action))| (if i == 0 { Look::Play } else { Look::Plain }, icon, text, action))
        .collect()
}
impl Panel {
    /// What one press on a PC game's tile does: Theater, or VR for a game with nothing to show on a screen.
    pub(super) fn play(&self, id: u32) -> Command {
        let vr = self.catalog.iter().any(|g| g.id == id && g.vr_only);
        Run(if vr { Action::StreamVr(id) } else { Action::Stream(id) })
    }
    /// Covers in Steam's grid; pointing at one shows its name over its foot.
    pub(super) fn grid(&mut self, p: &Pen, area: Rect, games: &[usize], open: impl Fn(u32) -> Command) {
        let rows = games.len().div_ceil(COLS as usize);
        self.list(p, area, ROW, rows, |this, row, y| {
            for (col, &at) in games.iter().skip(row * COLS as usize).take(COLS as usize).enumerate() {
                let x = area.0 + 8 + (col as f64 * 186.2) as i32;
                let r = Rect(x, y + 8, COVER_W, COVER_H);
                let g = this.catalog[at].clone();
                p.shade(Rect(r.0, r.1 + 4, r.2 + 2, r.3 + 2), 0, 0.25, 4);
                if this.cover(p, r, &g, open(g.id)) {
                    let foot = Rect(r.0, r.bottom() - 41, r.2, 41);
                    p.shade(foot, 0x0e141b, 0.92, 0);
                    p.put(Rect(foot.0 + 4, foot.1, foot.2 - 8, 41), 14, LIGHT, false, Align::Center, &g.title);
                }
            }
        });
    }
    pub(super) fn library_page(&mut self, p: &Pen) {
        let count = |f: fn(&Game) -> bool| self.catalog.iter().filter(|g| f(g)).count();
        let counts = [self.catalog.len(), count(|g| g.installed), count(|g| g.pc), count(|g| g.recent > 0)];
        let (tab, vr, set_at) = (self.library_tab, self.library_vr, self.library_set);
        let mut tabs: Vec<Tab> = ["ALL GAMES", "INSTALLED", "PC GAMES", "RECENT"]
            .into_iter()
            .zip(counts)
            .enumerate()
            .map(|(i, (name, n))| {
                let chosen = tab == i && set_at == 0;
                Tab { name, width: 0, count: Some(n.to_string()), badge: None, chosen, cmd: LibraryTab(i) }
            })
            .collect();
        if !self.collections.is_empty() {
            let count = Some(self.collections.len().to_string());
            let cmd = LibrarySets(true);
            tabs.push(Tab { name: "COLLECTIONS", width: 0, count, badge: None, chosen: set_at > 0, cmd });
        }
        let step = (LibraryTab(tab.saturating_sub(1)), LibraryTab((tab + 1).min(3)));
        self.tab_strip(p, TOPBAR_H, &tabs, step);
        let kinds = [("ALL", 107, LibraryVr(0)), ("VR", 109, LibraryVr(1)), ("NON-VR", 107, LibraryVr(2))];
        self.radio_bar(p, 98, &kinds, vr);

        let set = set_at.checked_sub(1).and_then(|i| self.collections.get(i)).map(|s| &s.1);
        let mut games: Vec<_> = (0..self.catalog.len())
            .filter(|&i| {
                let g = &self.catalog[i];
                set.is_none_or(|s| s.contains(&g.id)) && (match tab {
                    1 => g.installed,
                    2 => g.pc,
                    3 => g.recent > 0,
                    _ => true,
                }) && (match vr {
                    1 => g.vr,
                    2 => !g.vr,
                    _ => true,
                })
            })
            .collect();
        if self.library_alpha {
            games.sort_by_cached_key(|&i| self.catalog[i].title.to_lowercase())
        }
        let area = Rect(LEFT, GRID_Y, RIGHT - LEFT, SURFACE - GRID_Y);
        if games.is_empty() {
            return self.empty(p, area, Icon::Library, "No games here");
        }
        // Steam's floating sort and filter block, raised above our dock. Its targets come first: it is over the grid.
        let sort = if self.library_alpha { "ALPHABETICAL" } else { "LAST PLAYED" };
        let sort_w = p.width(12, true, sort) + 56;
        let filter_w = if self.collections.is_empty() { 0 } else { 100 };
        let bar = Rect(W as i32 - 8 - sort_w - filter_w - 16, SURFACE - 58, sort_w + filter_w + 16, 56);
        let sr = Rect(bar.0 + 8, bar.1 + 8, sort_w, 40);
        let fr = Rect(sr.right(), sr.1, filter_w, 40);
        let son = self.zone(sr, LibrarySort);
        let fon = filter_w > 0 && self.zone(fr, LibrarySets(true));
        self.grid(p, area, &games, |id| Go(View::Game(id)));
        p.shade(bar, 0, 0.6, 4);
        p.outline(bar, 0x2a2e33, 4, 1);
        for (r, on, icon, text) in [(sr, son, Icon::Sort, sort), (fr, fon, Icon::Menu, "FILTER")] {
            if r.2 == 0 {
                continue;
            }
            if on {
                p.round(r, FOCUS, 4);
            }
            let ink = if on { INK } else { LIGHT };
            p.icon_sized(r.0 + 24, r.1 + 20, 18, icon, ink, BG);
            p.spaced(Rect(r.0 + 41, r.1, r.2 - 41, r.3), 12, ink, 0.5, Align::Left, text);
        }
    }
    /// The user's collections, over the library.
    pub(super) fn sets_popup(&mut self, p: &Pen) {
        let list: Vec<_> = std::iter::once(("All games".to_owned(), LibrarySet(0)))
            .chain(self.collections.iter().enumerate().map(|(i, s)| (format!("{}  {}", s.0, s.1.len()), LibrarySet(i + 1))))
            .take(27)
            .collect();
        self.picker(p, "Collections", &list, Some(self.library_set), LibrarySets(false), |_, _, _, _| false);
    }
    pub(super) fn pc_games(&self) -> Vec<usize> {
        let mut games: Vec<_> = (0..self.catalog.len()).filter(|&i| self.catalog[i].pc).collect();
        games.sort_by_cached_key(|&i| self.catalog[i].title.to_lowercase());
        games
    }
    pub(super) fn search_page(&mut self, p: &Pen) {
        let field = Rect(MAIN_X + 98, 5, 520, 28);
        p.round(field, 0x1d232c, 3);
        p.icon(field.0 + 16, field.1 + 14, Icon::Search, LIGHT, 0x1d232c);
        let hint = "Search for games or profiles...";
        let (text, ink) = if self.query.is_empty() { (hint, SUB) } else { (self.query.as_str(), LIGHT) };
        let w = p.label(Rect(field.0 + 34, field.1, field.2 - 44, 28), 14, ink, text);
        if !self.query.is_empty() {
            p.block(Rect(field.0 + 37 + w, field.1 + 6, 2, 16), BLUE);
        }

        let q = self.query.to_lowercase();
        let games: Vec<_> =
            (0..self.catalog.len()).filter(|&i| self.catalog[i].title.to_lowercase().contains(&q)).collect();
        let area = Rect(LEFT, 66, RIGHT - LEFT, 178);
        if games.is_empty() {
            self.empty(p, area, Icon::Search, "No game with that name");
        } else {
            const PITCH: i32 = 131;
            let width = games.len() as i32 * PITCH - 12;
            let scroll = self.set_scroll_max((width - area.2).max(0) as f32);
            let clip = Rect(LEFT - 4, 62, W as i32 - LEFT + 4, 186);
            let mut name = String::new();
            self.with_clip(p, clip, |this| {
                for (i, &at) in games.iter().enumerate() {
                    let r = Rect(LEFT + i as i32 * PITCH - scroll, 66, 119, 178);
                    if r.intersect(clip).is_none() {
                        continue;
                    }
                    let g = this.catalog[at].clone();
                    if this.cover(p, r, &g, Go(View::Game(g.id))) {
                        name = g.title;
                    }
                }
            });
            if name.is_empty() {
                name = format!("{} game{}", games.len(), if games.len() == 1 { "" } else { "s" });
            }
            p.label(Rect(LEFT, 256, RIGHT - LEFT, 24), 15, SUB, &name);
        }
        for (row, chars) in ["1234567890", "QWERTYUIOP", "ASDFGHJKL\u{8}", "ZXCVBNM .-"].into_iter().enumerate() {
            for (col, ch) in chars.chars().enumerate() {
                let r = Rect(LEFT + col as i32 * 93, 292 + row as i32 * 58, 83, 50);
                self.key(p, r, ch);
            }
        }
    }
    pub(super) fn game_page(&mut self, p: &Pen, id: u32) {
        let Some(g) = self.catalog.iter().find(|g| g.id == id).cloned() else {
            return self.empty(p, Rect(LEFT, 64, RIGHT - LEFT, 400), Icon::Library, "This game is not in the library");
        };
        let r = Rect(LEFT, 62, RIGHT - LEFT, 264);
        let art = self.covers.game(id, r.2, r.3);
        self.glow(p, &art);
        self.game_art(p, r, id, &g.title);
        p.title(Rect(LEFT, 340, RIGHT - LEFT, 36), 26, LIGHT, &g.title);
        p.circle(LEFT + 5, 391, 4, if g.installed || g.pc { GREEN } else { DIM });
        let mut line = format!("{}  ·  {}", place(&g), played(g.minutes));
        if g.recent > 0 {
            line += &format!("  ·  {:.1} h in the last two weeks", g.recent as f64 / 60.);
        }
        if g.vr {
            line += "  ·  VR";
        }
        p.label(Rect(LEFT + 18, 380, RIGHT - LEFT, 22), 15, SUB, &line);

        let mut x = LEFT;
        let mut add = |this: &mut Self, look, icon, text: &str, cmd| {
            this.button(p, Rect(x, 420, 216, 56), look, Some(icon), text, cmd);
            x += 228;
        };
        for (look, icon, text, action) in ways(&g) {
            add(self, look, icon, text, Run(action));
        }
        if g.installed {
            add(self, Look::Plain, Icon::Close, "Uninstall", Uninstall(id));
        } else {
            add(self, Look::Plain, Icon::Downloads, "Install here", Install(id));
        }
        if let Some(gid) = self.posts.iter().find(|post| post.id == id).map(|post| post.gid) {
            add(self, Look::Plain, Icon::News, "Latest news", Go(View::Article(gid)));
        }
        let note = match (g.pc, g.installed) {
            (true, _) if g.vr && !g.vr_only => {
                "VR: you are in the game, through SteamVR on your PC. Theater: a big screen, your controllers are a gamepad."
            }
            (true, _) if g.vr => "Your PC runs the game in SteamVR, and you are in it here.",
            (true, _) => "Your PC runs the game. It plays on a big screen here, and your controllers are a gamepad.",
            (_, true) => "This game runs on the headset itself.",
            _ => "Install it on your PC to play it here through Steam Link, or on the headset itself if it can run there.",
        };
        p.label(Rect(LEFT, 488, RIGHT - LEFT, 22), 14, DIM, note);
        if matches!(art, Art::Missing) {
            self.tint = 0;
        }
    }
}
