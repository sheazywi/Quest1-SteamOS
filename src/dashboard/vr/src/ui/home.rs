mod pages;
mod steam;
use super::*;
use crate::library::Game;
use Command::*;
#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub enum View {
    #[default]
    Home,
    Library,
    Pc,
    Search,
    Game(u32),
    Controls,
    Store,
    Friends,
    Downloads,
    News,
    Article(u64),
    Notifications,
    Shots,
    Shot(usize),
    Wifi,
    Blue,
    Performance,
    Power,
    Link,
}
impl Pen {
    pub(super) fn label(&self, r: Rect, size: i32, n: u32, text: &str) {
        let Rect(x, y, _, h) = r;
        self.clip(r, || {
            self.text(x, y + h / 2 + size / 3, size, n, text);
        });
    }
}
impl Panel {
    pub(super) fn warning_page(&mut self, p: &Pen) {
        self.targets.clear();
        p.block(Rect(0, 0, W as i32, H as i32), BG);
        p.card(Rect(128, 120, 768, 368), CARD);
        p.block(Rect(128, 120, 768, 5), MINT);
        p.text(176, 188, 28, LIGHT, "Open the SteamOS dashboard?");
        p.text(
            176,
            246,
            19,
            SUB,
            "Steam's dashboard uses extra memory and may slow down",
        );
        p.text(
            176,
            278,
            19,
            SUB,
            "your headset or cause stuttering in VR.",
        );
        p.text(
            176,
            326,
            15,
            MINT,
            "Returns to Quest automatically in 15 seconds if not confirmed.",
        );
        self.tile(p, Rect(176, 376, 288, 64), "Stay in Quest", Cancel, true);
        self.tile(
            p,
            Rect(486, 376, 354, 64),
            "Open Steam dashboard",
            AcceptSteam,
            false,
        );
    }
    fn tile(&mut self, p: &Pen, r: Rect, title: &str, cmd: Command, selected: bool) {
        self.push_target(r, cmd);
        let focus = self.is_hovered(r);
        let Rect(x, y, w, h) = r;
        p.block(
            r,
            if focus {
                FOCUS
            } else if selected {
                CARD_ACTIVE
            } else {
                CARD
            },
        );
        if selected {
            p.block(Rect(x, y, 4, h), MINT);
        }
        p.label(Rect(x + 12, y, w - 18, h), 17, LIGHT, title)
    }
    fn cover(&mut self, p: &Pen, r: Rect, g: &Game, interactive: bool) {
        let Rect(x, y, w, h) = r;
        if interactive {
            self.push_target(r, Go(View::Game(g.id)))
        }
        if interactive && self.is_hovered(r) {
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
    fn shot_view(&mut self, p: &Pen, i: usize) {
        let shots = crate::library::screenshots();
        self.tile(p, Rect(880, 48, 128, 36), "‹ Media", Go(View::Shots), false);
        p.text(76, 72, 22, LIGHT, "Media");
        let Some((id, name, path)) = shots.get(i) else {
            p.text(76, 120, 17, SUB, "This screenshot is gone");
            return;
        };
        let title = self
            .catalog
            .iter()
            .find(|g| g.id == *id)
            .map(|g| g.title.clone())
            .unwrap_or_else(|| format!("App {id}"));
        p.text(76, 100, 14, SUB, &format!("{title} · {name}"));
        let key = (crate::art::path_id(path), 512, 288);
        if let Some(bytes) = self.covers.file(key, path) {
            unsafe {
                let s = cairo_image_surface_create_for_data(
                    bytes.as_mut_ptr(),
                    0,
                    512,
                    288,
                    512 * 4,
                );
                cairo_set_source_surface(p.0, s, 256., 120.);
                cairo_paint(p.0);
                cairo_surface_destroy(s)
            }
        } else {
            p.card(Rect(256, 120, 512, 288), CARD);
            p.text(276, 264, 17, SUB, "Preview unavailable");
        }
    }

    pub(super) fn home(&mut self, p: &Pen) {
        self.targets.clear();
        if self.view == View::Home {
            return self.steam_home(p);
        }
        self.rail(p, true);
        self.top_bar(p, true);
        if self.page_body(p) {
            return;
        }
        if let View::Shot(i) = self.view {
            self.shot_view(p, i);
            return;
        }
        if let View::Game(id) = self.view {
            if let Some(g) = self.catalog.iter().find(|g| g.id == id).cloned() {
                self.cover(p, Rect(76, 60, 428, 232), &g, false);
                p.label(Rect(530, 62, 474, 54), 24, LIGHT, &g.title);
                p.text(
                    530,
                    146,
                    16,
                    MINT,
                    if g.vr { "VR supported" } else { "Steam game" },
                );
                p.text(
                    530,
                    188,
                    18,
                    LIGHT,
                    &format!("{:.1} hours played", g.minutes as f64 / 60.),
                );
                p.text(
                    530,
                    224,
                    16,
                    SUB,
                    &format!("{:.1} hours in the last two weeks", g.recent as f64 / 60.),
                );
                p.text(
                    76,
                    366,
                    17,
                    SUB,
                    if g.pc {
                        "Installed on your PC. Steam Link will stream this game to the headset."
                    } else {
                        "No PC installation detected. Check Steam Link."
                    },
                );
                if g.pc {
                    self.play_pc(p, Rect(76, 406, 210, 58), g.id)
                } else {
                    self.tile(p, Rect(76, 406, 210, 58), "Steam Link", Go(View::Link), false)
                }
                self.tile(p, Rect(300, 406, 200, 58), "News", Go(View::News), false);
                if g.installed {
                    self.play_local(p, Rect(514, 406, 224, 58), id)
                }
            } else {
                p.text(76, 120, 20, SUB, "Game unavailable")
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
        if self.view == View::Library {
            match self.library_tab {
                1 => indices.retain(|&i| self.catalog[i].installed),
                2 => indices.retain(|&i| self.catalog[i].pc),
                3 => indices.retain(|&i| self.catalog[i].recent > 0),
                _ => (),
            }
            match self.library_vr {
                1 => indices.retain(|&i| self.catalog[i].vr),
                2 => indices.retain(|&i| !self.catalog[i].vr),
                _ => (),
            }
        }
        if matches!(self.view, View::Library | View::Pc)
            && (self.view == View::Pc || self.library_alpha)
        {
            indices.sort_by_cached_key(|&i| self.catalog[i].title.to_lowercase())
        }
        if self.view == View::Library {
            // Screenshot_5 style: centered category pills with counts
            let all_n = self.catalog.len();
            let inst_n = self.catalog.iter().filter(|g| g.installed).count();
            let pc_n = self.catalog.iter().filter(|g| g.pc).count();
            let rec_n = self.catalog.iter().filter(|g| g.recent > 0).count();
            let tabs = [
                (format!("ALL GAMES  {all_n}"), 136),
                (format!("INSTALLED  {inst_n}"), 132),
                (format!("PC GAMES  {pc_n}"), 126),
                (format!("RECENT  {rec_n}"), 114),
            ];
            let gap = 8;
            let total: i32 = tabs.iter().map(|t| t.1).sum::<i32>() + gap * (tabs.len() as i32 - 1);
            let mut x = 76 + (932 - total) / 2;
            for (i, (label, w)) in tabs.into_iter().enumerate() {
                let r = Rect(x, 46, w, 28);
                self.targets.push((r, LibraryTab(i)));
                let active = i == self.library_tab;
                if active || self.hover == Some(r) {
                    p.round(r, if active { 0x3b4754 } else { FOCUS }, 14.);
                }
                p.label(
                    Rect(r.0 + 12, r.1, r.2 - 24, r.3),
                    11,
                    if active { LIGHT } else { SUB },
                    &label,
                );
                x += w + gap;
            }
            // Second row: [ ALL | VR | NON-VR ] segmented capsule with white active pill
            let seg = Rect(412, 80, 260, 28);
            p.round(seg, 0x1a212b, 14.);
            for (i, (label, w, ox)) in [("ALL", 84, 0), ("VR", 84, 86), ("NON-VR", 88, 172)]
                .into_iter()
                .enumerate()
            {
                let r = Rect(seg.0 + ox, seg.1, w, seg.3);
                self.targets.push((r, LibraryVr(i)));
                let active = i == self.library_vr;
                let focus = self.hover == Some(r);
                if active {
                    p.round(r, 0xf4f7fb, 14.);
                } else if focus {
                    p.round(r, FOCUS, 14.);
                }
                p.label(
                    Rect(r.0 + 18, r.1, r.2 - 24, r.3),
                    11,
                    if active { 0x131922 } else if focus { LIGHT } else { SUB },
                    label,
                );
            }
        } else {
            let title = match self.view {
                View::Search => "Search results",
                View::Pc => "Installed on PC",
                _ => "Recent games",
            };
            p.text(76, 72, 22, LIGHT, title);
            if self.view == View::Pc {
                p.text(286, 72, 14, SUB, &format!("{} games", indices.len()));
                self.tile(
                    p,
                    Rect(652, 46, 168, 34),
                    "▶  PC Desktop",
                    Run(Action::Desktop),
                    self.stream_active,
                );
                self.tile(
                    p,
                    Rect(828, 46, 180, 34),
                    "Theater & Screens",
                    Go(View::Link),
                    false,
                );
            } else {
                p.text(900, 72, 15, SUB, &format!("{} games", indices.len()));
            }
        }
        if indices.is_empty() {
            self.set_scroll_max(0.0);
            p.text(76, 156, 19, SUB, "No matching games");
            self.tile(p, Rect(76, 190, 220, 48), "Library", Go(View::Library), false)
        } else if self.view == View::Search {
            let clip = Rect(70, 86, 944, 184);
            let content_w = indices.len() as i32 * 188;
            let scroll = self.set_scroll_max((content_w - clip.2).max(0) as f32);
            self.with_clip(p, clip, |this| {
                for (i, &idx) in indices.iter().enumerate() {
                    let x = 76 + i as i32 * 188 - scroll;
                    if x + 174 < clip.0 || x > clip.0 + clip.2 {
                        continue;
                    }
                    let g = this.catalog[idx].clone();
                    this.cover(p, Rect(x, 90, 174, 140), &g, true);
                    p.label(Rect(x, 232, 174, 30), 15, LIGHT, &g.title);
                    if g.pc {
                        p.block(Rect(x + 4, 94, if g.vr { 68 } else { 36 }, 22), 0x214969);
                        p.text(x + 10, 110, 13, LIGHT, if g.vr { "PC + VR" } else { "PC" });
                    }
                }
            });
            p.scrollbar_h(Rect(76, 266, 932, 4), self.scroll, self.scroll_max);
        } else {
            let is_lib = self.view == View::Library;
            let clip = if is_lib {
                Rect(70, 114, 944, 424)
            } else {
                Rect(70, 86, 944, 452)
            };
            let rows = indices.len().div_ceil(6) as i32;
            let pitch = if is_lib { 204 } else { 206 };
            let content_h = rows * pitch + if is_lib { 32 } else { 8 };
            let scroll = self.set_scroll_max((content_h - clip.3).max(0) as f32);
            self.with_clip(p, clip, |this| {
                for (i, &idx) in indices.iter().enumerate() {
                    let i = i as i32;
                    let (x, y, w, h) = if is_lib {
                        (76 + i % 6 * 156, 118 + i / 6 * 204 - scroll, 144, 184)
                    } else {
                        (76 + i % 6 * 156, 90 + i / 6 * 206 - scroll, 142, 162)
                    };
                    let item_h = if is_lib { h } else { h + 32 };
                    if y + item_h < clip.1 || y > clip.1 + clip.3 {
                        continue;
                    }
                    let g = this.catalog[idx].clone();
                    this.cover(p, Rect(x, y, w, h), &g, true);
                    if !is_lib {
                        p.label(Rect(x, y + h + 2, w, 30), 15, LIGHT, &g.title);
                    }
                    if g.pc {
                        p.block(Rect(x + 4, y + 4, if g.vr { 68 } else { 36 }, 22), 0x214969);
                        p.text(
                            x + 10,
                            y + 20,
                            13,
                            LIGHT,
                            if g.vr { "PC + VR" } else { "PC" },
                        );
                    }
                }
            });
            let track = if is_lib {
                Rect(1010, 118, 4, 378)
            } else {
                Rect(1010, 90, 4, 444)
            };
            p.scrollbar_v(track, self.scroll, self.scroll_max);
        }
        // Bottom-right floating sort/filter pill on Library
        if self.view == View::Library {
            let sort_r = Rect(836, 504, 172, 32);
            self.targets.push((sort_r, LibrarySort));
            p.round(
                sort_r,
                if self.hover == Some(sort_r) {
                    FOCUS
                } else {
                    0x262f3b
                },
                8.,
            );
            p.label(
                Rect(sort_r.0 + 12, sort_r.1, sort_r.2 - 24, sort_r.3),
                11,
                LIGHT,
                if self.library_alpha {
                    "↑↓ ALPHABETICAL"
                } else {
                    "↑↓ RECENT"
                },
            );
        }
        if self.view == View::Search {
            for (row, chars) in ["1234567890", "QWERTYUIOP", "ASDFGHJKL<", "ZXCVBNM .-"]
                .into_iter()
                .enumerate()
            {
                for (col, ch) in chars.chars().enumerate() {
                    let label = match ch {
                        '<' => "⌫".into(),
                        ' ' => "Space".into(),
                        c => c.to_string(),
                    };
                    let r = Rect(76 + col as i32 * 92, 274 + row as i32 * 54, 86, 46);
                    self.targets.push((r, Key(ch)));
                    let focus = self.hover == Some(r);
                    p.card(r, if focus { FOCUS } else { 0x232c38 });
                    p.label(Rect(r.0 + 8, r.1, r.2 - 16, r.3), 16, LIGHT, &label);
                }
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
    for (view, x, y) in [(View::Home, 890., 284.), (View::Game(42), 215., 425.)] {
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
fn bar_only_shows_just_the_dock() {
    let mut ui = Panel {
        bar_only: true,
        ..Default::default()
    };
    let mut buf = vec![0; crate::memory::BYTES];
    assert!(ui.paint(&mut buf, true));
    assert!(ui.targets.iter().any(|t| t.1 == Go(View::Home)));
    assert!(!ui.targets.iter().any(|t| t.1 == Go(View::Library)));
    let above_dock = (H as usize - 70) * W as usize * 4;
    assert!(buf[..above_dock].iter().all(|&b| b == 0));
    crate::activate(&mut ui, Go(View::Library));
    assert!(!ui.bar_only);
}

#[test]
fn menu_is_modal() {
    let mut ui = Panel::default();
    let mut buf = vec![0; crate::memory::BYTES];
    assert!(ui.paint(&mut buf, true));
    crate::activate(&mut ui, Menu);
    assert!(ui.paint(&mut buf, true));
    assert!(ui.targets.iter().any(|t| t.1 == Go(View::Home)));
    assert!(ui.targets.iter().any(|t| t.1 == MenuDismiss));
    // The page under the menu is not clickable.
    assert!(!ui.targets.iter().any(|t| t.1 == Go(View::Wifi)));
    crate::activate(&mut ui, MenuDismiss);
    assert!(!ui.menu);
}

#[test]
fn home_has_every_section() {
    let mut ui = Panel::default();
    let mut buf = vec![0; crate::memory::BYTES];
    assert!(ui.paint(&mut buf, true));
    for cmd in [
        Go(View::Home),
        Go(View::Library),
        Go(View::Store),
        Go(View::Friends),
        Go(View::News),
        Go(View::Downloads),
        Go(View::Controls),
        Go(View::Pc),
        Go(View::Power),
        Go(View::Search),
        Go(View::Wifi),
        Steam,
    ] {
        assert!(ui.targets.iter().any(|t| t.1 == cmd), "{cmd:?}");
    }
    assert!(!ui.targets.iter().any(|t| t.1 == AcceptSteam));
}

#[test]
fn shot_view_goes_back_to_media() {
    let mut ui = Panel {
        view: View::Shot(0),
        ..Default::default()
    };
    let mut buf = vec![0; crate::memory::BYTES];
    assert!(ui.paint(&mut buf, true));
    let cmd = ui.targets.iter().find(|t| t.1 == Go(View::Shots)).unwrap().1;
    crate::activate(&mut ui, cmd);
    assert_eq!(ui.view, View::Shots);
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
