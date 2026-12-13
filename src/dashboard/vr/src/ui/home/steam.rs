use super::*;

unsafe extern "C" {
    fn cairo_line_to(c: C, x: f64, y: f64);
    fn cairo_set_line_width(c: C, w: f64);
    fn cairo_stroke(c: C);
    fn cairo_set_source_rgba(c: C, r: f64, g: f64, b: f64, a: f64);
    fn cairo_set_operator(c: C, op: i32);
    fn gmtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
}

#[repr(C)]
#[derive(Default)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: isize,
    tm_zone: *const c_char,
}

// The four cards are one per news entry: two posts of the same app can share a gid,
// and the old code deduplicated the first pass by app id.
fn top_posts(posts: &[crate::news::Post]) -> Vec<crate::news::Post> {
    let mut seen = std::collections::HashSet::new();
    posts
        .iter()
        .filter(|p| seen.insert(p.gid))
        .take(4)
        .cloned()
        .collect()
}

fn format_posted(ts: u64) -> String {
    if ts == 0 {
        return "STEAM NEWS".into();
    }
    let t = ts as i64;
    let mut tm = Tm::default();
    if unsafe { gmtime_r(&t, &mut tm) }.is_null() {
        return "NEWS".into();
    }
    let days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let wday = days.get(tm.tm_wday as usize).copied().unwrap_or("");
    let mon = months.get(tm.tm_mon as usize).copied().unwrap_or("");
    format!("POSTED {wday}, {mon} {}", tm.tm_mday)
}

impl Pen {
    pub(in super::super) fn block(&self, Rect(x, y, w, h): Rect, color: u32) {
        self.color(color);
        unsafe {
            cairo_rectangle(self.0, x as f64, y as f64, w as f64, h as f64);
            cairo_fill(self.0)
        }
    }
    fn line(&self, x: i32, y: i32, pts: &[(i32, i32)]) {
        unsafe {
            cairo_new_path(self.0);
            cairo_set_line_width(self.0, 2.2);
            for (i, (a, b)) in pts.iter().enumerate() {
                let (a, b) = ((x + a) as f64, (y + b) as f64);
                if i == 0 {
                    cairo_move_to(self.0, a, b)
                } else {
                    cairo_line_to(self.0, a, b)
                }
            }
            cairo_stroke(self.0)
        }
    }
    fn round(&self, Rect(x, y, w, h): Rect, n: u32, radius: f64) {
        self.color(n);
        let q = std::f64::consts::FRAC_PI_2;
        let r = radius.min(w as f64 / 2.).min(h as f64 / 2.);
        let r = r as i32;
        unsafe {
            cairo_new_path(self.0);
            for (i, (a, b)) in [
                (x + w - r, y + r),
                (x + w - r, y + h - r),
                (x + r, y + h - r),
                (x + r, y + r),
            ]
            .into_iter()
            .enumerate()
            {
                cairo_arc(
                    self.0,
                    a as f64,
                    b as f64,
                    r as f64,
                    (i as f64 - 1.) * q,
                    i as f64 * q,
                );
            }
            cairo_fill(self.0)
        }
    }

