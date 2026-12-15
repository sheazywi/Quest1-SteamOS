//! Drawing: a thin layer over cairo with the few shapes every page is made of, and the colours.
use super::{C, Rect};
use std::cell::Cell;
use std::ffi::{CString, c_char, c_void};

// SteamOS's exact sp.css tokens: greyn 1..12 surfaces, the text-light ramp, Steam blue.
pub const BG: u32 = 0x0e141b; // greyn-2, the page
pub const SURFACE2: u32 = 0x090e13; // the page's own body, darkened by the art backdrop
pub const TOPBAR: u32 = 0x04070a; // the bar's scrim over it
pub const PANEL: u32 = 0x171d25; // greyn-4, raised surface
pub const CARD: u32 = 0x1d1f23; // greyn-5, a row on the page
pub const RAISED: u32 = 0x23262e; // greyn-6, a control on a row
pub const PILL_ON: u32 = 0x303439; // the pill of the tab a page is on
pub const BORDER: u32 = 0x23262e; // greyn-6
pub const FOCUS: u32 = 0xf1f2f3; // text-light-title, and the fill of a focused control
pub const INK: u32 = 0x0e141b; // text on a focused (white) control
pub const LIGHT: u32 = 0xf1f2f3; // text-light-title
pub const BODY: u32 = 0xdcdee0; // the label of a tab not chosen
pub const SUB: u32 = 0xacb2b8; // text-light-body
pub const MUTED: u32 = 0x8b929a; // greyn-11, the rail's glyphs and the Back label
pub const DIM: u32 = 0x636b74; // text-light-note
pub const BLUE: u32 = 0x1a9fff;
pub const GREEN: u32 = 0x59bf40;
pub const PLAY: u32 = 0x4c9a2a;
pub const RED: u32 = 0xd94b45;

#[repr(C)]
#[derive(Default)]
struct Extents {
    x_bearing: f64,
    y_bearing: f64,
    width: f64,
    height: f64,
    x_advance: f64,
    y_advance: f64,
}
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_image_surface_create_for_data(p: *mut u8, f: i32, w: i32, h: i32, stride: i32) -> C;
    fn cairo_surface_destroy(s: C);
    fn cairo_set_source_rgb(c: C, r: f64, g: f64, b: f64);
    fn cairo_set_source_rgba(c: C, r: f64, g: f64, b: f64, a: f64);
    fn cairo_set_source(c: C, pattern: *mut c_void);
    fn cairo_pattern_create_linear(x0: f64, y0: f64, x1: f64, y1: f64) -> *mut c_void;
    fn cairo_pattern_add_color_stop_rgba(p: *mut c_void, at: f64, r: f64, g: f64, b: f64, a: f64);
    fn cairo_pattern_destroy(p: *mut c_void);
    fn cairo_rectangle(c: C, x: f64, y: f64, w: f64, h: f64);
    fn cairo_translate(c: C, x: f64, y: f64);
    fn cairo_save(c: C);
    fn cairo_restore(c: C);
    fn cairo_clip(c: C);
    fn cairo_arc(c: C, x: f64, y: f64, r: f64, a: f64, b: f64);
    fn cairo_fill(c: C);
    fn cairo_stroke(c: C);
    fn cairo_set_line_width(c: C, w: f64);
    fn cairo_set_line_cap(c: C, cap: i32);
    fn cairo_set_line_join(c: C, join: i32);
    fn cairo_new_path(c: C);
    fn cairo_close_path(c: C);
    fn cairo_set_source_surface(c: C, s: C, x: f64, y: f64);
    fn cairo_paint(c: C);
    fn cairo_set_operator(c: C, op: i32);
    fn cairo_select_font_face(c: C, name: *const c_char, slant: i32, weight: i32);
    fn cairo_set_font_size(c: C, size: f64);
    fn cairo_move_to(c: C, x: f64, y: f64);
    fn cairo_line_to(c: C, x: f64, y: f64);
    fn cairo_show_text(c: C, s: *const c_char);
    fn cairo_text_extents(c: C, s: *const c_char, e: *mut Extents);
}

