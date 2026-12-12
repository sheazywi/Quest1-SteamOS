mod steam;
use super::*;
use crate::library::Game;
use Command::*;
#[derive(Default, PartialEq, Clone, Copy)]
pub enum View {
    #[default]
    Home,
    Library,
    Pc,
    Search,
    Game(u32),
    Controls,
}
impl Pen {
    fn label(&self, r: Rect, size: i32, n: u32, text: &str) {
        let Rect(x, y, w, h) = r;
        unsafe {
            cairo_rectangle(self.0, x as f64, y as f64, w as f64, h as f64);
            cairo_clip(self.0)
        }
        self.text(x, y + h / 2 + size / 3, size, n, text);
        unsafe { cairo_reset_clip(self.0) }
    }
}
impl Panel {
    pub fn step(&self) -> usize {
        match self.view {
            View::Library | View::Pc => 12,
            View::Search => 5,
            _ => 5,
        }
    }
    fn tile(&mut self, p: &Pen, r: Rect, title: &str, cmd: Command, selected: bool) {
        self.targets.push((r, cmd));
        let focus = self.hover == Some(r);
        let Rect(x, y, w, h) = r;
        p.card(
            r,
            if focus {
                MINT
            } else if selected {
                0x1f5460
            } else {
                CARD
            },
        );
        p.label(
            Rect(x + 12, y, w - 18, h),
            18,
            if focus {
                BG
            } else if selected {
                MINT
            } else {
                LIGHT
            },
            title,
        )
    }
    fn cover(&mut self, p: &Pen, r: Rect, g: &Game, interactive: bool) {
        let Rect(x, y, w, h) = r;
        if interactive {
            self.targets.push((r, Go(View::Game(g.id))))
        }
        if interactive && self.hover == Some(r) {
            p.card(Rect(x - 4, y - 4, w + 8, h + 8), MINT)
        }
        if let Some(bytes) = self.covers.get((g.id, w, h)) {
            unsafe {
                let s = cairo_image_surface_create_for_data(bytes.as_mut_ptr(), 0, w, h, w * 4);
                cairo_set_source_surface(p.0, s, x as f64, y as f64);
                cairo_paint(p.0);
                p.color(BG);
                cairo_surface_destroy(s)
            }
        } else {
            let colors = [0x254567, 0x234c50, 0x513659, 0x534137, 0x2c3866];
            p.card(r, colors[g.id as usize % colors.len()]);
            let max = ((w - 18) / 10) as usize;
            let mut words = g.title.split_whitespace().peekable();
            let mut lines = Vec::new();
            while let Some(first) = words.next() {
                let mut row = first.to_owned();
                while words
                    .peek()
                    .is_some_and(|s| row.chars().count() + s.chars().count() < max)
                {
                    row.push(' ');
                    row.push_str(words.next().unwrap())
                }
                lines.push(row);
                if lines.len() >= 3 {
                    break;
                }
            }
            for (i, row) in lines.iter().enumerate() {
                p.label(
                    Rect(
                        x + 10,
                        y + h / 2 - lines.len() as i32 * 12 + i as i32 * 24,
                        w - 18,
                        24,
                    ),
                    16,
                    LIGHT,
                    row,
                )
            }
        }
    }
    pub(super) fn home(&mut self, p: &Pen) {
        self.targets.clear();
        if self.view == View::Home {
            return self.steam_home(p);
        }
        self.tile(p, Rect(14, 12, 110, 44), "‹ Back", Back, false);
        let title = if self.query.is_empty() {
            "Search games…"
        } else {
            &self.query
        }
        .to_owned();
        self.tile(
            p,
            Rect(144, 12, 476, 44),
            &title,
            Go(View::Search),
            self.view == View::Search,
        );
        self.tile(
            p,
            Rect(636, 12, 236, 44),
            "Headset controls",
            Go(View::Controls),
            false,
        );
        self.tile(p, Rect(886, 12, 118, 44), "Close", Close, false);
        for (i, (label, cmd)) in [
            ("Home", Go(View::Home)),
            ("Library", Go(View::Library)),
            ("Store", Run(Action::Store)),
            ("Friends", Run(Action::Friends)),
            ("News", Run(Action::News)),
            ("Downloads", Run(Action::Downloads)),
            ("PC games", Go(View::Pc)),
            ("Settings", Go(View::Controls)),
        ]
        .into_iter()
        .enumerate()
        {
            self.tile(
                p,
                Rect(14, 82 + i as i32 * 61, 122, 49),
                label,
                cmd,
                cmd == Go(self.view),
            )
        }
        self.tile(
            p,
            Rect(14, 560, 122, 40),
            "Power",
            Run(Action::Power),
            self.confirm.is_some(),
        );
        if self.confirm.is_some() {
            self.tile(p, Rect(164, 554, 110, 44), "Cancel", Cancel, false)
        }
        p.label(Rect(292, 556, 524, 42), 17, MINT, self.status);
        if let View::Game(id) = self.view {
            if let Some(g) = self.catalog.iter().find(|g| g.id == id).cloned() {
                self.cover(p, Rect(164, 98, 412, 220), &g, false);
                p.label(Rect(600, 98, 405, 54), 24, LIGHT, &g.title);
                p.text(
                    600,
                    180,
                    17,
                    SUB,
                    if g.vr { "VR supported" } else { "Steam game" },
                );
                p.text(
                    600,
                    220,
                    18,
                    LIGHT,
                    &format!("{:.1} hours played", g.minutes as f64 / 60.),
                );
                p.text(
                    600,
                    256,
                    16,
                    SUB,
                    &format!("{:.1} hours in the last two weeks", g.recent as f64 / 60.),
                );
                p.text(
                    164,
                    374,
                    18,
                    SUB,
                    if g.pc {
                        "Installed on your PC. Steam Link will stream this game to the headset."
                    } else {
                        "No available PC installation. Check Remote Play or open Steam."
                    },
                );
                if g.pc {
                    self.play_pc(p, Rect(164, 406, 204, 58), g.id)
                } else {
                    self.tile(
                        p,
                        Rect(164, 406, 204, 58),
                        "Steam Link",
                        Run(Action::Link),
                        false,
                    )
                }
                self.tile(
                    p,
                    Rect(380, 406, 204, 58),
                    "Open in Steam",
                    Run(Action::Details(id)),
                    false,
                );
                if g.installed {
                    self.tile(
                        p,
                        Rect(596, 406, 220, 58),
                        "Play on headset",
                        Run(Action::Start(id)),
                        false,
                    )
                }
            } else {
                p.text(164, 142, 20, SUB, "Game unavailable")
            }
            return;
        }
        let mut indices: Vec<_> = (0..self.catalog.len()).collect();
        if self.view == View::Search {
            let q = self.query.to_lowercase();
            indices.retain(|&i| self.catalog[i].title.to_lowercase().contains(&q));
        }
        if self.view == View::Pc {
            indices.retain(|&i| self.catalog[i].pc);
        }
        if matches!(self.view, View::Library | View::Pc) {
            indices.sort_by_cached_key(|&i| self.catalog[i].title.to_lowercase())
        }
        let n = self.step();
        self.offset = self.offset.min((indices.len().saturating_sub(1) / n) * n);
        if self.offset > 0 {
            self.tile(p, Rect(816, 556, 96, 42), "‹ Prev", Turn(false), false)
        }
        if self.offset + n < indices.len() {
            self.tile(p, Rect(920, 556, 84, 42), "Next ›", Turn(true), false)
        }
        let title = match self.view {
            View::Search => "Search results",
            View::Library => "Library",
            View::Pc => "Installed on PC",
            _ => "Recent games",
        };
        p.text(164, 101, 23, LIGHT, title);
        p.text(822, 101, 16, SUB, &format!("{} games", indices.len()));
        if indices.is_empty() {
            p.text(164, 196, 20, SUB, "No matching games");
            self.tile(
                p,
                Rect(164, 228, 228, 50),
                "Open Steam library",
                Run(Action::Library),
                false,
            )
        }
        for (i, &idx) in indices.iter().skip(self.offset).take(n).enumerate() {
            let g = self.catalog[idx].clone();
            let i = i as i32;
            let (x, y, w, h) = match self.view {
                View::Library | View::Pc => (164 + i % 6 * 141, 122 + i / 6 * 214, 128, 166),
                _ => (164 + i * 169, 122, 156, 132),
            };
            self.cover(p, Rect(x, y, w, h), &g, true);
            p.label(Rect(x, y + h + 2, w, 32), 16, LIGHT, &g.title);
            if g.pc {
                p.block(Rect(x + 4, y + 4, if g.vr { 68 } else { 36 }, 23), 0x214969);
                p.text(
                    x + 10,
                    y + 21,
                    14,
                    LIGHT,
                    if g.vr { "PC + VR" } else { "PC" },
                )
            }
        }
        if self.view == View::Search {
            for (i, ch) in "QWERTYUIOPASDFGHJKL<ZXCVBNM .-1234567890"
                .chars()
                .enumerate()
            {
                let i = i as i32;
                let label = match ch {
                    '<' => "⌫".into(),
                    ' ' => "Space".into(),
                    _ => ch.to_string(),
                };
                self.tile(
                    p,
                    Rect(164 + (i % 10) * 84, 314 + i / 10 * 56, 78, 48),
                    &label,
                    Key(ch),
                    false,
                )
            }
        }
    }
}
#[test]
fn pc_button() {
    let mut ui = Panel::default();
    ui.catalog.push(Game {
        id: 42,
        pc: true,
        title: "Example".into(),
        ..Default::default()
    });
    let mut buf = vec![0; crate::memory::BYTES];
    for (view, x, y) in [(View::Home, 890., 320.), (View::Game(42), 215., 425.)] {
        ui.view = view;
        assert!(ui.paint(&mut buf, true));
        let cmd = ui.hit(x, H as f32 - y).unwrap().1;
        assert!(crate::activate(&mut ui, cmd) == Some(Action::Stream(42)));
    }
    ui.catalog[0].pc = false;
    assert!(ui.paint(&mut buf, true));
    assert!(
        !ui.targets
            .iter()
            .any(|t| matches!(t.1, Run(Action::Stream(_))))
    )
}
#[test]
fn navigation() {
    let mut ui = Panel::default();
    ui.catalog.push(Game {
        id: 0,
        title: "Demo".into(),
        ..Default::default()
    });
    let mut buf = vec![0; crate::memory::BYTES];
    assert!(ui.paint(&mut buf, true));
    let cmd = ui.hit(244., H as f32 - 180.).unwrap().1;
    assert!(cmd == Go(View::Game(0)));
    crate::activate(&mut ui, cmd);
    assert!(ui.paint(&mut buf, true));
    assert!(
        !ui.targets
            .iter()
            .any(|t| matches!(t.1, Run(Action::Start(_))))
    );
    crate::activate(&mut ui, Back);
    assert!(ui.view == View::Home);
    crate::activate(&mut ui, Go(View::Search));
    crate::activate(&mut ui, Key('Z'));
    assert!(ui.paint(&mut buf, true));
    assert!(!ui.targets.iter().any(|t| matches!(t.1, Go(View::Game(_)))));
}