    fn circle(&self, x: i32, y: i32, r: i32) {
        unsafe {
            cairo_new_path(self.0);
            cairo_arc(
                self.0,
                x as f64,
                y as f64,
                r as f64,
                0.,
                std::f64::consts::TAU,
            );
            cairo_fill(self.0)
        }
    }
    fn icon(&self, x: i32, y: i32, i: usize, col: u32, cut: u32) {
        self.color(col);
        let path = |pts: &[(i32, i32)]| self.line(x, y, pts);
        match i {
            // 0: Home
            0 => {
                path(&[(-9, 0), (0, -8), (9, 0)]);
                self.block(Rect(x - 6, y - 2, 12, 9), col);
                self.block(Rect(x - 2, y + 2, 4, 5), cut);
            }
            // 1: Library (2x2 grid)
            1 => {
                for a in [-7, 1] {
                    for b in [-7, 1] {
                        self.block(Rect(x + a, y + b, 6, 6), col);
                    }
                }
            }
            // 2: Store (tag)
            2 => {
                path(&[(-8, -7), (0, -7), (8, 1), (1, 8), (-8, -1), (-8, -7)]);
                self.circle(x - 3, y - 3, 2);
            }
            // 3: Friends
            3 => {
                for a in [-5, 5] {
                    self.circle(x + a, y - 4, 3);
                    path(&[(a - 4, 6), (a - 4, 2), (a, 1), (a + 4, 2), (a + 4, 6)]);
                }
            }
            // 4: Media / News
            4 => {
                path(&[(-8, -6), (8, -6), (8, 6), (-8, 6), (-8, -6)]);
                path(&[(-6, 4), (-2, -1), (2, 3), (6, 0)]);
            }
            // 5: Downloads
            5 => {
                path(&[(0, -8), (0, 3)]);
                path(&[(-5, -2), (0, 3), (5, -2)]);
                path(&[(-8, 4), (-8, 7), (8, 7), (8, 4)]);
            }
            // 6: Settings (gear)
            6 => {
                self.circle(x, y, 6);
                for (a, b) in [
                    (0, 7),
                    (0, -7),
                    (7, 0),
                    (-7, 0),
                    (5, 5),
                    (-5, 5),
                    (5, -5),
                    (-5, -5),
                ] {
                    self.circle(x + a, y + b, 2);
                }
                self.color(cut);
                self.circle(x, y, 3);
            }
            // 7: PC games (gamepad)
            7 => {
                path(&[
                    (-8, -4),
                    (8, -4),
                    (9, 4),
                    (4, 4),
                    (1, 2),
                    (-1, 2),
                    (-4, 4),
                    (-9, 4),
                    (-8, -4),
                ]);
                self.circle(x - 4, y, 2);
                self.circle(x + 4, y, 2);
            }
            // 8: Power
            8 => {
                unsafe {
                    cairo_new_path(self.0);
                    cairo_arc(self.0, x as f64, y as f64, 7., -1., 4.14);
                    cairo_stroke(self.0)
                }
                path(&[(0, -9), (0, -1)]);
            }
            // 9: Hamburger menu
            9 => {
                for dy in [-6, 0, 6] {
                    path(&[(-8, dy), (8, dy)]);
                }
            }
            // 10: Room view / Standing bounds
            10 => {
                self.circle(x, y - 5, 3);
                path(&[(-4, 3), (-4, 0), (4, 0), (4, 3)]);
                unsafe {
                    cairo_new_path(self.0);
                    cairo_arc(self.0, x as f64, (y + 5) as f64, 8., 0.2, 2.94);
                    cairo_stroke(self.0)
                }
            }
            // 11: Speaker / Audio
            11 => {
                self.block(Rect(x - 8, y - 3, 4, 6), col);
                path(&[(-4, -3), (1, -7), (1, 7), (-4, 3)]);
                unsafe {
                    cairo_new_path(self.0);
                    cairo_arc(self.0, (x + 2) as f64, y as f64, 5., -0.8, 0.8);
                    cairo_stroke(self.0)
                }
            }
            // 12: Quest Home emblem
            12 => {
                unsafe {
                    cairo_new_path(self.0);
                    cairo_arc(self.0, x as f64, y as f64, 11., 0., std::f64::consts::TAU);
                    cairo_stroke(self.0)
                }
                self.circle(x + 3, y - 3, 3);
                path(&[(-5, 5), (2, -2)]);
            }
            // 13: Desktop / Monitor
            13 => {
                path(&[(-10, -7), (10, -7), (10, 5), (-10, 5), (-10, -7)]);
                path(&[(0, 5), (0, 8)]);
                path(&[(-5, 8), (5, 8)]);
            }
            // 14: Steam optional icon (linked circles)
            14 => {
                unsafe {
                    cairo_new_path(self.0);
                    cairo_arc(self.0, (x + 3) as f64, (y - 3) as f64, 5., 0., std::f64::consts::TAU);
                    cairo_stroke(self.0);
                    cairo_new_path(self.0);
                    cairo_arc(self.0, (x - 4) as f64, (y + 4) as f64, 3., 0., std::f64::consts::TAU);
                    cairo_stroke(self.0);
                }
                path(&[(-4, 4), (3, -3)]);
            }
            // 15: Notification bell
            15 => {
                path(&[(-6, 4), (-5, -4), (0, -7), (5, -4), (6, 4), (-6, 4)]);
                self.circle(x, y + 6, 2);
            }
            // 16: Wi-Fi
            16 => {
                self.circle(x, y + 6, 2);
                for r in [6., 10.] {
                    unsafe {
                        cairo_new_path(self.0);
                        cairo_arc(self.0, x as f64, (y + 6) as f64, r, -2.35, -0.79);
                        cairo_stroke(self.0)
                    }
                }
            }
            _ => (),
        }
    }
}

