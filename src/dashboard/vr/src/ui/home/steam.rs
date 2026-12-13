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

fn format_posted_at(ts: u64, now: u64) -> String {
    if ts == 0 {
        return "STEAM NEWS".into();
    }
    if now >= ts {
        let diff = now - ts;
        if diff < 3600 {
            let mins = (diff / 60).max(1);
            return if mins == 1 {
                "1 MIN AGO".into()
            } else {
                format!("{mins} MINS AGO")
            };
        }
        if diff < 86_400 {
            let hrs = diff / 3600;
            return if hrs == 1 {
                "1 HOUR AGO".into()
            } else {
                format!("{hrs} HOURS AGO")
            };
        }
        if diff < 7 * 86_400 {
            let days = diff / 86_400;
            return if days == 1 {
                "1 DAY AGO".into()
            } else {
                format!("{days} DAYS AGO")
            };
        }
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

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn format_posted(ts: u64) -> String {
    format_posted_at(ts, unix_now())
}

pub(super) fn is_playing(detail: &str) -> bool {
    !detail.is_empty()
        && !matches!(
            detail,
            "Offline"
                | "Online"
                | "Busy"
                | "Away"
                | "Snooze"
                | "Looking to trade"
                | "Looking to play"
        )
}

fn calendar_days(now: u64) -> [(String, bool); 5] {
    let days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let base = now as i64;
    std::array::from_fn(|i| {
        let t = base + (i as i64 - 2) * 86_400;
        let mut tm = Tm::default();
        if now == 0 || unsafe { gmtime_r(&t, &mut tm) }.is_null() {
            let fallback = ["Mon", "Tue", "Wed", "Thu", "Fri"][i];
            return (fallback.into(), i == 2);
        }
        let wday = days.get(tm.tm_wday as usize).copied().unwrap_or("");
        (format!("{wday} {}", tm.tm_mday), i == 2)
    })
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
    pub(in super::super) fn round(&self, Rect(x, y, w, h): Rect, n: u32, radius: f64) {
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
                0x243347
            } else if focus {
                FOCUS
            } else {
                RAIL
            };
            if selected || focus {
                p.card(r, bg);
            }
            if selected {
                p.block(Rect(0, y + 6, 3, h - 12), 0x1a9fff);
            }
            p.icon(
                x + w / 2,
                y + h / 2,
                i,
                if selected || focus {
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
                if self.stream_active || self.stats.link {
                    "Remote PC (Live)"
                } else {
                    "PC Desktop & Games"
                },
                Go(if self.stream_active || self.stats.link {
                    View::Link
                } else {
                    View::Pc
                }),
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
        } else if self.stream_active || self.stats.link {
            // Live Remote PC taskbar pills: click to focus Theater Mode or manage screens/apps.
            let name = if self.active_stream_name.is_empty() {
                "PC Desktop"
            } else {
                self.active_stream_name.as_str()
            };
            let pill = Rect(284, 551, 122, 42);
            if interactive {
                self.targets.push((pill, TheaterFocus));
            }
            let focus_p = self.hover == Some(pill);
            if focus_p {
                hover_label = Some("Return to Theater");
            }
            p.round(pill, if focus_p { FOCUS } else { 0x1b3326 }, 8.);
            p.color(0x76c62f);
            p.circle(296, 572, 4);
            p.label(Rect(305, 551, 96, 42), 12, LIGHT, name);

            let mgr = Rect(410, 551, 50, 42);
            if interactive {
                self.targets.push((mgr, Go(View::Link)));
            }
            let focus_m = self.hover == Some(mgr);
            if focus_m {
                hover_label = Some("Screens & PC apps");
            }
            p.round(
                mgr,
                if self.view == View::Link {
                    0x243b55
                } else if focus_m {
                    FOCUS
                } else {
                    0x253241
                },
                8.,
            );
            p.icon(mgr.0 + 25, mgr.1 + 21, 13, LIGHT, 0x253241);
        }
        let msg = if !self.status.is_empty() {
            self.status
        } else {
            hover_label.unwrap_or("")
        };
        if !msg.is_empty() && !(self.stream_active || self.stats.link) {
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
        let clip = Rect(92, 74, 924, 184);
        let content_w = if self.catalog.is_empty() {
            0
        } else {
            376 + self.catalog.len().saturating_sub(1) as i32 * 126
        };
        let scroll = self.set_scroll_max((content_w - clip.2).max(0) as f32);

        if !self.catalog.is_empty() {
            let featured_idx = if self.scroll < 200.0 {
                0
            } else {
                (1 + ((self.scroll - 200.0) / 126.0) as usize).min(self.catalog.len() - 1)
            };
            let g = self.catalog[featured_idx].clone();
            for i in 0..95 {
                let a = 1. - i as f64 / 95.;
                unsafe {
                    cairo_set_source_rgba(p.0, 0.24, 0.34, 0.44, 0.45 * a);
                    cairo_rectangle(p.0, 68., (i * 3) as f64, 948., 3.);
                    cairo_fill(p.0)
                }
            }
            let catalog = self.catalog.clone();
            self.with_clip(p, clip, |this| {
                for (i, game) in catalog.iter().enumerate() {
                    let (x, w) = if i == 0 {
                        (92 - scroll, 376)
                    } else {
                        (478 + (i as i32 - 1) * 126 - scroll, 116)
                    };
                    if x + w < clip.0 || x > clip.0 + clip.2 {
                        continue;
                    }
                    this.cover(p, Rect(x, 78, w, 176), game, true);
                    if i == 0 && game.vr {
                        p.block(Rect(x + 334, 224, 34, 22), 0x0e1218);
                        p.text(x + 341, 240, 12, LIGHT, "VR");
                    }
                }
            });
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
            p.scrollbar_h(Rect(92, 304, 924, 3), self.scroll, self.scroll_max);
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
                self.scroll > 1.0
            } else {
                self.scroll + 1.0 < self.scroll_max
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

        let playing_count = self
            .home_friends
            .iter()
            .filter(|r| is_playing(&r.detail))
            .count();
        let online_count = self.home_friends.iter().filter(|r| r.active).count();
        let badge_count = if playing_count > 0 {
            playing_count
        } else {
            online_count
        };

        // Center in-place Home tab switcher: < WHAT'S NEW ● | FRIENDS [N] | RECOMMENDED >
        let tabs = [
            ("WHAT'S NEW", 0usize, 114i32),
            ("FRIENDS", 1usize, if badge_count > 0 { 104 } else { 82 }),
            ("RECOMMENDED", 2usize, 118),
        ];
        let gap = 6;
        let nav_w = 26;
        let tabs_w: i32 = tabs.iter().map(|t| t.2).sum::<i32>() + gap * (tabs.len() as i32 - 1);
        let total = tabs_w + (nav_w + gap) * 2;
        let mut x = (W as i32 - total) / 2;

        let prev_r = Rect(x, 311, nav_w, 30);
        self.targets
            .push((prev_r, HomeTab((self.home_tab + 2) % 3)));
        if self.hover == Some(prev_r) {
            p.card(prev_r, FOCUS);
        }
        p.label(
            prev_r,
            16,
            if self.hover == Some(prev_r) { LIGHT } else { SUB },
            "‹",
        );
        x += nav_w + gap;

        for (label, idx, width) in tabs {
            let r = Rect(x, 311, width, 30);
            self.targets.push((r, HomeTab(idx)));
            let focus = self.hover == Some(r);
            let active = self.home_tab == idx;
            if active || focus {
                p.card(r, if focus { FOCUS } else { 0x3b4754 });
            }
            let text_w = if idx == 0 && !self.posts.is_empty() {
                width - 26
            } else if idx == 1 && badge_count > 0 {
                width - 36
            } else {
                width - 16
            };
            p.label(
                Rect(x + 10, r.1, text_w, r.3),
                11,
                if active || focus { LIGHT } else { SUB },
                label,
            );
            if idx == 0 && !self.posts.is_empty() {
                p.color(0x1a9fff);
                p.circle(x + width - 12, r.1 + 15, 3);
            } else if idx == 1 && badge_count > 0 {
                let badge = if badge_count > 99 {
                    "99+".into()
                } else {
                    badge_count.to_string()
                };
                let br = Rect(x + width - 26, r.1 + 6, 20, 18);
                p.round(br, if playing_count > 0 { GREEN } else { 0x2c5b84 }, 6.);
                p.label(Rect(br.0 + 3, br.1, br.2 - 6, br.3), 10, LIGHT, &badge);
            }
            x += width + gap;
        }

        let next_r = Rect(x, 311, nav_w, 30);
        self.targets
            .push((next_r, HomeTab((self.home_tab + 1) % 3)));
        if self.hover == Some(next_r) {
            p.card(next_r, FOCUS);
        }
        p.label(
            next_r,
            16,
            if self.hover == Some(next_r) { LIGHT } else { SUB },
            "›",
        );

        match self.home_tab {
            1 => self.home_friends_tab(p, playing_count),
            2 => self.home_recommended_tab(p),
            _ => self.home_whats_new(p),
        }
    }

    pub(super) fn draw_friend_avatar(&mut self, p: &Pen, r: Rect, row: &Row) {
        let drawn = !row.key.is_empty() && {
            let path = std::path::Path::new(&row.key);
            let key = (crate::art::path_id(path), r.2, r.3);
            if let Some(bytes) = self.covers.file(key, path) {
                unsafe {
                    let s = cairo_image_surface_create_for_data(
                        bytes.as_mut_ptr(),
                        0,
                        r.2,
                        r.3,
                        r.2 * 4,
                    );
                    cairo_set_source_surface(p.0, s, r.0 as f64, r.1 as f64);
                    cairo_rectangle(p.0, r.0 as f64, r.1 as f64, r.2 as f64, r.3 as f64);
                    cairo_fill(p.0);
                    cairo_surface_destroy(s);
                }
                true
            } else {
                false
            }
        };
        if !drawn {
            p.block(
                r,
                if is_playing(&row.detail) {
                    0x2b573b
                } else if row.active {
                    0x264b6e
                } else {
                    0x25303e
                },
            );
            let initial: String = row.title.chars().next().unwrap_or('?').to_string();
            p.label(
                Rect(r.0 + r.2 / 2 - 7, r.1, 16, r.3),
                if r.2 >= 48 { 20 } else { 15 },
                LIGHT,
                &initial,
            );
        }
        let accent = if is_playing(&row.detail) {
            0x94d766
        } else if row.active {
            MINT
        } else {
            0x445060
        };
        p.block(Rect(r.0, r.1 + r.3 - 3, r.2, 3), accent);
    }

    fn home_whats_new(&mut self, p: &Pen) {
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
            let r = Rect(x, 367, 220, 152);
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
            p.text(x + 8, 483, 10, SUB, &format_posted(post.time));
            p.label(Rect(x + 8, 489, 204, 24), 13, LIGHT, &post.title);
        }
        if posts.is_empty() {
            self.tile(p, Rect(92, 384, 220, 50), "What's new", Go(View::News), false)
        }
    }

    fn home_friends_tab(&mut self, p: &Pen, playing_count: usize) {
        p.text(92, 362, 11, SUB, "FAVORITES");
        let all_r = Rect(366, 346, 80, 22);
        self.targets.push((all_r, Go(View::Friends)));
        p.label(
            all_r,
            11,
            if self.hover == Some(all_r) { LIGHT } else { MINT },
            "All friends ›",
        );

        let friends = self.home_friends.clone();
        if friends.is_empty() {
            p.card(Rect(92, 370, 908, 146), 0x171e28);
            p.text(
                114,
                420,
                16,
                SUB,
                "Friends list loads from Steam once signed in.",
            );
            self.tile(
                p,
                Rect(114, 444, 210, 44),
                "Open Friends & Chat",
                Go(View::Friends),
                false,
            );
            return;
        }

        // Left: horizontal Favorites avatar cards (up to 4)
        for (i, row) in friends.iter().take(4).enumerate() {
            let x = 92 + i as i32 * 90;
            let card_r = Rect(x, 370, 82, 148);
            self.targets.push((card_r, Go(View::Friends)));
            p.round(
                card_r,
                if self.hover == Some(card_r) {
                    FOCUS
                } else {
                    0x1a222d
                },
                10.,
            );
            self.draw_friend_avatar(p, Rect(x + 13, 382, 56, 56), row);
            p.label(
                Rect(x + 6, 446, 70, 20),
                11,
                LIGHT,
                &row.title.chars().take(10).collect::<String>(),
            );
            let status_col = if is_playing(&row.detail) {
                0x94d766
            } else if row.active {
                MINT
            } else {
                SUB
            };
            let status_txt = if is_playing(&row.detail) {
                "In-Game"
            } else {
                &row.detail
            };
            p.label(Rect(x + 6, 468, 70, 18), 10, status_col, status_txt);
        }

        // Right: "N friends are playing now" / Online Activity cards
        let right_x = 468;
        let heading = if playing_count == 1 {
            "1 friend is playing now".into()
        } else if playing_count > 1 {
            format!("{playing_count} friends are playing now")
        } else {
            "Friend Activity".into()
        };
        if playing_count > 0 {
            p.color(0x94d766);
            p.circle(right_x + 5, 358, 4);
            p.text(right_x + 15, 362, 12, LIGHT, &heading);
        } else {
            p.text(right_x, 362, 12, SUB, &heading);
        }

        let playing: Vec<Row> = friends
            .iter()
            .filter(|r| is_playing(&r.detail))
            .take(2)
            .cloned()
            .collect();
        let showcase: Vec<Row> = if !playing.is_empty() {
            playing
        } else {
            friends.iter().skip(4).take(2).cloned().collect()
        };

        if showcase.is_empty() {
            let r = Rect(right_x, 370, 532, 148);
            self.targets.push((r, Go(View::Friends)));
            p.round(
                r,
                if self.hover == Some(r) {
                    FOCUS
                } else {
                    0x171e28
                },
                10.,
            );
            p.text(
                right_x + 20,
                428,
                15,
                SUB,
                "No friends are currently in a game.",
            );
            p.text(
                right_x + 20,
                458,
                12,
                MINT,
                "Select to view all friends & chat ›",
            );
            return;
        }

        for (i, row) in showcase.iter().enumerate() {
            let x = right_x + i as i32 * 270;
            let card_r = Rect(x, 370, 262, 148);
            self.targets.push((card_r, Go(View::Friends)));
            p.round(
                card_r,
                if self.hover == Some(card_r) {
                    FOCUS
                } else {
                    0x171e28
                },
                10.,
            );
            let matched = self
                .catalog
                .iter()
                .find(|g| g.title.eq_ignore_ascii_case(&row.detail))
                .cloned();
            if let Some(game) = matched {
                self.cover(p, Rect(x, 370, 262, 86), &game, false);
            } else {
                p.block(Rect(x, 370, 262, 86), 0x1e2b3b);
                p.block(Rect(x, 370, 262, 3), if is_playing(&row.detail) { 0x94d766 } else { MINT });
                p.label(
                    Rect(x + 12, 396, 238, 30),
                    15,
                    LIGHT,
                    if is_playing(&row.detail) {
                        &row.detail
                    } else {
                        &row.title
                    },
                );
            }
            self.draw_friend_avatar(p, Rect(x + 10, 466, 40, 40), row);
            p.label(Rect(x + 60, 466, 192, 20), 13, LIGHT, &row.title);
            p.label(
                Rect(x + 60, 488, 192, 18),
                11,
                if is_playing(&row.detail) {
                    0x94d766
                } else {
                    SUB
                },
                &row.detail,
            );
        }
    }

    fn home_recommended_tab(&mut self, p: &Pen) {
        p.text(92, 362, 12, LIGHT, "Your Personal Calendar");
        p.text(254, 362, 10, SUB, "Featured & new on Steam");

        let days = calendar_days(unix_now());
        // Source up to 10 titles from Store recommendations, falling back to catalog.
        let recs: Vec<(String, String, bool, Option<u32>)> = if !self.home_recommended.is_empty() {
            self.home_recommended
                .iter()
                .take(10)
                .map(|r| (r.title.clone(), r.detail.clone(), r.active, None))
                .collect()
        } else {
            self.catalog
                .iter()
                .take(10)
                .map(|g| {
                    (
                        g.title.clone(),
                        if g.pc {
                            "PC Library".into()
                        } else if g.installed {
                            "Installed".into()
                        } else {
                            "In Library".into()
                        },
                        false,
                        Some(g.id),
                    )
                })
                .collect()
        };

        for (col, (day_label, is_today)) in days.iter().enumerate() {
            let x = 92 + col as i32 * 126;
            let hdr = Rect(x, 370, 118, 22);
            p.block(hdr, if *is_today { 0x1a9fff } else { 0x202936 });
            p.label(
                Rect(x + 8, hdr.1, 102, hdr.3),
                10,
                if *is_today { LIGHT } else { SUB },
                day_label,
            );
            for slot in 0..2 {
                let idx = col * 2 + slot;
                let y = 396 + slot as i32 * 64;
                let tile_r = Rect(x, y, 118, 58);
                if let Some((title, detail, discounted, game_id)) = recs.get(idx) {
                    let cmd = match game_id {
                        Some(id) => Go(View::Game(*id)),
                        None => Go(View::Store),
                    };
                    self.targets.push((tile_r, cmd));
                    p.block(
                        tile_r,
                        if self.hover == Some(tile_r) {
                            FOCUS
                        } else if *is_today {
                            0x1d2b3c
                        } else {
                            0x171e28
                        },
                    );
                    if *discounted {
                        p.block(Rect(x, y, 3, 58), 0x94d766);
                    }
                    p.label(Rect(x + 7, y + 6, 104, 22), 11, LIGHT, title);
                    if *discounted {
                        p.round(Rect(x + 7, y + 32, 66, 18), GREEN, 4.);
                        p.label(Rect(x + 11, y + 32, 58, 18), 10, LIGHT, detail);
                    } else {
                        p.label(Rect(x + 7, y + 32, 104, 18), 10, SUB, detail);
                    }
                } else {
                    p.block(tile_r, 0x151c25);
                }
            }
        }

        // Right banner: Explore Your Discovery Queue
        let dq = Rect(736, 370, 264, 148);
        self.targets.push((dq, Go(View::Store)));
        p.round(
            dq,
            if self.hover == Some(dq) {
                FOCUS
            } else {
                0x1b2e44
            },
            12.,
        );
        p.block(Rect(736, 370, 264, 4), 0x1a9fff);
        p.text(754, 396, 10, MINT, "DISCOVERY QUEUE");
        p.text(754, 422, 17, LIGHT, "Explore Your");
        p.text(754, 444, 17, LIGHT, "Discovery Queue");
        p.label(
            Rect(754, 452, 228, 22),
            11,
            SUB,
            "Featured games & specials on Steam",
        );
        p.round(Rect(754, 480, 134, 28), 0x1a9fff, 6.);
        p.label(Rect(764, 480, 114, 28), 12, LIGHT, "Explore Store ›");
    }
}

#[test]
fn posted_dates() {
    assert_eq!(format_posted_at(0, 1_700_000_000), "STEAM NEWS");
    // 1700000000 = 2023-11-14T22:13:20 UTC, a Tuesday.
    assert_eq!(
        format_posted_at(1_700_000_000, 1_701_000_000),
        "POSTED Tue, Nov 14"
    );
    assert_eq!(
        format_posted_at(1_700_000_000, 1_700_007_200),
        "2 HOURS AGO"
    );
    assert_eq!(
        format_posted_at(1_700_000_000, 1_700_086_400),
        "1 DAY AGO"
    );
    assert_eq!(
        format_posted_at(1_700_000_000, 1_700_259_200),
        "3 DAYS AGO"
    );
}

#[test]
fn playing_status_distinguishes_games() {
    assert!(!is_playing("Offline"));
    assert!(!is_playing("Online"));
    assert!(!is_playing("Away"));
    assert!(is_playing("Half-Life: Alyx"));
}

#[test]
fn home_tabs_paint_cleanly() {
    let mut ui = Panel::default();
    ui.home_friends.push(Row {
        title: "Alex".into(),
        detail: "Half-Life: Alyx".into(),
        key: String::new(),
        active: true,
    });
    ui.home_recommended.push(Row {
        title: "Portal 2".into(),
        detail: "-80% off".into(),
        key: "620".into(),
        active: true,
    });
    let mut px = vec![0u8; crate::memory::BYTES];
    for tab in 0..3 {
        ui.home_tab = tab;
        assert!(ui.paint(&mut px, true));
    }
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
