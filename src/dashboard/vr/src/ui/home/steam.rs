use super::*;
unsafe extern "C" {
    fn cairo_line_to(c: C, x: f64, y: f64);
    fn cairo_set_line_width(c: C, w: f64);
    fn cairo_stroke(c: C);
    fn cairo_set_source_rgba(c: C, r: f64, g: f64, b: f64, a: f64);
    fn cairo_set_operator(c: C, op: i32);
}
impl Pen {
    pub(super) fn block(&self, Rect(x, y, w, h): Rect, color: u32) {
        self.color(color);
        unsafe {
            cairo_rectangle(self.0, x as f64, y as f64, w as f64, h as f64);
            cairo_fill(self.0)
        }
    }
    fn line(&self, x: i32, y: i32, pts: &[(i32, i32)]) {
        unsafe {
            cairo_new_path(self.0);
            cairo_set_line_width(self.0, 2.5);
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
    fn icon(&self, x: i32, y: i32, i: usize, col: u32) {
        self.color(col);
        let path = |pts: &[(i32, i32)]| self.line(x, y, pts);
        match i {
            0 => {
                path(&[(-10, 0), (0, -9), (10, 0)]);
                self.block(Rect(x - 7, y - 2, 14, 10), col);
                self.block(Rect(x - 2, y + 2, 4, 6), CARD)
            }
            1 => {
                for a in [-8, 1] {
                    for b in [-8, 1] {
                        self.block(Rect(x + a, y + b, 7, 7), col)
                    }
                }
            }
            2 => {
                path(&[(-9, -8), (0, -8), (9, 1), (1, 9), (-9, -1), (-9, -8)]);
                self.circle(x - 4, y - 4, 2)
            }
            3 => {
                for a in [-5, 5] {
                    self.circle(x + a, y - 5, 4);
                    path(&[(a - 4, 7), (a - 4, 3), (a, 1), (a + 4, 3), (a + 4, 7)])
                }
            }
            4 => {
                path(&[(-9, -7), (9, -7), (9, 7), (-9, 7), (-9, -7)]);
                path(&[(-7, 4), (-2, -1), (2, 3), (6, 0)])
            }
            5 => {
                path(&[(0, -10), (0, 3)]);
                path(&[(-6, -2), (0, 4), (6, -2)]);
                path(&[(-9, 4), (-9, 8), (9, 8), (9, 4)])
            }
            6 => {
                self.circle(x, y, 7);
                for (a, b) in [
                    (0, 8),
                    (0, -8),
                    (8, 0),
                    (-8, 0),
                    (6, 6),
                    (-6, 6),
                    (6, -6),
                    (-6, -6),
                ] {
                    self.circle(x + a, y + b, 2)
                }
                self.color(0x181e27);
                self.circle(x, y, 3)
            }
            7 => {
                path(&[
                    (-9, -5),
                    (9, -5),
                    (10, 5),
                    (4, 5),
                    (1, 2),
                    (-1, 2),
                    (-4, 5),
                    (-10, 5),
                    (-9, -5),
                ]);
                self.circle(x - 5, y, 2);
                self.circle(x + 5, y, 2)
            }
            8 => {
                unsafe {
                    cairo_new_path(self.0);
                    cairo_arc(self.0, x as f64, y as f64, 8., -1., 4.14);
                    cairo_stroke(self.0)
                }
                path(&[(0, -10), (0, 0)])
            }
            9 => {
                path(&[(-9, -6), (9, -6), (9, 6), (-9, 6), (-9, -6)]);
                path(&[(-5, 2), (5, 2)])
            }
            10 => {
                path(&[(-8, 6), (6, -8)]);
                path(&[(-5, -8), (6, -8), (6, 3)])
            }
            11 => {
                for a in [-7, 0, 7] {
                    self.circle(x, y + a, 2)
                }
            }
            12 => {
                path(&[(-7, -7), (7, 7)]);
                path(&[(-7, 7), (7, -7)])
            }
            _ => (),
        }
    }
}
impl Panel {
    pub(super) fn play_pc(&mut self, p: &Pen, r: Rect, id: u32) {
        self.targets.push((r, Run(Action::Stream(id))));
        let Rect(x, y, w, h) = r;
        p.block(
            r,
            if self.hover == Some(r) {
                0x76c62f
            } else {
                0x508e1d
            },
        );
        p.text(x + 14, y + h / 2 + 6, 17, LIGHT, "▶   Play on PC");
        p.block(Rect(x + w - 4, y, 4, h), 0x88ce46);
    }
    fn rail(&mut self, p: &Pen) {
        unsafe {
            cairo_set_operator(p.0, 0);
            cairo_paint(p.0);
            cairo_set_operator(p.0, 2)
        }
        p.block(Rect(52, 0, 972, 562), 0x0e1218);
        p.block(Rect(2, 70, 48, 442), 0x131922);
        for (i, (label, cmd)) in [
            ("Home", Go(View::Home)),
            ("Library", Go(View::Library)),
            ("Store", Run(Action::Store)),
            ("Friends", Run(Action::Friends)),
            ("News", Run(Action::News)),
            ("Downloads", Run(Action::Downloads)),
            ("Settings", Go(View::Controls)),
            ("PC games", Go(View::Pc)),
            ("Power", Run(Action::Power)),
            ("Search", Go(View::Search)),
            ("Steam library", Run(Action::Library)),
            ("Controls", Go(View::Controls)),
            ("Close", Close),
        ]
        .into_iter()
        .enumerate()
        {
            let r = if i < 9 {
                Rect(2, 70 + i as i32 * 49, 48, 49)
            } else {
                Rect(430 + (i as i32 - 9) * 54, 564, 52, 42)
            };
            let Rect(x, y, w, h) = r;
            self.targets.push((r, cmd));
            let focus = self.hover == Some(r);
            let selected = cmd == Go(self.view);
            if i >= 9 || focus || selected {
                p.block(r, if focus { 0x376081 } else { 0x202938 })
            }
            if selected {
                p.block(Rect(x, y, 4, h), 0x47a9f7)
            }
            p.icon(
                x + w / 2,
                y + h / 2,
                i,
                if focus || selected { LIGHT } else { 0xa0a9b4 },
            );
            if focus {
                p.text(668, 592, 16, LIGHT, label)
            }
        }
        if self.confirm.is_some() {
            self.tile(p, Rect(72, 564, 124, 42), "Cancel", Cancel, false)
        }
        if !self.status.is_empty() {
            p.label(Rect(202, 564, 225, 42), 15, MINT, self.status)
        }
    }
    pub(super) fn steam_home(&mut self, p: &Pen) {
        self.rail(p);
        self.offset = self
            .offset
            .min(self.catalog.len().saturating_sub(1) / 5 * 5);
        let pc = Rect(832, 40, 172, 39);

        let first = self.catalog.get(self.offset).cloned();
        if let Some(g) = &first {
            for i in 0..110 {
                let a = 1. - i as f64 / 110.;
                unsafe {
                    cairo_set_source_rgba(p.0, 0.47, 0.245, 0.04, 0.85 * a);
                    cairo_rectangle(p.0, 52., (i * 3) as f64, 972., 3.);
                    cairo_fill(p.0)
                }
            }
            self.cover(p, Rect(78, 87, 392, 202), g, true);
            p.label(Rect(78, 290, 690, 24), 18, LIGHT, &g.title);
            p.color(0x94d766);
            p.circle(83, 325, 4);
            p.text(
                95,
                329,
                13,
                0xc7cbd1,
                &format!("LAST TWO WEEKS: {:.1} HRS", g.recent as f64 / 60.),
            );
            if g.pc {
                self.play_pc(p, Rect(842, 296, 166, 40), g.id)
            }
            for i in 1..5 {
                if let Some(game) = self.catalog.get(self.offset + i).cloned() {
                    self.cover(
                        p,
                        Rect(476 + (i as i32 - 1) * 137, 87, 132, 202),
                        &game,
                        true,
                    )
                }
            }
        } else {
            self.tile(
                p,
                Rect(82, 158, 278, 58),
                "Open Steam library",
                Run(Action::Library),
                true,
            )
        }
        p.text(78, 73, 18, LIGHT, "Recent Games");
        let n = self.catalog.iter().filter(|g| g.pc).count();
        self.tile(p, pc, &format!("PC games   {n}"), Go(View::Pc), false);
        unsafe {
            cairo_set_source_rgba(p.0, 0., 0., 0., 0.6);
            cairo_rectangle(p.0, 52., 0., 972., 36.);
            cairo_fill(p.0)
        }
        for (r, label, cmd) in [
            (Rect(60, 0, 88, 36), "←  Back", Back),
            (Rect(176, 0, 430, 36), "Search games…", Go(View::Search)),
        ] {
            self.targets.push((r, cmd));
            p.label(
                r,
                15,
                if self.hover == Some(r) { LIGHT } else { SUB },
                label,
            )
        }
        p.color(SUB);
        unsafe {
            cairo_new_path(p.0);
            cairo_arc(p.0, 154., 16., 5., 0., std::f64::consts::TAU);
            cairo_set_line_width(p.0, 2.);
            cairo_stroke(p.0)
        }
        p.line(154, 16, &[(4, 4), (10, 10)]);
        for (x, w, label, cmd) in [
            (386, 110, "WHAT’S NEW", Run(Action::News)),
            (505, 88, "FRIENDS", Run(Action::Friends)),
            (602, 150, "RECOMMENDED", Run(Action::Store)),
        ] {
            let r = Rect(x, 339, w, 30);
            self.targets.push((r, cmd));
            if x == 386 || self.hover == Some(r) {
                p.card(r, 0x343e49)
            }
            p.text(x + 11, 359, 12, LIGHT, label);
            if x == 386 {
                p.color(0x37adff);
                p.circle(484, 354, 4)
            }
        }
        for (x, cmd, arrow) in [(72, Turn(false), "‹"), (964, Turn(true), "›")] {
            let r = Rect(x, 333, 50, 45);
            let available = if x == 72 {
                self.offset > 0
            } else {
                self.offset + 5 < self.catalog.len()
            };
            if available {
                self.targets.push((r, cmd))
            }
            p.text(
                x + 10,
                364,
                32,
                if !available {
                    0x454953
                } else if self.hover == Some(r) {
                    LIGHT
                } else {
                    SUB
                },
                arrow,
            )
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut ids = std::collections::HashSet::new();
        let mut posts: Vec<_> = self
            .posts
            .iter()
            .filter(|v| ids.insert(v.id))
            .take(4)
            .cloned()
            .collect();
        for post in &self.posts {
            if posts.len() >= 4 {
                break;
            }
            if !posts.iter().any(|v| v.gid == post.gid) {
                posts.push(post.clone())
            }
        }
        for (i, post) in posts.iter().enumerate() {
            let x = 78 + i as i32 * 236;
            let age = match now.saturating_sub(post.time) / 86400 {
                _ if post.time == 0 => "News".into(),
                0 => "Today".into(),
                1 => "Yesterday".into(),
                n if n < 7 => format!("{n} days ago"),
                n if n < 14 => "1 week ago".into(),
                n => format!("{} weeks ago", n / 7),
            };
            p.text(x, 398, 14, SUB, &age);
            let r = Rect(x, 404, 228, 151);
            self.targets.push((r, Run(Action::Post(post.id, post.gid))));
            p.block(
                r,
                if self.hover == Some(r) {
                    0x354960
                } else {
                    0x191e26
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
                Rect(x, 404, 228, 116),
                &Game {
                    id: post.id,
                    title,
                    ..Default::default()
                },
                false,
            );
            p.label(Rect(x + 5, 523, 218, 30), 15, LIGHT, &post.title)
        }
        if posts.is_empty() {
            self.tile(
                p,
                Rect(78, 420, 246, 56),
                "Open Steam News",
                Run(Action::News),
                false,
            )
        }
    }
}