impl Panel {
    fn play_button(&mut self, p: &Pen, r: Rect, label: &str, action: Action) {
        self.targets.push((r, Run(action)));
        let Rect(x, y, w, h) = r;
        p.block(
            r,
            if self.hover == Some(r) {
                0x76c62f
            } else {
                GREEN
            },
        );
        p.text(x + 14, y + h / 2 + 6, 16, LIGHT, label);
        p.block(Rect(x + w - 4, y, 4, h), 0x88ce46);
    }
    pub(super) fn play_pc(&mut self, p: &Pen, r: Rect, id: u32) {
        self.play_button(p, r, "▶   Play on PC", Action::Stream(id));
    }
    pub(super) fn play_local(&mut self, p: &Pen, r: Rect, id: u32) {
        self.play_button(p, r, "▶   Play on headset", Action::Start(id));
    }

    fn draw_battery_bar(&self, p: &Pen, x: i32, y: i32, pct: Option<u8>, label: &str) {
        p.text(x, y + 11, 10, SUB, label);
        let fill_w = match pct {
            Some(v) => ((v.min(100) as i32 * 16) / 100).max(2),
            None => 0,
        };
        let col = match pct {
            Some(v) if v <= 20 => 0xe05545,
            Some(_) => 0x76c62f,
            None => 0x454d59,
        };
        p.block(Rect(x, y + 16, 18, 8), 0x2a3340);
        if fill_w > 0 {
            p.block(Rect(x + 1, y + 17, fill_w, 6), col);
        }
        p.block(Rect(x + 18, y + 18, 2, 4), 0x5d697a);
    }

