//! Drawing: a thin layer over cairo with the few shapes every page is made of, and the colours.
use super::{C, Rect, fonts::Face};
use std::cell::Cell;
use std::ffi::{CString, c_char, c_void};

// SteamOS's exact sp.css tokens: greyn 1..12 surfaces, the text-light ramp, Steam blue.
pub const BG: u32 = 0x0e141b; // greyn-2, the page
pub const SURFACE2: u32 = 0x090e13; // the page's own body, darkened by the art backdrop
pub const TOPBAR: u32 = 0x04070a; // the bar's scrim over it
pub const PANEL: u32 = 0x171d25; // greyn-4, raised surface
pub const CARD: u32 = 0x1d1f23; // greyn-5, a row on the page
pub const RAISED: u32 = 0x23262e; // greyn-6, a control on a row
pub const CONTROL: u32 = 0x3d4450; // a menu or a button on a settings card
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
/// Samples a graph holds: 2 s apart, two minutes.
pub const GRAPH_POINTS: usize = 60;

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
    fn cairo_set_dash(c: C, dashes: *const f64, n: i32, offset: f64);
    fn cairo_set_line_join(c: C, join: i32);
    fn cairo_new_path(c: C);
    fn cairo_close_path(c: C);
    fn cairo_set_source_surface(c: C, s: C, x: f64, y: f64);
    fn cairo_paint(c: C);
    fn cairo_set_operator(c: C, op: i32);
    fn cairo_font_options_create() -> C;
    fn cairo_font_options_destroy(opts: C);
    fn cairo_font_options_set_antialias(opts: C, mode: i32);
    fn cairo_font_options_set_hint_metrics(opts: C, mode: i32);
    fn cairo_font_options_set_hint_style(opts: C, mode: i32);
    fn cairo_set_font_options(c: C, opts: C);
    fn cairo_set_font_face(c: C, face: C);
    fn cairo_select_font_face(c: C, name: *const c_char, slant: i32, weight: i32);
    fn cairo_set_font_size(c: C, size: f64);
    fn cairo_move_to(c: C, x: f64, y: f64);
    fn cairo_line_to(c: C, x: f64, y: f64);
    fn cairo_curve_to(c: C, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64);
    fn cairo_set_fill_rule(c: C, rule: i32);
    fn cairo_rotate(c: C, angle: f64);
    fn cairo_scale(c: C, sx: f64, sy: f64);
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
    font: Cell<(i32, Face)>, // the size and weight set in cairo, so they are only set when they change
}
impl Pen {
    pub fn new(c: C) -> Self {
        unsafe {
            cairo_set_line_cap(c, 1);
            cairo_set_line_join(c, 1);
            // The texture is sampled at fractional positions in each eye. Keep fractional
            // advances and use grayscale coverage (LCD subpixel order does not apply).
            let opts = cairo_font_options_create();
            cairo_font_options_set_antialias(opts, 2); // GRAY
            cairo_font_options_set_hint_metrics(opts, 1); // OFF
            cairo_font_options_set_hint_style(opts, 2); // SLIGHT
            cairo_set_font_options(c, opts);
            cairo_font_options_destroy(opts);
        }
        Self {
            c,
            font: Cell::new((0, Face::Regular)),
        }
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
        self.font.set((0, Face::Regular));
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
            let corners = [
                (x + w - r, y + r),
                (x + w - r, y + h - r),
                (x + r, y + h - r),
                (x + r, y + r),
            ];
            for (i, (a, b)) in corners.into_iter().enumerate() {
                cairo_arc(
                    self.c,
                    a as f64,
                    b as f64,
                    r as f64,
                    (i as f64 - 1.) * q,
                    i as f64 * q,
                );
            }
            cairo_close_path(self.c)
        }
    }
    pub fn round(&self, r: Rect, n: u32, radius: i32) {
        self.color(n);
        self.path(r, radius);
        unsafe { cairo_fill(self.c) }
    }
    /// Cuts the four corners of a window that was filled square: what is outside the arc becomes nothing.
    pub fn cut_corners(&self, Rect(x, y, w, h): Rect, radius: i32) {
        use std::f64::consts::{FRAC_PI_2 as Q, PI};
        let r = radius as f64;
        let (l, t, right, bottom) = (x as f64, y as f64, (x + w) as f64, (y + h) as f64);
        unsafe {
            cairo_set_operator(self.c, 0); // CLEAR
            for (cx, cy, ax, ay, from) in [
                (l, t, l + r, t + r, PI),
                (right, t, right - r, t + r, -Q),
                (right, bottom, right - r, bottom - r, 0.),
                (l, bottom, l + r, bottom - r, Q),
            ] {
                cairo_new_path(self.c);
                cairo_arc(self.c, ax, ay, r, from, from + Q);
                // back along the two straight edges, through the square corner
                cairo_line_to(self.c, cx, cy);
                cairo_close_path(self.c);
                cairo_fill(self.c);
            }
            cairo_set_operator(self.c, 2)
        }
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
        self.vshade(r, n, top, 0., radius);
    }
    pub fn vshade(&self, r: Rect, n: u32, top: f64, bottom: f64, radius: i32) {
        let (x, g, b) = rgb(n);
        unsafe {
            let p = cairo_pattern_create_linear(0., r.1 as f64, 0., (r.1 + r.3) as f64);
            cairo_pattern_add_color_stop_rgba(p, 0., x, g, b, top);
            cairo_pattern_add_color_stop_rgba(p, 1., x, g, b, bottom);
            cairo_set_source(self.c, p);
            self.path(r, radius);
            cairo_fill(self.c);
            cairo_pattern_destroy(p)
        }
    }
    pub fn outline(&self, Rect(x, y, w, h): Rect, n: u32, radius: i32, width: i32) {
        // between two filled shapes' edges: the stroke stays inside the rectangle grown by its width
        self.color(n);
        self.path(
            Rect(
                x - width + 1,
                y - width + 1,
                w + 2 * width - 2,
                h + 2 * width - 2,
            ),
            radius + width - 1,
        );
        unsafe {
            cairo_set_line_width(self.c, width as f64);
            cairo_stroke(self.c)
        }
    }
    /// Steam's dashed frame around an empty section: 2 px, dashes of 6, inside `r`.
    pub fn dashed(&self, Rect(x, y, w, h): Rect, n: u32, a: f64) {
        let (red, green, blue) = rgb(n);
        unsafe {
            cairo_set_source_rgba(self.c, red, green, blue, a);
            cairo_new_path(self.c);
            cairo_rectangle(
                self.c,
                x as f64 + 1.,
                y as f64 + 1.,
                w as f64 - 2.,
                h as f64 - 2.,
            );
            cairo_set_line_width(self.c, 2.);
            cairo_set_dash(self.c, [6., 4.].as_ptr(), 2, 0.);
            cairo_stroke(self.c);
            cairo_set_dash(self.c, std::ptr::null(), 0, 0.);
        }
    }
    /// A graph of `values` (oldest first, the newest at the right edge), 0 to `top` from the bottom up: three faint
    /// grid lines, the area under the line fading out, the line 2 px. Steam's performance overlay is the model.
    pub fn graph(&self, r: Rect, values: &[f32], top: f32, n: u32) {
        let (red, green, blue) = rgb(n);
        let (l, t, w, h) = (r.0 as f64, r.1 as f64, r.2 as f64, r.3 as f64);
        unsafe {
            cairo_set_source_rgba(self.c, 1., 1., 1., 0.07);
            cairo_set_line_width(self.c, 1.);
            for i in 0..=2 {
                let y = (t + h * i as f64 / 2.).round() + 0.5;
                cairo_new_path(self.c);
                cairo_move_to(self.c, l, y);
                cairo_line_to(self.c, l + w, y);
                cairo_stroke(self.c);
            }
        }
        if values.len() < 2 || top <= 0. {
            return;
        }
        let step = w / (GRAPH_POINTS - 1) as f64;
        let at = |i: usize| {
            let x = l + w - (values.len() - 1 - i) as f64 * step;
            (x, t + h - (values[i].clamp(0., top) / top) as f64 * h)
        };
        unsafe {
            cairo_save(self.c);
            cairo_new_path(self.c);
            cairo_rectangle(self.c, l, t, w, h + 2.);
            cairo_clip(self.c);
            let (x0, _) = at(0);
            cairo_new_path(self.c);
            cairo_move_to(self.c, x0, t + h);
            for i in 0..values.len() {
                let (x, y) = at(i);
                cairo_line_to(self.c, x, y);
            }
            cairo_line_to(self.c, l + w, t + h);
            cairo_close_path(self.c);
            let p = cairo_pattern_create_linear(0., t, 0., t + h);
            cairo_pattern_add_color_stop_rgba(p, 0., red, green, blue, 0.38);
            cairo_pattern_add_color_stop_rgba(p, 1., red, green, blue, 0.02);
            cairo_set_source(self.c, p);
            cairo_fill(self.c);
            cairo_pattern_destroy(p);
            cairo_new_path(self.c);
            for i in 0..values.len() {
                let (x, y) = at(i);
                if i == 0 {
                    cairo_move_to(self.c, x, y)
                } else {
                    cairo_line_to(self.c, x, y)
                }
            }
            cairo_set_source_rgb(self.c, red, green, blue);
            cairo_set_line_width(self.c, 2.);
            cairo_stroke(self.c);
            cairo_restore(self.c);
        }
    }
    pub fn circle(&self, x: i32, y: i32, r: i32, n: u32) {
        self.color(n);
        unsafe {
            cairo_new_path(self.c);
            cairo_arc(
                self.c,
                x as f64,
                y as f64,
                r as f64,
                0.,
                std::f64::consts::TAU,
            );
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
            let s = cairo_image_surface_create_for_data(
                pixels.as_ptr().cast_mut(),
                0,
                r.2,
                r.3,
                r.2 * 4,
            );
            cairo_set_source_surface(self.c, s, r.0 as f64, r.1 as f64);
            cairo_new_path(self.c);
            cairo_rectangle(self.c, r.0 as f64, r.1 as f64, r.2 as f64, r.3 as f64);
            cairo_fill(self.c);
            self.color(BG);
            cairo_surface_destroy(s)
        }
    }
    /// Home's soft-focus backdrop uses one ninth of a full-size decoded image.
    pub fn backdrop(&self, pixels: &[u8], r: Rect) {
        unsafe {
            cairo_save(self.c);
            cairo_translate(self.c, r.0 as f64, r.1 as f64);
            cairo_scale(self.c, 3., 3.);
            self.image(pixels, Rect(0, 0, r.2 / 3, r.3 / 3));
            cairo_restore(self.c);
        }
    }
    fn select(&self, size: i32, face: Face) {
        if self.font.replace((size, face)) == (size, face) {
            return;
        }
        unsafe {
            if let Some(handle) = face.handle() {
                cairo_set_font_face(self.c, handle);
            } else {
                // During client startup and on systems without Steam, use Holo's
                // named weights. Never approximate heavier strokes by drawing twice.
                let family = if face == Face::Medium {
                    c"Noto Sans Medium"
                } else {
                    c"Noto Sans"
                };
                cairo_select_font_face(
                    self.c,
                    family.as_ptr(),
                    i32::from(face == Face::Italic),
                    i32::from(face == Face::Bold),
                );
            }
            cairo_set_font_size(self.c, size as f64);
        }
    }
    fn face(&self, size: i32, bold: bool) {
        self.select(size, if bold { Face::Bold } else { Face::Regular });
    }
    /// Steam's label tracking (0.5 px on the tab labels, more on the small caps): each glyph is placed by hand,
    /// because cairo's toy API has no letter spacing.
    pub fn spaced(&self, r: Rect, size: i32, n: u32, tracking: f64, align: Align, s: &str) -> i32 {
        if s.is_empty() || r.2 <= 0 {
            return 0;
        }
        self.face(size, true);
        let gaps = (s.chars().count() as f64 - 1.).max(0.);
        let total = self.width(size, true, s) + (tracking * gaps).round() as i32;
        let mut x = f64::from(match align {
            Align::Left => r.0,
            Align::Center => r.0 + (r.2 - total) / 2,
            Align::Right => r.0 + r.2 - total,
        });
        self.color(n);
        let y = r.1 + r.3 / 2 + (size as f64 * 0.36) as i32;
        for ch in s.chars() {
            let Ok(one) = CString::new(ch.to_string()) else {
                continue;
            };
            unsafe {
                cairo_move_to(self.c, x, y as f64);
                cairo_show_text(self.c, one.as_ptr());
                let mut e = Extents::default();
                cairo_text_extents(self.c, one.as_ptr(), &mut e);
                x += e.x_advance + tracking;
            }
        }
        total
    }
    pub fn medium(&self, r: Rect, size: i32, n: u32, s: &str) {
        self.select(size, Face::Medium);
        self.line_text(r, size, n, Align::Left, s);
    }
    pub fn ital(&self, r: Rect, size: i32, n: u32, s: &str) -> i32 {
        self.select(size, Face::Italic);
        self.line_text(r, size, n, Align::Left, s)
    }
    pub fn width(&self, size: i32, bold: bool, s: &str) -> i32 {
        self.face(size, bold);
        self.advance(s)
    }
    fn advance(&self, s: &str) -> i32 {
        let Ok(s) = CString::new(s) else { return 0 };
        let mut e = Extents::default();
        unsafe { cairo_text_extents(self.c, s.as_ptr(), &mut e) };
        e.x_advance.ceil() as i32
    }
    fn fit(&self, s: &str, room: i32) -> (String, i32) {
        let w = self.advance(s);
        if w <= room {
            return (s.to_owned(), w);
        }
        // the longest start that fits with "…", by halves
        let chars: Vec<char> = s.chars().collect();
        let cut = |n: usize| chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
        let (mut lo, mut hi) = (0, chars.len());
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if self.advance(&cut(mid)) <= room {
                lo = mid
            } else {
                hi = mid - 1
            }
        }
        let out = cut(lo);
        let w = self.advance(&out);
        (out, w)
    }
    /// One line centred on the rectangle's height, shortened with "…" when it does not fit.
    pub fn put(&self, r: Rect, size: i32, n: u32, bold: bool, align: Align, s: &str) -> i32 {
        self.face(size, bold);
        self.line_text(r, size, n, align, s)
    }
    fn line_text(&self, r: Rect, size: i32, n: u32, align: Align, s: &str) -> i32 {
        if s.is_empty() || r.2 <= 0 {
            return 0;
        }
        let (text, w) = self.fit(s, r.2);
        if w > r.2 {
            return 0;
        }
        let x = match align {
            Align::Left => r.0,
            Align::Center => r.0 + (r.2 - w) / 2,
            Align::Right => r.0 + r.2 - w,
        };
        let Ok(text) = CString::new(text) else {
            return 0;
        };
        self.color(n);
        unsafe {
            cairo_move_to(
                self.c,
                x as f64,
                (r.1 + r.3 / 2) as f64 + size as f64 * 0.36,
            );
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
                let next = if row.is_empty() {
                    (*word).to_owned()
                } else {
                    format!("{row} {word}")
                };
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
    /// A thumbnail of a theater preset, with its width and arc shown at the same scale.
    pub fn screen_shape(&self, cx: i32, cy: i32, metres: f32, curve: f32, colour: u32) {
        let (x, y) = (cx as f64, cy as f64);
        let w = metres as f64 * 6.;
        let bend = curve as f64 * 14.;
        self.color(colour);
        self.path_ops(
            &[
                M(x - w, y - 9.),
                B(
                    x - w / 3.,
                    y - 9. + bend,
                    x + w / 3.,
                    y - 9. + bend,
                    x + w,
                    y - 9.,
                ),
                L(x + w, y + 7.),
                B(
                    x + w / 3.,
                    y + 7. + bend,
                    x - w / 3.,
                    y + 7. + bend,
                    x - w,
                    y + 7.,
                ),
                Z,
            ],
            false,
        );
    }
    fn path_ops(&self, ops: &[Op], even_odd: bool) {
        unsafe {
            cairo_new_path(self.c);
            for op in ops {
                match *op {
                    Op::M(a, b) => cairo_move_to(self.c, a, b),
                    Op::L(a, b) => cairo_line_to(self.c, a, b),
                    Op::B(a, b, c, d, e, f) => cairo_curve_to(self.c, a, b, c, d, e, f),
                    Op::Z => cairo_close_path(self.c),
                }
            }
            cairo_set_fill_rule(self.c, i32::from(even_odd));
            cairo_fill(self.c);
        }
    }
    fn glyph(&self, x: i32, y: i32, size: i32, icon: Icon, glyph: &super::icons::Glyph) {
        let (w, h) = glyph.size;
        let turns = match icon {
            Icon::Prev | Icon::Dots => 1,
            Icon::Next => -1,
            _ => 0,
        };
        let scale = size as f64 * if w == 36. { 1.16 } else { 1. } / w.max(h);
        unsafe {
            cairo_save(self.c);
            cairo_translate(self.c, x as f64, y as f64);
            if turns != 0 {
                cairo_rotate(self.c, turns as f64 * std::f64::consts::FRAC_PI_2);
            }
            cairo_scale(self.c, scale, scale);
            cairo_translate(self.c, -w / 2., -h / 2.);
            cairo_rectangle(self.c, 0., 0., w, h);
            cairo_clip(self.c);
            for (even_odd, ops) in &glyph.paths {
                self.path_ops(ops, *even_odd);
            }
            cairo_restore(self.c);
        }
    }
    /// An icon in Steam's 20 px box centred on (x, y); `cut` is the colour behind it.
    pub fn icon(&self, x: i32, y: i32, icon: Icon, n: u32, cut: u32) {
        self.icon_sized(x, y, 20, icon, n, cut)
    }
    /// The same icon in a box `size` px square (Steam's top bar draws Back in 24 px, its search glyph in 18).
    pub fn icon_sized(&self, x: i32, y: i32, size: i32, icon: Icon, n: u32, cut: u32) {
        self.color(n);
        if let Some(glyph) = super::icons::get(icon) {
            if icon == Icon::Project
                && let Some(caret) = super::icons::get(Icon::Prev)
            {
                self.glyph(x, y - 2, size + 2, icon, glyph);
                unsafe {
                    cairo_save(self.c);
                    cairo_translate(self.c, x as f64, (y + 7) as f64);
                    cairo_rotate(self.c, std::f64::consts::PI);
                    self.glyph(0, 0, 14, icon, caret);
                    cairo_restore(self.c);
                }
                return;
            }
            return self.glyph(x, y, size, icon, glyph);
        }
        if let Some(ops) = material(icon) {
            let radius = f64::from(size) * 0.6;
            unsafe {
                cairo_save(self.c);
                cairo_translate(self.c, x as f64 - radius, y as f64 - radius);
                cairo_scale(self.c, radius / 12., radius / 12.);
                self.path_ops(ops, false);
                cairo_restore(self.c);
            }
            return;
        }
        let (fx, fy) = (x as f64, y as f64);
        match icon {
            Icon::Steam => {
                self.circle(x, y, 10, n);
                self.circle(x + 3, y - 3, 5, cut);
                self.circle(x + 3, y - 3, 3, n);
                self.color(cut);
                unsafe {
                    cairo_new_path(self.c);
                    cairo_set_line_width(self.c, 3.);
                    cairo_move_to(self.c, fx - 5., fy + 5.);
                    cairo_line_to(self.c, fx + 0.5, fy - 0.5);
                    cairo_stroke(self.c)
                }
                self.circle(x - 5, y + 5, 3, cut);
                self.circle(x - 5, y + 5, 1, n);
            }
            _ => unreachable!("missing icon"),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Home,
    Library,
    Store,
    Friends,
    Media,
    Downloads,
    Settings,
    Screen,
    Power,
    Menu,
    Filter,
    Sound,
    Steam,
    Bell,
    Wifi,
    Search,
    Close,
    Back,
    Prev,
    Next,
    Plus,
    Minus,
    Refresh,
    Sort,
    Play,
    Headset,
    Bluetooth,
    Chart,
    News,
    Down,
    Sun,
    Pointer,
    Help,
    Globe,
    Card,
    Hidden,
    Pencil,
    Leave,
    Pad,
    Cart,
    Keyboard,
    Share,
    Dots,
    Person,
    Project,
    Recenter,
    LeftHand,
    RightHand,
    Cloud,
    Mic,
    Rss,
    Drive,
    Access,
    Alert,
    Overlay,
    Family,
    Remote,
    Rec,
    Bolt,
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    M(f64, f64),
    L(f64, f64),
    B(f64, f64, f64, f64, f64, f64),
    Z,
}
use Op::*;
include!("material_icons.rs");
/// All navigation icons come from the open pack generated by tools/gen_icons.py.
fn material(icon: Icon) -> Option<&'static [Op]> {
    Some(match icon {
        Icon::Home => M_HOME,
        Icon::Library => M_LIBRARY,
        Icon::Store => M_STORE,
        Icon::Friends => M_FRIENDS,
        Icon::Media => M_MEDIA,
        Icon::Downloads => M_DOWNLOADS,
        Icon::Settings => M_SETTINGS,
        Icon::Power => M_POWER,
        Icon::Menu | Icon::Filter => M_MENU,
        Icon::Sound => M_SOUND,
        Icon::Bell => M_BELL,
        Icon::Wifi => M_WIFI,
        Icon::Search => M_SEARCH,
        Icon::Close => M_CLOSE,
        Icon::Back => M_BACK,
        Icon::Prev => M_PREV,
        Icon::Next => M_NEXT,
        Icon::Plus => M_PLUS,
        Icon::Minus => M_MINUS,
        Icon::Refresh => M_REFRESH,
        Icon::Sort => M_SORT,
        Icon::Play => M_PLAY,
        Icon::Headset => M_HEADSET,
        Icon::Bluetooth => M_BLUETOOTH,
        Icon::Chart => M_CHART,
        Icon::News => M_NEWS,
        Icon::Down => M_DOWN,
        Icon::Sun => M_SUN,
        Icon::Pointer => M_POINTER,
        Icon::Help => M_HELP,
        Icon::Globe => M_GLOBE,
        Icon::Card => M_CARD,
        Icon::Hidden => M_HIDDEN,
        Icon::Pencil => M_PENCIL,
        Icon::Leave => M_LEAVE,
        Icon::Pad => M_PAD,
        Icon::Cart => M_CART,
        Icon::Keyboard => M_KEYBOARD,
        Icon::Share => M_SHARE,
        Icon::LeftHand | Icon::RightHand => M_PAD,
        Icon::Recenter => M_PERSON,
        Icon::Dots => M_DOTS,
        Icon::Cloud => M_CLOUD,
        Icon::Mic => M_MIC,
        Icon::Rss => M_RSS,
        Icon::Drive => M_DRIVE,
        Icon::Access => M_ACCESS,
        Icon::Alert => M_ALERT,
        Icon::Overlay => M_OVERLAY,
        Icon::Family => M_FAMILY,
        Icon::Remote => M_REMOTE,
        Icon::Rec => M_REC,
        Icon::Bolt => M_BOLT,
        Icon::Screen => M_SCREEN,
        Icon::Person => M_PERSON,
        Icon::Project => M_CAST,
        Icon::Steam => return None,
    })
}

#[test]
fn colours_mix() {
    assert_eq!(mix(0x000000, 0xffffff, 0.), 0);
    assert_eq!(mix(0x000000, 0xffffff, 1.), 0xffffff);
    assert_eq!(mix(0x102030, 0x304050, 0.5), 0x203040);
}
