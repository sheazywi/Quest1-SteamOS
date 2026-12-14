//! The library, the PC's games, the search and a game's own page.
use super::*;
use crate::{art::Art, device::Action, library::Game};
use home::{place, played};
use kit::Look;

const COLS: i32 = 6;
const COVER: Rect = Rect(0, 0, 143, 214); // Steam's 2:3 portrait
const GAP: i32 = 12;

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
    /// Covers side by side; pointing at one shows its name over its foot.
    pub(super) fn grid(&mut self, p: &Pen, area: Rect, games: &[usize], open: impl Fn(u32) -> Command) {
        let rows = games.len().div_ceil(COLS as usize);
        self.list(p, area, COVER.3 + GAP, rows, |this, row, y| {
            for (col, &at) in games.iter().skip(row * COLS as usize).take(COLS as usize).enumerate() {
                let r = Rect(area.0 + col as i32 * (COVER.2 + GAP), y, COVER.2, COVER.3);
                let g = this.catalog[at].clone();
                if this.cover(p, r, &g, open(g.id)) {
                    let foot = Rect(r.0, r.bottom() - 40, r.2, 40);
                    p.round(foot, FOCUS, 10);
                    p.block(Rect(foot.0, foot.1, foot.2, 12), FOCUS);
                    p.put(Rect(foot.0 + 8, foot.1, foot.2 - 16, 40), 13, INK, true, Align::Center, &g.title);
                }
            }
        });
    }
    pub(super) fn library_page(&mut self, p: &Pen) {
        let count = |f: fn(&Game) -> bool| self.catalog.iter().filter(|g| f(g)).count();
        let names = [
            format!("All  {}", self.catalog.len()),
            format!("Headset  {}", count(|g| g.installed)),
            format!("PC  {}", count(|g| g.pc)),
            format!("Recent  {}", count(|g| g.recent > 0)),
        ];
        let tabs: Vec<_> = names.iter().enumerate().map(|(i, s)| (s.as_str(), LibraryTab(i))).collect();
        self.choices(p, LEFT, 62, 34, &tabs, self.library_tab);
        let kinds = [("All", LibraryVr(0)), ("VR", LibraryVr(1)), ("Flat", LibraryVr(2))];
        self.choices(p, 520, 62, 34, &kinds, self.library_vr);
        if !self.collections.is_empty() {
            let name = match self.library_set.checked_sub(1).and_then(|i| self.collections.get(i)) {
                Some(set) => set.0.clone(),
                None => "Collections".into(),
            };
            let look = if self.library_set > 0 { Look::Primary } else { Look::Plain };
            self.button(p, Rect(688, 62, 156, 34), look, Some(Icon::Down), &name, LibrarySets(true));
        }
        let sort = if self.library_alpha { "A to Z" } else { "Last played" };
        self.button(p, Rect(RIGHT - 156, 62, 156, 34), Look::Plain, Some(Icon::Sort), sort, LibrarySort);

        let (tab, vr) = (self.library_tab, self.library_vr);
        let set = self.library_set.checked_sub(1).and_then(|i| self.collections.get(i)).map(|s| &s.1);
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
        let area = Rect(LEFT, 110, RIGHT - LEFT, SURFACE - 110);
        if games.is_empty() {
            return self.empty(p, area, Icon::Library, "No games here");
        }
        self.grid(p, area, &games, |id| Go(View::Game(id)))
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
        let field = Rect(LEFT + 160, 11, 620, 36);
        p.round(field, RAISED, 18);
        p.icon(field.0 + 22, field.1 + 18, Icon::Search, SUB, RAISED);
        let hint = "Type a game's name";
        let (text, ink) = if self.query.is_empty() { (hint, SUB) } else { (self.query.as_str(), LIGHT) };
        let w = p.label(Rect(field.0 + 42, field.1, field.2 - 60, 36), 16, ink, text);
        if !self.query.is_empty() {
            p.block(Rect(field.0 + 45 + w, field.1 + 9, 2, 18), BLUE);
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