    pub(in super::super) fn rail(&mut self, p: &Pen, interactive: bool) {
        self.chrome(p, interactive, true)
    }
    // full=false draws only the bottom dock, on a transparent surface: the quick bar
    // shown over a running game instead of the whole dashboard.
    pub(in super::super) fn chrome(&mut self, p: &Pen, interactive: bool, full: bool) {
        unsafe {
            cairo_set_operator(p.0, 0);
            cairo_paint(p.0);
            cairo_set_operator(p.0, 2)
        }
        let mut hover_label = None;
        if full {
        // Main center curved panel surface + detached floating left sidebar
        p.card(Rect(68, 0, 948, 526), BG);
        p.card(Rect(10, 54, 46, 458), RAIL);
        // Avatar slot at top of left sidebar
        let avatar_r = Rect(14, 60, 38, 38);
        if interactive {
            self.targets.push((avatar_r, Go(View::Friends)));
        }
        let avatar_drawn = self.avatar.clone().is_some_and(|path| {
            let key = (crate::art::path_id(&path), 38, 38);
            let Some(bytes) = self.covers.file(key, &path) else {
                return false;
            };
            unsafe {
                let s = cairo_image_surface_create_for_data(bytes.as_mut_ptr(), 0, 38, 38, 38 * 4);
                cairo_set_source_surface(p.0, s, 14., 60.);
                cairo_rectangle(p.0, 14., 60., 38., 38.);
                cairo_fill(p.0);
                cairo_surface_destroy(s);
            }
            if self.hover == Some(avatar_r) {
                p.color(MINT);
                unsafe {
                    cairo_new_path(p.0);
                    cairo_set_line_width(p.0, 2.);
                    cairo_rectangle(p.0, 15., 61., 36., 36.);
                    cairo_stroke(p.0);
                }
            }
            true
        });
        if !avatar_drawn {
            p.block(
                avatar_r,
                if self.hover == Some(avatar_r) {
                    0x3b6ea5
                } else {
                    0x294666
                },
            );
            p.color(0xaad2ff);
            p.circle(33, 73, 6);
            p.block(Rect(24, 82, 18, 12), 0xaad2ff);
        }

        let active_rail = match self.view {
            View::Home => 0,
            View::Library | View::Game(_) => 1,
            View::Store => 2,
            View::Friends => 3,
            View::News
            | View::Article(_)
            | View::Notifications
            | View::Shots
            | View::Shot(_) => 4,
            View::Downloads => 5,
            View::Controls | View::Wifi | View::Blue | View::Performance | View::Link => 6,
            View::Pc => 7,
            View::Power => 8,
            View::Search => usize::MAX,
        };
        for (i, (label, cmd)) in [
            ("Home", Go(View::Home)),
            ("Library", Go(View::Library)),
            ("Store", Go(View::Store)),
            ("Friends", Go(View::Friends)),
            ("Media", Go(View::Shots)),
            ("Downloads", Go(View::Downloads)),
            ("Settings", Go(View::Controls)),
            ("PC games", Go(View::Pc)),
            ("Power", Go(View::Power)),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(10, 108 + i as i32 * 44, 46, 44);
            let Rect(x, y, w, h) = r;
            if interactive {
                self.targets.push((r, cmd));
            }
            let focus = self.hover == Some(r);
            let selected = i == active_rail;
            if focus {
                hover_label = Some(label);
            }
            let bg = if selected {
                0xf4f7fb
            } else if focus {
                FOCUS
            } else {
                RAIL
            };
            if selected || focus {
                p.card(r, bg);
            }
            p.icon(
                x + w / 2,
                y + h / 2,
                i,
                if selected {
                    0x131922
                } else if focus {
                    LIGHT
                } else {
                    0x98a4b3
                },
                bg,
            );
        }
        }

        // Detached floating bottom SteamVR dock bar
        let dock = Rect(112, 544, 860, 56);
        p.card(dock, 0x1f2b37);
        p.block(Rect(126, 544, 832, 1), 0x263140);
        let dock_items = [
            (Rect(126, 547, 46, 50), 9, "Menu", Menu, self.menu),
            (
                Rect(178, 547, 46, 50),
                3,
                "Friends",
                Go(View::Friends),
                self.view == View::Friends,
            ),
            (Rect(230, 547, 46, 50), 11, "Mute audio", Run(Action::Mute), false),
            (
                Rect(466, 545, 58, 54),
                12,
                "Quest Home",
                Go(View::Home),
                !self.warning && !matches!(self.view, View::Pc | View::Link),
            ),
            (
                Rect(530, 545, 58, 54),
                13,
                "PC games",
                Go(View::Pc),
                matches!(self.view, View::Pc | View::Link),
            ),
            (Rect(594, 545, 48, 54), 14, "Open Steam dashboard", Steam, self.warning),
            (
                Rect(686, 547, 40, 50),
                15,
                "Notifications",
                Go(View::Notifications),
                self.view == View::Notifications,
            ),
            (Rect(730, 547, 38, 50), 16, "Wi-Fi", Go(View::Wifi), self.view == View::Wifi),
        ];
        for (r, icon_idx, label, cmd, active) in dock_items {
            if interactive {
                self.targets.push((r, cmd));
            }
            let focus = self.hover == Some(r);
            if focus {
                hover_label = Some(label);
            }
            let bg = if active {
                0xf4f7fb
            } else if focus {
                FOCUS
            } else {
                0x1f2b37
            };
            if active || focus {
                p.card(r, bg);
            }
            let col = if active {
                0x131922
            } else if icon_idx == 16 && self.stats.wifi == "up" {
                0x76c62f
            } else if focus {
                LIGHT
            } else {
                0xb0bac5
            };
            p.icon(r.0 + r.2 / 2, r.1 + r.3 / 2, icon_idx, col, bg);
        }

        // Controller + headset battery cluster in bottom bar
        let bat_r = Rect(774, 547, 94, 50);
        if interactive {
            self.targets.push((bat_r, Go(View::Power)));
        }
        if self.hover == Some(bat_r) {
            p.card(bat_r, FOCUS);
            hover_label = Some("Power & batteries");
        }
        let hmd_pct = self.stats.battery.trim_end_matches('%').parse::<u8>().ok();
        self.draw_battery_bar(p, 780, 558, self.ctrl_bat[0], "L");
        self.draw_battery_bar(p, 810, 558, self.ctrl_bat[1], "R");
        self.draw_battery_bar(p, 840, 558, hmd_pct, "H");

        // Live local clock on right side of dock bar
        let clock_r = Rect(872, 547, 92, 50);
        if interactive {
            self.targets.push((clock_r, Go(View::Performance)));
        }
        if self.hover == Some(clock_r) {
            p.card(clock_r, FOCUS);
            hover_label = Some("Performance");
        }
        let clock = if self.clock.is_empty() {
            "—:—"
        } else {
            &self.clock
        };
        p.label(Rect(876, 547, 84, 50), 17, LIGHT, clock);

        if self.confirm.is_some() {
            if interactive {
                self.tile(p, Rect(286, 552, 92, 40), "Cancel", Cancel, false);
            } else {
                p.block(Rect(286, 552, 92, 40), CARD);
                p.label(Rect(298, 552, 74, 40), 16, LIGHT, "Cancel");
            }
        }
        let msg = if !self.status.is_empty() {
            self.status
        } else {
            hover_label.unwrap_or("")
        };
        if !msg.is_empty() {
            let x = if self.confirm.is_some() { 384 } else { 286 };
            p.label(Rect(x, 547, 462 - x, 50), 13, SUB, msg);
        }
    }

