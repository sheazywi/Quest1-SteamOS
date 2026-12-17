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
        .map(|(i, (icon, text, action))| {
            (
                if i == 0 { Look::Play } else { Look::Plain },
                icon,
                text,
                action,
            )
        })
        .collect()
}
impl Panel {
    /// What one press on a PC game's tile does: Theater, or VR for a game with nothing to show on a screen.
    pub(super) fn play(&self, id: u32) -> Command {
        let vr = self.catalog.iter().any(|g| g.id == id && g.vr_only);
        Run(if vr {
            Action::StreamVr(id)
        } else {
            Action::Stream(id)
        })
    }
    /// Focus outlines leave the image cache key and hit box unchanged.
    pub(super) fn grid(
        &mut self,
        p: &Pen,
        area: Rect,
        games: &[usize],
        open: impl Fn(u32) -> Command,
    ) {
        let rows = games.len().div_ceil(COLS as usize);
        self.list(p, area, ROW, rows, |this, row, y| {
            for (col, &index) in games
                .iter()
                .skip(row * COLS as usize)
                .take(COLS as usize)
                .enumerate()
            {
                let x = area.0 + 5 + col as i32 * 151;
                let cover = Rect(x, y + 8, COVER_W, COVER_H);
                let game = this.catalog[index].clone();
                let hovered = this.zone(cover, open(game.id));
                p.shade(Rect(cover.0, cover.1 + 3, cover.2, cover.3), 0, 0.22, 2);
                this.cover_art(p, cover, &game);
                if hovered {
                    this.ring(p, cover);
                }
            }
        });
    }
    pub(super) fn library_page(&mut self, p: &Pen) {
        let (tab, vr_kind, set_at) = (self.library_tab, self.library_vr, self.library_set);
        let mut counts = [0; 6];
        counts[3] = self.collections.len();
        for game in &self.catalog {
            if game.soundtrack {
                counts[5] += 1;
                continue;
            }
            counts[0] += 1;
            counts[1] += usize::from(game.installed);
            counts[2] += usize::from(game.favorite);
            counts[4] += usize::from(game.id >= 1 << 31);
        }
        let tabs: Vec<_> = [
            "ALL GAMES",
            "INSTALLED",
            "FAVORITES",
            "COLLECTIONS",
            "NON-STEAM",
            "SOUNDTRACKS",
        ]
        .into_iter()
        .enumerate()
        .map(|(index, name)| Tab {
            name,
            width: 0,
            count: Some(counts[index].to_string()),
            badge: None,
            chosen: tab == index,
            cmd: LibraryTab(index),
        })
        .collect();
        self.tab_strip(
            p,
            TOPBAR_H,
            &tabs,
            (
                LibraryTab(tab.saturating_sub(1)),
                LibraryTab((tab + 1).min(5)),
            ),
        );
        let area = Rect(LEFT, GRID_Y, RIGHT - LEFT, SURFACE - GRID_Y);
        if tab == 3 && set_at == 0 {
            return self.collection_grid(p);
        }
        if tab != 5 {
            let kinds = [
                ("ALL", 80, LibraryVr(0)),
                ("VR", 80, LibraryVr(1)),
                ("NON-VR", 80, LibraryVr(2)),
            ];
            self.radio_bar(p, 74, &kinds, vr_kind);
        }
        let set = set_at
            .checked_sub(1)
            .and_then(|index| self.collections.get(index))
            .map(|collection| &collection.1);
        if self.library_order.len() != self.catalog.len() {
            self.library_order = crate::library::alphabetical(&self.catalog);
        }
        // Filter the catalog into the order of the current sort; one index per game shown.
        let games: Vec<_> = (0..self.catalog.len())
            .map(|index| {
                if self.library_recent {
                    index
                } else {
                    self.library_order[index]
                }
            })
            .filter(|&index| {
                let game = &self.catalog[index];
                if tab == 5 {
                    return game.soundtrack;
                }
                !game.soundtrack
                    && match tab {
                        1 => game.installed,
                        2 => game.favorite,
                        3 => set.is_some_and(|collection| collection.contains(&game.id)),
                        4 => game.id >= 1 << 31,
                        _ => true,
                    }
                    && match vr_kind {
                        1 => game.vr,
                        2 => !game.vr,
                        _ => true,
                    }
            })
            .collect();

        // Register the floating controls first, above any covers underneath.
        let sort = if self.library_recent {
            "LAST PLAYED"
        } else {
            "ALPHABETICAL"
        };
        let bar = Rect(W as i32 - 212, SURFACE - 70, 206, 43);
        let sort_button = Rect(bar.0, bar.1, 126, bar.3);
        let filter_button = Rect(sort_button.right(), sort_button.1, 80, bar.3);
        let sort_hovered = self.zone(sort_button, LibrarySort);
        let filter_hovered = self.zone(filter_button, LibrarySets(true));
        if games.is_empty() {
            self.empty(
                p,
                area,
                Icon::Library,
                if tab == 5 {
                    "No soundtracks"
                } else {
                    "No games here"
                },
            );
        } else {
            self.grid(p, area, &games, |id| Go(View::Game(id)));
        }
        p.shade(bar, 0x303037, 0.88, 3);
        p.outline(bar, 0x46464c, 3, 1);
        for (button, hovered, icon, text) in [
            (sort_button, sort_hovered, Icon::Sort, sort),
            (filter_button, filter_hovered, Icon::Filter, "FILTER"),
        ] {
            if hovered {
                p.round(button, FOCUS, 3);
            }
            let ink = if hovered { INK } else { LIGHT };
            p.icon_sized(button.0 + 17, button.1 + 21, 13, icon, ink, BG);
            p.spaced(
                Rect(button.0 + 30, button.1, button.2 - 30, button.3),
                10,
                ink,
                0.35,
                Align::Left,
                text,
            );
        }
    }
    fn collection_grid(&mut self, p: &Pen) {
        let area = Rect(LEFT, 90, RIGHT - LEFT, SURFACE - 90);
        if self.collections.is_empty() {
            return self.empty(p, area, Icon::Library, "No collections yet");
        }
        self.list(
            p,
            area,
            158,
            self.collections.len().div_ceil(3),
            |this, row, y| {
                for index in row * 3..(row * 3 + 3).min(this.collections.len()) {
                    let card = Rect(LEFT + index as i32 % 3 * 301, y, 289, 145);
                    let hovered = this.zone(card, LibrarySet(index + 1));
                    p.round(card, RAISED, 2);
                    let (name, ids) = &this.collections[index];
                    let title = format!("{}  ({})", name, ids.len());
                    let preview = ids.iter().copied().take(4).collect::<Vec<_>>();
                    for (slot, id) in preview.into_iter().enumerate() {
                        let art = Rect(card.0 + slot as i32 * 73, y, 70, 105);
                        this.game_art(p, art, id, &this.game_title(id));
                    }
                    p.title(
                        Rect(card.0 + 12, y + 105, card.2 - 24, 40),
                        14,
                        LIGHT,
                        &title,
                    );
                    if hovered {
                        this.ring(p, card);
                    }
                }
            },
        );
    }
    /// The library's Filter popup: the built-in tabs then the user's collections.
    pub(super) fn sets_popup(&mut self, p: &Pen) {
        let mut list = vec![
            ("All games".to_owned(), LibrarySet(0)),
            ("Installed".to_owned(), LibraryTab(1)),
            ("Favorites".to_owned(), LibraryTab(2)),
            ("Non-Steam".to_owned(), LibraryTab(4)),
        ];
        list.extend(
            self.collections
                .iter()
                .take(23)
                .enumerate()
                .map(|(index, collection)| {
                    (
                        format!("{}  {}", collection.0, collection.1.len()),
                        LibrarySet(index + 1),
                    )
                }),
        );
        let current = list.iter().position(|(_, cmd)| {
            *cmd == if self.library_tab == 3 || self.library_tab == 0 {
                LibrarySet(self.library_set)
            } else {
                LibraryTab(self.library_tab)
            }
        });
        self.picker(
            p,
            "Filter",
            &list,
            current,
            LibrarySets(false),
            |_, _, _, _| false,
        );
    }
    /// Indexes of the PC games, in alphabetical title order.
    pub(super) fn pc_games(&self) -> Vec<usize> {
        let mut games: Vec<_> = (0..self.catalog.len())
            .filter(|&index| self.catalog[index].pc)
            .collect();
        games.sort_by_cached_key(|&index| self.catalog[index].title.to_lowercase());
        games
    }
    /// Steam's search: the strip of what was found where, the games' wide art five across, and our keyboard under
    /// them (measured 2026-12-14: 169x79 pictures every 181.4 px, rows 140 apart from y 104).
    pub(super) fn search_page(&mut self, p: &Pen) {
        let query = self.query.to_lowercase();
        let games: Vec<usize> = (0..self.catalog.len())
            .filter(|&index| self.catalog[index].title.to_lowercase().contains(&query))
            .collect();
        let friends: Vec<Row> = self
            .home_friends
            .iter()
            .filter(|row| row.title.to_lowercase().contains(&query))
            .cloned()
            .collect();
        let tab = self.search_tab;
        let counts = [
            Some(games.len() + friends.len()),
            Some(games.len()),
            Some(friends.len()),
            None,
            Some(0),
        ];
        let tabs: Vec<Tab> = ["ALL", "LIBRARY", "FRIENDS", "STORE", "TOOLS"]
            .into_iter()
            .zip(counts)
            .enumerate()
            .map(|(index, (name, count))| Tab {
                name,
                width: 0,
                count: count.map(|count| count.to_string()),
                badge: None,
                chosen: index == tab,
                cmd: SearchTab(index),
            })
            .collect();
        self.tab_strip(
            p,
            TOPBAR_H,
            &tabs,
            (
                SearchTab(tab.saturating_sub(1)),
                SearchTab((tab + 1).min(4)),
            ),
        );

        // Only the current tab's results are shown.
        let games = if tab <= 1 { games } else { vec![] };
        let friends = if tab == 0 || tab == 2 {
            friends
        } else {
            vec![]
        };
        let area = Rect(LEFT, 98, RIGHT - LEFT, 228); // the second row's pictures whole, above the keys
        if tab == 3 {
            self.set_scroll_max(0.0);
            p.put(
                Rect(LEFT, 140, RIGHT - LEFT, 30),
                16,
                SUB,
                false,
                Align::Center,
                "The store is searched on its page",
            );
            let store_button = Rect(448, 190, 188, 40);
            self.button(
                p,
                store_button,
                Look::Plain,
                Some(Icon::Store),
                "Store",
                Go(View::Store),
            );
        } else if games.is_empty() && friends.is_empty() {
            self.empty(p, area, Icon::Search, "Nothing with that name");
        } else {
            let found = friends.len() + games.len();
            let height = found.div_ceil(5) as i32 * 140;
            let scroll = self.set_scroll_max((height - area.3 + 6).max(0) as f32);
            self.with_clip(p, Rect(area.0 - 4, area.1, area.2 + 8, area.3), |this| {
                // Games first, then friends; five pictures per row.
                for index in 0..found {
                    let x = LEFT + ((index % 5) as f64 * 181.4) as i32;
                    let y = 104 + (index / 5) as i32 * 140 - scroll;
                    if y + 112 < area.1 || y >= area.bottom() {
                        continue;
                    }
                    let art = Rect(x, y, 169, 79);
                    let (label, icon, cmd) = if index < games.len() {
                        (
                            "IN LIBRARY",
                            Icon::Library,
                            Go(View::Game(this.catalog[games[index]].id)),
                        )
                    } else {
                        ("FRIEND", Icon::Friends, Go(View::Friends))
                    };
                    let hovered = this.zone(Rect(x, y, 169, 108), cmd);
                    if index < games.len() {
                        let game = this.catalog[games[index]].clone();
                        this.game_art(p, art, game.id, &game.title);
                    } else {
                        let friend = &friends[index - games.len()];
                        p.shade(art, 0xacb2c9, 0.14, 0);
                        this.avatar(p, Rect(x + 12, y + 16, 46, 46), friend);
                        p.title(Rect(x + 66, y + 30, 97, 18), 13, LIGHT, &friend.title);
                    }
                    p.icon_sized(x + 8, y + 95, 16, icon, MUTED, BG);
                    p.spaced(
                        Rect(x + 25, y + 85, 144, 22),
                        12,
                        MUTED,
                        0.5,
                        Align::Left,
                        label,
                    );
                    if hovered {
                        p.outline(art, FOCUS, 2, 2);
                    }
                }
            });
        }
        for (row, chars) in ["1234567890", "QWERTYUIOP", "ASDFGHJKL\u{8}", "ZXCVBNM .-"]
            .into_iter()
            .enumerate()
        {
            for (col, ch) in chars.chars().enumerate() {
                let key = Rect(LEFT + col as i32 * 90, 340 + row as i32 * 50, 85, 44);
                self.key(p, key, ch);
            }
        }
    }
}