fn rgb(n: u32) -> (f64, f64, f64) {
    let v = |shift: u32| ((n >> shift) & 255) as f64 / 255.;
    (v(16), v(8), v(0))
}
/// `a` moved toward `b` by `t`.
pub fn mix(a: u32, b: u32, t: f64) -> u32 {
    let one = |shift: u32| {
        let (a, b) = ((a >> shift & 255) as f64, (b >> shift & 255) as f64);
        ((a + (b - a) * t).round() as u32) << shift
    };
    one(16) | one(8) | one(0)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Pen {
    c: C,
    font: Cell<(i32, bool)>, // the size and weight set in cairo, so they are only set when they change
}
impl Pen {
    pub fn new(c: C) -> Self {
        unsafe {
            cairo_set_line_cap(c, 1);
            cairo_set_line_join(c, 1);
        }
        Self { c, font: Cell::new((0, false)) }
    }
    pub fn clear(&self) {
        unsafe {
            cairo_set_operator(self.c, 0);
            cairo_paint(self.c);
            cairo_set_operator(self.c, 2)
        }
    }
    pub fn clip(&self, r: Rect, f: impl FnOnce()) {
        unsafe {
            cairo_save(self.c);
            cairo_rectangle(self.c, r.0 as f64, r.1 as f64, r.2 as f64, r.3 as f64);
            cairo_clip(self.c);
            cairo_new_path(self.c);
        }
        f();
        unsafe { cairo_restore(self.c) }
        self.font.set((0, false));
    }
    fn color(&self, n: u32) {
        let (r, g, b) = rgb(n);
        unsafe { cairo_set_source_rgb(self.c, r, g, b) }
    }
    fn path(&self, Rect(x, y, w, h): Rect, radius: i32) {
        let r = radius.min(w / 2).min(h / 2).max(0);
        let q = std::f64::consts::FRAC_PI_2;
        unsafe {
            cairo_new_path(self.c);
            if r == 0 {
                cairo_rectangle(self.c, x as f64, y as f64, w as f64, h as f64);
                return;
            }
            let corners = [(x + w - r, y + r), (x + w - r, y + h - r), (x + r, y + h - r), (x + r, y + r)];
            for (i, (a, b)) in corners.into_iter().enumerate() {
                cairo_arc(self.c, a as f64, b as f64, r as f64, (i as f64 - 1.) * q, i as f64 * q);
            }
            cairo_close_path(self.c)
        }
    }
    pub fn round(&self, r: Rect, n: u32, radius: i32) {
        self.color(n);
        self.path(r, radius);
        unsafe { cairo_fill(self.c) }
    }
    pub fn block(&self, r: Rect, n: u32) {
        self.round(r, n, 0)
    }
    /// A fill you see through: `a` from 0 to 1.
    pub fn shade(&self, r: Rect, n: u32, a: f64, radius: i32) {
        let (x, g, b) = rgb(n);
        unsafe { cairo_set_source_rgba(self.c, x, g, b, a) }
        self.path(r, radius);
        unsafe { cairo_fill(self.c) }
    }
    /// Horizontal linear gradient from `left` to `right`.
    pub fn hgrad(&self, r: Rect, left: u32, right: u32, radius: i32) {
        let (r0, g0, b0) = rgb(left);
        let (r1, g1, b1) = rgb(right);
        unsafe {
            let p = cairo_pattern_create_linear(r.0 as f64, 0., (r.0 + r.2) as f64, 0.);
            cairo_pattern_add_color_stop_rgba(p, 0., r0, g0, b0, 1.);
            cairo_pattern_add_color_stop_rgba(p, 1., r1, g1, b1, 1.);
            cairo_set_source(self.c, p);
            self.path(r, radius);
            cairo_fill(self.c);
            cairo_pattern_destroy(p)
        }
    }
    /// `n` at the top, fading to nothing at the bottom.
    pub fn fade(&self, r: Rect, n: u32, top: f64, radius: i32) {
        let (x, g, b) = rgb(n);
        unsafe {
            let p = cairo_pattern_create_linear(0., r.1 as f64, 0., (r.1 + r.3) as f64);
            cairo_pattern_add_color_stop_rgba(p, 0., x, g, b, top);
            cairo_pattern_add_color_stop_rgba(p, 1., x, g, b, 0.);
            cairo_set_source(self.c, p);
            self.path(r, radius);
            cairo_fill(self.c);
            cairo_pattern_destroy(p)
        }
    }
    pub fn outline(&self, Rect(x, y, w, h): Rect, n: u32, radius: i32, width: i32) {
        // between two filled shapes' edges: the stroke stays inside the rectangle grown by its width
        self.color(n);
        self.path(Rect(x - width + 1, y - width + 1, w + 2 * width - 2, h + 2 * width - 2), radius + width - 1);
        unsafe {
            cairo_set_line_width(self.c, width as f64);
            cairo_stroke(self.c)
        }
    }
    pub fn circle(&self, x: i32, y: i32, r: i32, n: u32) {
        self.color(n);
        unsafe {
            cairo_new_path(self.c);
            cairo_arc(self.c, x as f64, y as f64, r as f64, 0., std::f64::consts::TAU);
            cairo_fill(self.c)
        }
    }
    /// A picture the size of `r`, corners already cut (art.rs).
    pub fn image(&self, pixels: &[u8], r: Rect) {
        if pixels.len() != (r.2 * r.3 * 4) as usize {
            return;
        }
        unsafe {
            // cairo only reads a source surface
            let s = cairo_image_surface_create_for_data(pixels.as_ptr().cast_mut(), 0, r.2, r.3, r.2 * 4);
            cairo_set_source_surface(self.c, s, r.0 as f64, r.1 as f64);
            cairo_new_path(self.c);
            cairo_rectangle(self.c, r.0 as f64, r.1 as f64, r.2 as f64, r.3 as f64);
            cairo_fill(self.c);
            self.color(BG);
            cairo_surface_destroy(s)
        }
    }
    fn face(&self, size: i32, bold: bool) {
        if self.font.replace((size, bold)) != (size, bold) {
            unsafe {
                cairo_select_font_face(self.c, c"sans".as_ptr(), 0, i32::from(bold));
                cairo_set_font_size(self.c, size as f64);
            }
        }
    }
    /// The same face, italic: Steam's search field asks in italics.
    fn face_italic(&self, size: i32) {
        if self.font.replace((-size, false)) != (-size, false) {
            unsafe {
                cairo_select_font_face(self.c, c"sans".as_ptr(), 2, 0);
                cairo_set_font_size(self.c, size as f64);
            }
        }
    }
    /// Steam's label tracking (0.5 px on the tab labels, more on the small caps): each glyph is placed by hand,
    /// because cairo's toy API has no letter spacing.
    pub fn spaced(&self, r: Rect, size: i32, n: u32, tracking: i32, align: Align, s: &str) -> i32 {
        if s.is_empty() || r.2 <= 0 {
            return 0;
        }
        self.face(size, true);
        let total = self.width(size, true, s) + tracking * (s.chars().count() as i32 - 1).max(0);
        let mut x = match align {
            Align::Left => r.0,
            Align::Center => r.0 + (r.2 - total) / 2,
            Align::Right => r.0 + r.2 - total,
        };
        self.color(n);
        let y = r.1 + r.3 / 2 + (size as f64 * 0.36) as i32;
        for ch in s.chars() {
            let Ok(one) = CString::new(ch.to_string()) else { continue };
            unsafe {
                cairo_move_to(self.c, x as f64, y as f64);
                cairo_show_text(self.c, one.as_ptr());
                let mut e = Extents::default();
                cairo_text_extents(self.c, one.as_ptr(), &mut e);
                x += e.x_advance.ceil() as i32 + tracking;
            }
        }
        total
    }
    /// An italic line, for a placeholder.
    pub fn ital(&self, r: Rect, size: i32, n: u32, s: &str) -> i32 {
        if s.is_empty() || r.2 <= 0 {
            return 0;
        }
        self.face_italic(size);
        let w = self.width(size, false, s);
        self.color(n);
        let Ok(text) = CString::new(s) else { return 0 };
        unsafe {
            cairo_move_to(self.c, r.0 as f64, (r.1 + r.3 / 2) as f64 + size as f64 * 0.36);
            cairo_show_text(self.c, text.as_ptr());
        }
        w
    }
    pub fn width(&self, size: i32, bold: bool, s: &str) -> i32 {
        let Ok(s) = CString::new(s) else { return 0 };
        self.face(size, bold);
        let mut e = Extents::default();
        unsafe { cairo_text_extents(self.c, s.as_ptr(), &mut e) };
        e.x_advance.ceil() as i32
    }
    fn fit(&self, size: i32, bold: bool, s: &str, room: i32) -> (String, i32) {
        let w = self.width(size, bold, s);
        if w <= room {
            return (s.to_owned(), w);
        }
        // the longest start that fits with "…", by halves
        let chars: Vec<char> = s.chars().collect();
        let cut = |n: usize| chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
        let (mut lo, mut hi) = (0, chars.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if self.width(size, bold, &cut(mid)) <= room { lo = mid } else { hi = mid - 1 }
        }
        let out = cut(lo);
        let w = self.width(size, bold, &out);
        (out, w)
    }
    /// One line centred on the rectangle's height, shortened with "…" when it does not fit.
    pub fn put(&self, r: Rect, size: i32, n: u32, bold: bool, align: Align, s: &str) -> i32 {
        if s.is_empty() || r.2 <= 0 {
            return 0;
        }
        let (text, w) = self.fit(size, bold, s, r.2);
        let x = match align {
            Align::Left => r.0,
            Align::Center => r.0 + (r.2 - w) / 2,
            Align::Right => r.0 + r.2 - w,
        };
        let Ok(text) = CString::new(text) else { return 0 };
        self.color(n);
        unsafe {
            cairo_move_to(self.c, x as f64, (r.1 + r.3 / 2) as f64 + size as f64 * 0.36);
            cairo_show_text(self.c, text.as_ptr())
        }
        w
    }
    pub fn label(&self, r: Rect, size: i32, n: u32, s: &str) -> i32 {
        self.put(r, size, n, false, Align::Left, s)
    }
    pub fn title(&self, r: Rect, size: i32, n: u32, s: &str) -> i32 {
        self.put(r, size, n, true, Align::Left, s)
    }
    /// Words wrapped to the width, up to `lines` lines; the height used.
    pub fn wrap(&self, r: Rect, size: i32, n: u32, pitch: i32, lines: i32, s: &str) -> i32 {
        let mut row = String::new();
        let mut y = r.1;
        let mut words = s.split_whitespace().peekable();
        for line in 0..lines {
            row.clear();
            while let Some(word) = words.peek() {
                let next = if row.is_empty() { (*word).to_owned() } else { format!("{row} {word}") };
                if !row.is_empty() && self.width(size, false, &next) > r.2 {
                    break;
                }
                row = next;
                words.next();
            }
            if line + 1 == lines && words.peek().is_some() {
                row.push(' ');
                row.extend(words.by_ref().take(4));
                row.push_str(&" ".repeat(0));
                row.push('…');
            }
            if row.is_empty() {
                break;
            }
            self.label(Rect(r.0, y, r.2, pitch), size, n, &row);
            y += pitch;
        }
        y - r.1
    }
    pub fn translate(&self, x: i32, y: i32) {
        unsafe { cairo_translate(self.c, x as f64, y as f64) }
    }
    pub fn scrollbar(&self, track: Rect, scroll: f32, max: f32) {
        if max <= 1.0 {
            return;
        }
        let vertical = track.3 > track.2;
        let len = if vertical { track.3 } else { track.2 } as f32;
        let thumb = (len / (len + max) * len).clamp(36.0, len);
        let at = (scroll / max * (len - thumb)).round() as i32;
        let (size, rad) = (thumb.round() as i32, track.2.min(track.3) / 2);
        self.round(
            if vertical {
                Rect(track.0, track.1 + at, track.2, size)
            } else {
                Rect(track.0 + at, track.1, size, track.3)
            },
            0x4a5665,
            rad,
        );
    }
    fn line(&self, x: i32, y: i32, pts: &[(i32, i32)]) {
        unsafe {
            cairo_new_path(self.c);
            cairo_set_line_width(self.c, 2.);
            for (i, (a, b)) in pts.iter().enumerate() {
                let (a, b) = ((x + a) as f64, (y + b) as f64);
                if i == 0 { cairo_move_to(self.c, a, b) } else { cairo_line_to(self.c, a, b) }
            }
            cairo_stroke(self.c)
        }
    }
    fn arc(&self, x: f64, y: f64, r: f64, a: f64, b: f64) {
        unsafe {
            cairo_new_path(self.c);
            cairo_set_line_width(self.c, 2.);
            cairo_arc(self.c, x, y, r, a, b);
            cairo_stroke(self.c)
        }
    }
    /// An icon about 20 px wide centred on (x, y); `cut` is the colour behind it.
    pub fn icon(&self, x: i32, y: i32, icon: Icon, n: u32, cut: u32) {
        self.color(n);
        let (fx, fy) = (x as f64, y as f64);
        let path = |pts: &[(i32, i32)]| self.line(x, y, pts);
        let tau = std::f64::consts::TAU;
        match icon {
            Icon::Home => {
                path(&[(-9, 0), (0, -8), (9, 0)]);
                path(&[(-6, -1), (-6, 8), (6, 8), (6, -1)]);
                path(&[(0, 8), (0, 3)]);
            }
            Icon::Library => {
                for a in [-8, 1] {
                    for b in [-8, 1] {
                        self.round(Rect(x + a, y + b, 7, 7), n, 2);
                    }
                }
            }
            Icon::Store => {
                // SteamOS price-tag icon
                path(&[(-7, -7), (0, -7), (8, 1), (1, 8), (-7, 0), (-7, -7)]);
                self.circle(x - 3, y - 3, 2, n);
            }
            Icon::Friends => {
                self.circle(x - 4, y - 4, 4, n);
                self.arc(fx - 4., fy + 9., 7., std::f64::consts::PI, tau);
                self.circle(x + 6, y - 3, 3, n);
                self.arc(fx + 5., fy + 8., 5., -1.4, 0.);
            }
            Icon::Media => {
                path(&[(-9, -7), (9, -7), (9, 7), (-9, 7), (-9, -7)]);
                path(&[(-6, 4), (-2, -1), (1, 2), (4, -2), (7, 2)]);
            }
            Icon::Downloads => {
                path(&[(0, -8), (0, 3)]);
                path(&[(-5, -2), (0, 3), (5, -2)]);
                path(&[(-8, 4), (-8, 8), (8, 8), (8, 4)]);
            }
            Icon::Settings => {
                for i in 0..8 {
                    let a = i as f64 / 8. * tau;
                    let at = |r: f64| ((a.cos() * r).round() as i32, (a.sin() * r).round() as i32);
                    path(&[at(6.), at(9.)]);
                }
                self.circle(x, y, 7, n);
                self.circle(x, y, 3, cut);
            }
            Icon::Screen => {
                path(&[(-10, -7), (10, -7), (10, 5), (-10, 5), (-10, -7)]);
                path(&[(-5, 9), (5, 9)]);
                path(&[(0, 5), (0, 9)]);
            }
            Icon::Power => {
                self.arc(fx, fy + 1., 8., -0.9, 4.04);
                path(&[(0, -9), (0, 0)]);
            }
            Icon::Menu => {
                for dy in [-6, 0, 6] {
                    path(&[(-8, dy), (8, dy)]);
                }
            }
            Icon::Sound => {
                path(&[(-8, -3), (-4, -3), (1, -7), (1, 7), (-4, 3), (-8, 3), (-8, -3)]);
                self.arc(fx + 1., fy, 5., -0.8, 0.8);
                self.arc(fx + 1., fy, 9., -0.8, 0.8);
            }
            Icon::Steam => {
                self.arc(fx + 3., fy - 3., 6., 0., tau);
                self.circle(x + 3, y - 3, 2, n);
                self.arc(fx - 5., fy + 5., 3., 0., tau);
                path(&[(-3, 3), (-1, 1)]);
            }
            Icon::Bell => {
                path(&[(-8, 5), (-6, 2), (-6, -2)]);
                path(&[(8, 5), (6, 2), (6, -2)]);
                path(&[(-8, 5), (8, 5)]);
                self.arc(fx, fy - 2., 6., std::f64::consts::PI, tau);
                self.circle(x, y + 8, 2, n);
            }
            Icon::Wifi => {
                self.circle(x, y + 6, 2, n);
                self.arc(fx, fy + 6., 6., -2.35, -0.79);
                self.arc(fx, fy + 6., 11., -2.35, -0.79);
            }
            Icon::Search => {
                self.arc(fx - 1., fy - 1., 6., 0., tau);
                path(&[(3, 3), (8, 8)]);
            }
            Icon::Close => {
                path(&[(-5, -5), (5, 5)]);
                path(&[(-5, 5), (5, -5)]);
            }
            Icon::Back => {
                // SteamOS ← arrow with horizontal stem
                path(&[(2, -6), (-4, 0), (2, 6)]);
                path(&[(-3, 0), (7, 0)]);
            }
            Icon::Prev => path(&[(3, -6), (-3, 0), (3, 6)]),
            Icon::Next => path(&[(-3, -6), (3, 0), (-3, 6)]),
            Icon::Down => path(&[(-6, -3), (0, 3), (6, -3)]),
            Icon::Sun => {
                for i in 0..8 {
                    let a = i as f64 / 8. * tau;
                    let at = |r: f64| ((a.cos() * r).round() as i32, (a.sin() * r).round() as i32);
                    path(&[at(7.), at(9.5)]);
                }
                self.circle(x, y, 4, n);
            }
            Icon::Pointer => {
                path(&[(-8, 8), (1, -1)]);
                self.arc(fx + 4., fy - 4., 4., 0., tau);
            }
            Icon::Help => {
                // A question mark in a ring, as the rail's empty avatar cell shows it.
                self.arc(fx, fy, 8., 0., tau);
                path(&[(-3, -3), (0, -5), (3, -3), (1, 0), (0, 0), (0, 3)]);
                self.circle(x, y + 6, 1, n);
            }
            Icon::Plus => {
                path(&[(-6, 0), (6, 0)]);
                path(&[(0, -6), (0, 6)]);
            }
            Icon::Minus => path(&[(-6, 0), (6, 0)]),
            Icon::Refresh => {
                self.arc(fx, fy, 7., -0.6, 4.6);
                path(&[(7, -8), (6, -3), (1, -4)]);
            }
            Icon::Sort => {
                path(&[(-8, -5), (8, -5)]);
                path(&[(-8, 0), (4, 0)]);
                path(&[(-8, 5), (0, 5)]);
            }
            Icon::Play => unsafe {
                cairo_new_path(self.c);
                for (i, (a, b)) in [(-4, -7), (7, 0), (-4, 7)].into_iter().enumerate() {
                    let (a, b) = (fx + a as f64, fy + b as f64);
                    if i == 0 { cairo_move_to(self.c, a, b) } else { cairo_line_to(self.c, a, b) }
                }
                cairo_close_path(self.c);
                cairo_fill(self.c)
            },
            Icon::Headset => {
                path(&[(-9, -5), (9, -5), (9, 5), (3, 5), (0, 2), (-3, 5), (-9, 5), (-9, -5)]);
            }
            Icon::Bluetooth => path(&[(-5, -4), (5, 4), (0, 9), (0, -9), (5, -4), (-5, 4)]),
            Icon::Chart => {
                path(&[(-7, 7), (-7, 1)]);
                path(&[(0, 7), (0, -7)]);
                path(&[(7, 7), (7, -2)]);
            }
            Icon::News => {
                path(&[(-8, -8), (8, -8), (8, 8), (-8, 8), (-8, -8)]);
                path(&[(-4, -3), (4, -3)]);
                path(&[(-4, 1), (4, 1)]);
                path(&[(-4, 5), (1, 5)]);
            }
        }
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Home, Library, Store, Friends, Media, Downloads, Settings, Screen, Power, Menu, Sound, Steam, Bell, Wifi, Search,
    Close, Back, Prev, Next, Plus, Minus, Refresh, Sort, Play, Headset, Bluetooth, Chart, News,
    Down, Sun, Pointer, Help,
}

#[test]
fn colours_mix() {
    assert_eq!(mix(0x000000, 0xffffff, 0.), 0);
    assert_eq!(mix(0x000000, 0xffffff, 1.), 0xffffff);
    assert_eq!(mix(0x102030, 0x304050, 0.5), 0x203040);
}