    pub(in super::super) fn menu_popup(&mut self, p: &Pen) {
        self.targets.clear();
        p.round(Rect(10, 54, 262, 404), 0x1b222c, 20.);
        p.block(Rect(22, 54, 238, 1), 0x2c3644);
        let menu_av = self.avatar.clone().is_some_and(|path| {
            let key = (crate::art::path_id(&path), 30, 30);
            let Some(bytes) = self.covers.file(key, &path) else {
                return false;
            };
            unsafe {
                let s = cairo_image_surface_create_for_data(bytes.as_mut_ptr(), 0, 30, 30, 30 * 4);
                cairo_set_source_surface(p.0, s, 24., 68.);
                cairo_rectangle(p.0, 24., 68., 30., 30.);
                cairo_fill(p.0);
                cairo_surface_destroy(s);
            }
            true
        });
        if !menu_av {
            p.block(Rect(24, 68, 30, 30), 0x294666);
            p.color(0xaad2ff);
            p.circle(39, 79, 5);
            p.block(Rect(32, 86, 14, 9), 0xaad2ff);
        }
        p.text(66, 89, 16, LIGHT, "Quest");
        let items = [
            ("Home", View::Home, 0),
            ("Library", View::Library, 1),
            ("Store", View::Store, 2),
            ("Friends & Chat", View::Friends, 3),
            ("Media", View::Shots, 4),
            ("Downloads", View::Downloads, 5),
            ("Steam Settings", View::Controls, 6),
            ("VR Settings", View::Performance, 12),
        ];
        for (i, (label, view, icon)) in items.into_iter().enumerate() {
            let r = Rect(10, 112 + i as i32 * 42, 262, 42);
            self.targets.push((r, Go(view)));
            let active = match view {
                View::Library => matches!(
                    self.view,
                    View::Library | View::Game(_) | View::Pc | View::Search
                ),
                View::News => matches!(self.view, View::News | View::Article(_)),
                View::Controls => {
                    matches!(self.view, View::Controls | View::Wifi | View::Blue | View::Link)
                }
                _ => self.view == view,
            };
            let focus = self.hover == Some(r);
            let bg = if active {
                0xf4f7fb
            } else if focus {
                FOCUS
            } else {
                0x1b222c
            };
            if active || focus {
                p.block(r, bg);
            }
            p.icon(
                r.0 + 26,
                r.1 + 21,
                icon,
                if active { 0x131922 } else { 0xcdd5df },
                bg,
            );
            p.label(
                Rect(r.0 + 54, r.1, 180, r.3),
                16,
                if active { 0x131922 } else { LIGHT },
                label,
            );
        }
        self.targets
            .push((Rect(0, 0, W as i32, H as i32), MenuDismiss));
    }

