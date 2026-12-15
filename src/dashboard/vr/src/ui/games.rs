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
    /// Covers in Steam's grid, a little dim until pointed at: then 141x212, full, over a deeper shadow (measured with
    /// the pointer over one, 2026-12-14).
    pub(super) fn grid(&mut self, p: &Pen, area: Rect, games: &[usize], open: impl Fn(u32) -> Command) {
        let rows = games.len().div_ceil(COLS as usize);
        self.list(p, area, ROW, rows, |this, row, y| {
            for (col, &at) in games.iter().skip(row * COLS as usize).take(COLS as usize).enumerate() {
                let x = area.0 + 8 + (col as f64 * 186.2) as i32;
                let r = Rect(x, y + 8, COVER_W, COVER_H);
                let g = this.catalog[at].clone();
                let on = this.zone(r, open(g.id));
                let r = if on { Rect(r.0 - 3, r.1 - 5, 141, 212) } else { r };
                let (drop, a) = if on { (12, 0.5) } else { (4, 0.25) };
                p.shade(Rect(r.0, r.1 + drop, r.2, r.3), 0, a, 5);
                this.cover_art(p, r, &g);
                if !on {
                    p.shade(r, 0, 0.1, 2);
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
    /// Steam's search: the strip of what was found where, the games' wide art five across, and our keyboard under
    /// them (measured 2026-12-14: 169x79 pictures every 181.4 px, rows 140 apart from y 104).
    pub(super) fn search_page(&mut self, p: &Pen) {
        let q = self.query.to_lowercase();
        let games: Vec<usize> =
            (0..self.catalog.len()).filter(|&i| self.catalog[i].title.to_lowercase().contains(&q)).collect();
        let friends: Vec<Row> =
            self.home_friends.iter().filter(|r| r.title.to_lowercase().contains(&q)).cloned().collect();
        let now = self.search_tab;
        let counts = [Some(games.len() + friends.len()), Some(games.len()), Some(friends.len()), None, Some(0)];
        let tabs: Vec<Tab> = ["ALL", "LIBRARY", "FRIENDS", "STORE", "TOOLS"]
            .into_iter()
            .zip(counts)
            .enumerate()
            .map(|(i, (name, n))| {
                let count = n.map(|n| n.to_string());
                Tab { name, width: 0, count, badge: None, chosen: i == now, cmd: SearchTab(i) }
            })
            .collect();
        self.tab_strip(p, TOPBAR_H, &tabs, (SearchTab(now.saturating_sub(1)), SearchTab((now + 1).min(4))));

        let games = if now <= 1 { games } else { vec![] };
        let friends = if now == 0 || now == 2 { friends } else { vec![] };
        let area = Rect(LEFT, 98, RIGHT - LEFT, 228); // the second row's pictures whole, above the keys
        if now == 3 {
            self.set_scroll_max(0.0);
            p.put(Rect(LEFT, 140, RIGHT - LEFT, 30), 16, SUB, false, Align::Center, "The store is searched on its page");
            let r = Rect(448, 190, 188, 40);
            self.button(p, r, Look::Plain, Some(Icon::Store), "Store", Go(View::Store));
        } else if games.is_empty() && friends.is_empty() {
            self.empty(p, area, Icon::Search, "Nothing with that name");
        } else {
            let found = friends.len() + games.len();
            let height = found.div_ceil(5) as i32 * 140;
            let scroll = self.set_scroll_max((height - area.3 + 6).max(0) as f32);
            self.with_clip(p, Rect(area.0 - 4, area.1, area.2 + 8, area.3), |this| {
                for i in 0..found {
                    let x = LEFT + ((i % 5) as f64 * 181.4) as i32;
                    let y = 104 + (i / 5) as i32 * 140 - scroll;
                    if y + 112 < area.1 || y >= area.bottom() {
                        continue;
                    }
                    let art = Rect(x, y, 169, 79);
                    let (label, icon, cmd) = if i < games.len() {
                        ("IN LIBRARY", Icon::Library, Go(View::Game(this.catalog[games[i]].id)))
                    } else {
                        ("FRIEND", Icon::Friends, Go(View::Friends))
                    };
                    let on = this.zone(Rect(x, y, 169, 108), cmd);
                    if i < games.len() {
                        let g = this.catalog[games[i]].clone();
                        this.game_art(p, art, g.id, &g.title);
                    } else {
                        let row = &friends[i - games.len()];
                        p.shade(art, 0xacb2c9, 0.14, 0);
                        this.avatar(p, Rect(x + 12, y + 16, 46, 46), row);
                        p.title(Rect(x + 66, y + 30, 97, 18), 13, LIGHT, &row.title);
                    }
                    p.icon_sized(x + 8, y + 95, 16, icon, MUTED, BG);
                    p.spaced(Rect(x + 25, y + 85, 144, 22), 12, MUTED, 0.5, Align::Left, label);
                    if on {
                        p.outline(art, FOCUS, 2, 2);
                    }
                }
            });
        }
        for (row, chars) in ["1234567890", "QWERTYUIOP", "ASDFGHJKL\u{8}", "ZXCVBNM .-"].into_iter().enumerate() {
            for (col, ch) in chars.chars().enumerate() {
                let r = Rect(LEFT + col as i32 * 90, 340 + row as i32 * 50, 85, 44);
                self.key(p, r, ch);
            }
        }
    }
    pub(super) fn game_page(&mut self, p: &Pen, id: u32) {
        let Some(g) = self.catalog.iter().find(|g| g.id == id).cloned() else {
            return self.empty(p, Rect(LEFT, 64, RIGHT - LEFT, 400), Icon::Library, "This game is not in the library");
        };
        // Steam's order: the art edge to edge, the bar that plays it with what you have done in it, then the rest.
        let r = Rect(MAIN_X, TOPBAR_H, MAIN_W, 252);
        let art = self.covers.game(id, r.2, r.3);
        self.glow(p, &art);
        self.game_art(p, r, id, &g.title);
        p.shade(Rect(MAIN_X, r.bottom() - 48, MAIN_W, 48), 0, 0.6, 0);
        p.title(Rect(LEFT, r.bottom() - 40, RIGHT - LEFT, 32), 24, 0xffffff, &g.title);
        p.block(Rect(MAIN_X, r.bottom(), MAIN_W, 80), 0x23262e);

        let mut x = LEFT;
        for (look, icon, text, action) in ways(&g) {
            self.button(p, Rect(x, 308, 178, 48), look, Some(icon), text, Run(action));
            x += 188;
        }
        if x == LEFT {
            self.button(p, Rect(x, 308, 178, 48), Look::Primary, Some(Icon::Downloads), "Install here", Install(id));
            x += 188;
        }
        let last = if g.last == 0 { "Never".into() } else { home::ago(g.last, home::now()) };
        let recent = format!("{:.1} h", g.recent as f64 / 60.);
        x += 12;
        for (name, value) in [("LAST PLAYED", last), ("PLAY TIME", home::played(g.minutes)), ("LAST TWO WEEKS", recent)] {
            let w = (p.width(14, false, &value).max(p.width(11, true, name)) + 4).min(RIGHT - x);
            if w < 60 {
                break;
            }
            p.title(Rect(x, 312, w, 16), 11, SUB, name);
            p.label(Rect(x, 333, w, 20), 14, LIGHT, &value);
            x += w + 24;
        }

        let mut x = LEFT;
        let mut add = |this: &mut Self, icon, text: &str, cmd| {
            this.button(p, Rect(x, 390, 180, 40), Look::Plain, Some(icon), text, cmd);
            x += 190;
        };
        if g.installed {
            add(self, Icon::Close, "Uninstall", Uninstall(id));
        } else if !ways(&g).is_empty() {
            add(self, Icon::Downloads, "Install here", Install(id));
        }
        if let Some(gid) = self.posts.iter().find(|post| post.id == id).map(|post| post.gid) {
            add(self, Icon::News, "Latest news", Go(View::Article(gid)));
        }
        p.title(Rect(LEFT, 448, RIGHT - LEFT, 22), 16, LIGHT, "Game Info");
        p.circle(LEFT + 5, 485, 4, if g.installed || g.pc { GREEN } else { DIM });
        let mut line = place(&g).to_string();
        if g.vr {
            line += "  ·  VR";
        }
        p.label(Rect(LEFT + 18, 475, RIGHT - LEFT, 20), 13, SUB, &line);
        let note = match (g.pc, g.installed) {
            (true, _) if g.vr && !g.vr_only => {
                "VR: you are in the game, through SteamVR on your PC. Theater: a big screen, your controllers are a gamepad."
            }
            (true, _) if g.vr => "Your PC runs the game in SteamVR, and you are in it here.",
            (true, _) => "Your PC runs the game. It plays on a big screen here, and your controllers are a gamepad.",
            (_, true) => "This game runs on the headset itself.",
            _ => "Install it on your PC to play it here through Steam Link, or on the headset itself if it can run there.",
        };
        p.label(Rect(LEFT, 500, RIGHT - LEFT, 20), 13, DIM, note);
        if matches!(art, Art::Missing) {
            self.tint = 0;
        }
    }
}
