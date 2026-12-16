//! The library, the PC's games, the search and a game's own page.
use super::*;
use crate::{device::Action, library::Game};
use kit::{Look, Tab};

// Six portrait capsules across the curved page, with a clear margin for focus.
const COLS: i32 = 6;
const COVER_W: i32 = 128;
const COVER_H: i32 = 192;
const ROW: i32 = 222;
const GRID_Y: i32 = 120;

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
    /// Focus outlines leave the image cache key and hit box unchanged.
    pub(super) fn grid(&mut self, p: &Pen, area: Rect, games: &[usize], open: impl Fn(u32) -> Command) {
        let rows = games.len().div_ceil(COLS as usize);
        self.list(p, area, ROW, rows, |this, row, y| {
            for (col, &at) in games.iter().skip(row * COLS as usize).take(COLS as usize).enumerate() {
                let x = area.0 + 5 + col as i32 * 151;
                let r = Rect(x, y + 8, COVER_W, COVER_H);
                let g = this.catalog[at].clone();
                let on = this.zone(r, open(g.id));
                p.shade(Rect(r.0, r.1 + 3, r.2, r.3), 0, 0.22, 2);
                this.cover_art(p, r, &g);
                if on {
                    this.ring(p, r);
                }
            }
        });
    }
    pub(super) fn library_page(&mut self, p: &Pen) {
        let (tab, vr, set_at) = (self.library_tab, self.library_vr, self.library_set);
        let mut counts = [0; 6];
        counts[3] = self.collections.len();
        for g in &self.catalog {
            if g.soundtrack {
                counts[5] += 1;
                continue;
            }
            counts[0] += 1;
            counts[1] += usize::from(g.installed);
            counts[2] += usize::from(g.favorite);
            counts[4] += usize::from(g.id >= 1 << 31);
        }
        let tabs: Vec<_> = ["ALL GAMES", "INSTALLED", "FAVORITES", "COLLECTIONS", "NON-STEAM", "SOUNDTRACKS"]
            .into_iter().enumerate().map(|(i, name)| Tab {
                name, width: 0, count: Some(counts[i].to_string()), badge: None, chosen: tab == i, cmd: LibraryTab(i),
            }).collect();
        self.tab_strip(p, TOPBAR_H, &tabs, (LibraryTab(tab.saturating_sub(1)), LibraryTab((tab + 1).min(5))));
        let area = Rect(LEFT, GRID_Y, RIGHT - LEFT, SURFACE - GRID_Y);
        if tab == 3 && set_at == 0 {
            return self.collection_grid(p);
        }
        if tab != 5 {
            let kinds = [("ALL", 80, LibraryVr(0)), ("VR", 80, LibraryVr(1)), ("NON-VR", 80, LibraryVr(2))];
            self.radio_bar(p, 74, &kinds, vr);
        }
        let set = set_at.checked_sub(1).and_then(|i| self.collections.get(i)).map(|s| &s.1);
        if self.library_order.len() != self.catalog.len() {
            self.library_order = crate::library::alphabetical(&self.catalog);
        }
        let games: Vec<_> = (0..self.catalog.len())
            .map(|i| if self.library_recent { i } else { self.library_order[i] })
            .filter(|&i| {
                let g = &self.catalog[i];
                if tab == 5 { return g.soundtrack; }
                !g.soundtrack && match tab {
                    1 => g.installed,
                    2 => g.favorite,
                    3 => set.is_some_and(|s| s.contains(&g.id)),
                    4 => g.id >= 1 << 31,
                    _ => true,
                } && match vr {
                    1 => g.vr,
                    2 => !g.vr,
                    _ => true,
                }
            }).collect();

        // Register the floating controls first, above any covers underneath.
        let sort = if self.library_recent { "LAST PLAYED" } else { "ALPHABETICAL" };
        let bar = Rect(W as i32 - 212, SURFACE - 70, 206, 43);
        let sr = Rect(bar.0, bar.1, 126, bar.3);
        let fr = Rect(sr.right(), sr.1, 80, bar.3);
        let son = self.zone(sr, LibrarySort);
        let fon = self.zone(fr, LibrarySets(true));
        if games.is_empty() {
            self.empty(p, area, Icon::Library, if tab == 5 { "No soundtracks" } else { "No games here" });
        } else {
            self.grid(p, area, &games, |id| Go(View::Game(id)));
        }
        p.shade(bar, 0x303037, 0.88, 3);
        p.outline(bar, 0x46464c, 3, 1);
        for (r, on, icon, text) in [(sr, son, Icon::Sort, sort), (fr, fon, Icon::Filter, "FILTER")] {
            if on { p.round(r, FOCUS, 3); }
            let ink = if on { INK } else { LIGHT };
            p.icon_sized(r.0 + 17, r.1 + 21, 13, icon, ink, BG);
            p.spaced(Rect(r.0 + 30, r.1, r.2 - 30, r.3), 10, ink, 0.35, Align::Left, text);
        }
    }
    fn collection_grid(&mut self, p: &Pen) {
        let area = Rect(LEFT, 90, RIGHT - LEFT, SURFACE - 90);
        if self.collections.is_empty() {
            return self.empty(p, area, Icon::Library, "No collections yet");
        }
        self.list(p, area, 158, self.collections.len().div_ceil(3), |this, row, y| {
            for i in row * 3..(row * 3 + 3).min(this.collections.len()) {
                let r = Rect(LEFT + i as i32 % 3 * 301, y, 289, 145);
                let on = this.zone(r, LibrarySet(i + 1));
                p.round(r, RAISED, 2);
                let (name, ids) = &this.collections[i];
                let title = format!("{}  ({})", name, ids.len());
                let preview = ids.iter().copied().take(4).collect::<Vec<_>>();
                for (n, id) in preview.into_iter().enumerate() {
                    let rect = Rect(r.0 + n as i32 * 73, y, 70, 105);
                    this.game_art(p, rect, id, &this.game_title(id));
                }
                p.title(Rect(r.0 + 12, y + 105, r.2 - 24, 40), 14, LIGHT, &title);
                if on { this.ring(p, r); }
            }
        });
    }
    pub(super) fn sets_popup(&mut self, p: &Pen) {
        let mut list = vec![
            ("All games".to_owned(), LibrarySet(0)),
            ("Installed".to_owned(), LibraryTab(1)),
            ("Favorites".to_owned(), LibraryTab(2)),
            ("Non-Steam".to_owned(), LibraryTab(4)),
        ];
        list.extend(self.collections.iter().take(23).enumerate()
            .map(|(i, s)| (format!("{}  {}", s.0, s.1.len()), LibrarySet(i + 1))));
        let now = list.iter().position(|(_, cmd)| *cmd == if self.library_tab == 3 || self.library_tab == 0 {
            LibrarySet(self.library_set)
        } else { LibraryTab(self.library_tab) });
        self.picker(p, "Filter", &list, now, LibrarySets(false), |_, _, _, _| false);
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
}