    pub(in super::super) fn top_bar(&mut self, p: &Pen, interactive: bool) {
        unsafe {
            cairo_set_source_rgba(p.0, 0., 0., 0., 0.55);
            cairo_rectangle(p.0, 68., 0., 948., 38.);
            cairo_fill(p.0)
        }
        let back_rect = Rect(74, 0, 82, 38);
        if interactive {
            self.targets.push((back_rect, Back));
        }
        p.label(
            back_rect,
            14,
            if self.hover == Some(back_rect) {
                LIGHT
            } else {
                SUB
            },
            "←  Back",
        );
        p.block(Rect(160, 9, 1, 20), 0x323d4d);

        let search_rect = Rect(170, 2, 440, 34);
        if interactive {
            self.targets.push((search_rect, Go(View::Search)));
        }
        if self.hover == Some(search_rect) || self.view == View::Search {
            p.block(search_rect, 0x1d2633);
        }
        p.color(SUB);
        unsafe {
            cairo_new_path(p.0);
            cairo_arc(p.0, 184., 17., 5., 0., std::f64::consts::TAU);
            cairo_set_line_width(p.0, 1.8);
            cairo_stroke(p.0)
        }
        p.line(184, 17, &[(4, 4), (9, 9)]);
        let search_text = if self.query.is_empty() {
            "Search for games or profiles..."
        } else {
            &self.query
        };
        p.label(
            Rect(202, 2, 400, 34),
            14,
            if self.query.is_empty() { SUB } else { LIGHT },
            search_text,
        );

        let pc_n = self.catalog.iter().filter(|g| g.pc).count();
        let pc_rect = Rect(824, 5, 138, 28);
        if interactive {
            self.targets.push((pc_rect, Go(View::Pc)));
        }
        if self.hover == Some(pc_rect) {
            p.block(pc_rect, FOCUS);
        }
        p.label(
            Rect(832, 5, 126, 28),
            13,
            if self.stats.link { MINT } else { SUB },
            &format!("PC games · {pc_n}"),
        );

        let close_r = Rect(970, 5, 36, 28);
        if interactive {
            self.targets.push((close_r, Close));
        }
        if self.hover == Some(close_r) {
            p.block(close_r, FOCUS);
        }
        p.line(988, 19, &[(-5, -5), (5, 5)]);
        p.line(988, 19, &[(-5, 5), (5, -5)]);
    }

    pub(super) fn steam_home(&mut self, p: &Pen) {
        if self.bar_only {
            self.chrome(p, true, false);
            return;
        }
        self.rail(p, true);
        self.offset = self
            .offset
            .min(self.catalog.len().saturating_sub(1) / 5 * 5);

        let first = self.catalog.get(self.offset).cloned();
        if let Some(g) = &first {
            for i in 0..95 {
                let a = 1. - i as f64 / 95.;
                unsafe {
                    cairo_set_source_rgba(p.0, 0.24, 0.34, 0.44, 0.45 * a);
                    cairo_rectangle(p.0, 68., (i * 3) as f64, 948., 3.);
                    cairo_fill(p.0)
                }
            }
            self.cover(p, Rect(92, 78, 376, 176), g, true);
            if g.vr {
                p.block(Rect(426, 224, 34, 22), 0x0e1218);
                p.text(433, 240, 12, LIGHT, "VR");
            }
            p.label(Rect(92, 256, 620, 24), 17, LIGHT, &g.title);
            let sub_text = if g.pc {
                format!("INSTALLED ON PC  •  {:.1} HRS", g.recent as f64 / 60.)
            } else if g.installed {
                format!("INSTALLED  •  {:.1} HRS", g.recent as f64 / 60.)
            } else {
                format!("NOT INSTALLED  •  {:.1} HRS", g.recent as f64 / 60.)
            };
            let state_color = if g.pc || g.installed { 0x94d766 } else { SUB };
            p.color(state_color);
            if g.pc || g.installed {
                p.circle(97, 287, 3);
            } else {
                p.line(97, 287, &[(0, -4), (0, 5)]);
                p.line(97, 287, &[(-4, 1), (0, 5), (4, 1)]);
            }
            p.text(106, 294, 12, SUB, &sub_text);
            if g.pc {
                self.play_pc(p, Rect(842, 266, 158, 36), g.id);
            }
            unsafe {
                cairo_rectangle(p.0, 476., 76., 540., 182.);
                cairo_clip(p.0);
            }
            for i in 1..6 {
                if let Some(game) = self.catalog.get(self.offset + i).cloned() {
                    self.cover(
                        p,
                        Rect(478 + (i as i32 - 1) * 126, 78, 116, 176),
                        &game,
                        true,
                    );
                }
            }
            unsafe { cairo_reset_clip(p.0) }
        } else {
            self.tile(
                p,
                Rect(92, 130, 260, 54),
                "Browse Library",
                Go(View::Library),
                true,
            )
        }
        p.text(92, 65, 17, LIGHT, "Recent Games");
        for (i, (x, cmd, arrow)) in [(920, Turn(false), "‹"), (966, Turn(true), "›")]
            .into_iter()
            .enumerate()
        {
            let r = Rect(x, 46, 40, 26);
            let available = if i == 0 {
                self.offset > 0
            } else {
                self.offset + 5 < self.catalog.len()
            };
            if available {
                self.targets.push((r, cmd));
            }
            p.label(
                r,
                19,
                if !available {
                    0x3a4350
                } else if self.hover == Some(r) {
                    LIGHT
                } else {
                    SUB
                },
                arrow,
            );
        }
        self.top_bar(p, true);

        let tabs = [
            ("WHAT'S NEW", Go(View::News), 96),
            ("FRIENDS", Go(View::Friends), 76),
            ("RECOMMENDED", Go(View::Store), 116),
        ];
        let gap = 6;
        let total: i32 = tabs.iter().map(|t| t.2).sum::<i32>() + gap * (tabs.len() as i32 - 1);
        let mut x = (W as i32 - total) / 2;
        for (i, (label, cmd, width)) in tabs.into_iter().enumerate() {
            let r = Rect(x, 311, width, 30);
            self.targets.push((r, cmd));
            let focus = self.hover == Some(r);
            if i == 0 || focus {
                p.card(r, if focus { FOCUS } else { 0x3b4754 });
            }
            p.label(Rect(x + 10, r.1, width - 20, r.3), 11, if i == 0 { LIGHT } else { SUB }, label);
            x += width + gap;
        }
        let posts = top_posts(&self.posts);
        for (i, post) in posts.iter().enumerate() {
            let x = 92 + i as i32 * 230;
            p.text(
                x,
                362,
                10,
                MINT,
                if i % 2 == 0 {
                    "REGULAR UPDATE"
                } else {
                    "NEWS"
                },
            );
            let r = Rect(x, 367, 220, 148);
            self.targets.push((r, Go(View::Article(post.gid))));
            p.block(
                r,
                if self.hover == Some(r) {
                    FOCUS
                } else {
                    0x171e28
                },
            );
            let title = self
                .catalog
                .iter()
                .find(|g| g.id == post.id)
                .map(|g| g.title.clone())
                .unwrap_or_else(|| "Steam News".into());
            self.cover(
                p,
                Rect(x, 367, 220, 102),
                &Game {
                    id: post.id,
                    title,
                    ..Default::default()
                },
                false,
            );
            p.text(x + 8, 482, 10, SUB, &format_posted(post.time));
            p.label(Rect(x + 8, 487, 204, 22), 13, LIGHT, &post.title);
        }
        if posts.is_empty() {
            self.tile(p, Rect(92, 390, 220, 50), "What's new", Go(View::News), false)
        }
    }
}

#[test]
fn posted_dates() {
    assert_eq!(format_posted(0), "STEAM NEWS");
    // 1700000000 = 2023-11-14T22:13:20 UTC, a Tuesday.
    assert_eq!(format_posted(1_700_000_000), "POSTED Tue, Nov 14");
}

#[test]
fn news_cards_are_unique() {
    let post = |gid| crate::news::Post {
        id: 1,
        gid,
        title: format!("P{gid}"),
        summary: String::new(),
        time: 0,
    };
    let list = [post(1), post(1), post(2), post(3), post(4), post(5)];
    let top = top_posts(&list);
    assert_eq!(top.len(), 4);
    assert_eq!(top.iter().map(|p| p.gid).collect::<Vec<_>>(), [1, 2, 3, 4]);
}

#[test]
fn rail_avatar_paints_image() {
    let dir = std::env::temp_dir().join(format!("q1-rail-avatar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("av.bmp");
    // 1x1 24-bit BMP filled with solid green (B=0, G=255, R=0), padded to 4 bytes.
    let mut b = b"BM".to_vec();
    b.extend_from_slice(&58u32.to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&1i32.to_le_bytes());
    b.extend_from_slice(&1i32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&4u32.to_le_bytes());
    b.extend_from_slice(&[0; 16]);
    b.extend_from_slice(&[0, 255, 0, 0]);
    std::fs::write(&path, &b).unwrap();

    let mut ui = Panel::default();
    ui.avatar = Some(path);
    let mut px = vec![0u8; crate::memory::BYTES];
    assert!(ui.paint(&mut px, true));
    // Center of avatar_r (14..52, 60..98) is (33, 79), BGRA in Cairo ARGB32.
    let off = (79 * W as usize + 33) * 4;
    assert_eq!((px[off], px[off + 1], px[off + 2]), (0, 255, 0));
    let _ = std::fs::remove_dir_all(&dir);
}
