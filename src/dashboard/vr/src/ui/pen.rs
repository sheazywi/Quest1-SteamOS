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
    fn cairo_select_font_face(c: C, name: *const c_char, slant: i32, weight: i32);
    fn cairo_set_font_size(c: C, size: f64);
    fn cairo_move_to(c: C, x: f64, y: f64);
    fn cairo_line_to(c: C, x: f64, y: f64);
    fn cairo_curve_to(c: C, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64);
    fn cairo_scale(c: C, sx: f64, sy: f64);
    fn cairo_rotate(c: C, a: f64);
    fn cairo_set_fill_rule(c: C, rule: i32);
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
    /// Steam's dashed frame around an empty section: 2 px, dashes of 6, inside `r`.
    pub fn dashed(&self, Rect(x, y, w, h): Rect, n: u32, a: f64) {
        let (red, green, blue) = rgb(n);
        unsafe {
            cairo_set_source_rgba(self.c, red, green, blue, a);
            cairo_new_path(self.c);
            cairo_rectangle(self.c, x as f64 + 1., y as f64 + 1., w as f64 - 2., h as f64 - 2.);
            cairo_set_line_width(self.c, 2.);
            cairo_set_dash(self.c, [6., 4.].as_ptr(), 2, 0.);
            cairo_stroke(self.c);
            cairo_set_dash(self.c, std::ptr::null(), 0, 0.);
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
    // Steam's sheet asks for "Motiva Sans", Twemoji, "Noto Sans", Helvetica, sans-serif. Motiva Sans is Valve's and
    // not on the headset; fontconfig falls through the next name in that stack (Noto Sans when installed, the
    // system sans otherwise), as the web page does.
    fn face(&self, size: i32, bold: bool) {
        if self.font.replace((size, bold)) != (size, bold) {
            unsafe {
                cairo_select_font_face(self.c, c"Noto Sans".as_ptr(), 0, i32::from(bold));
                cairo_set_font_size(self.c, size as f64);
            }
        }
    }
    /// The same face, italic: Steam's search field asks in italics.
    fn face_italic(&self, size: i32) {
        if self.font.replace((-size, false)) != (-size, false) {
            unsafe {
                cairo_select_font_face(self.c, c"Noto Sans".as_ptr(), 2, 0);
                cairo_set_font_size(self.c, size as f64);
            }
        }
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
            let Ok(one) = CString::new(ch.to_string()) else { continue };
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
    /// Steam's medium (500) weight, which Noto has no face for in cairo: the regular one struck twice, 0.4 px apart.
    pub fn medium(&self, r: Rect, size: i32, n: u32, s: &str) {
        let (s, _) = self.fit(size, false, s, r.2);
        let Ok(s) = CString::new(s) else { return };
        self.face(size, false);
        self.color(n);
        let y = (r.1 + r.3 / 2) as f64 + (size as f64 * 0.36).floor();
        for x in [f64::from(r.0), f64::from(r.0) + 0.4] {
            unsafe {
                cairo_move_to(self.c, x, y);
                cairo_show_text(self.c, s.as_ptr());
            }
        }
    }
    /// An italic line, for a placeholder.
    pub fn ital(&self, r: Rect, size: i32, n: u32, s: &str) -> i32 {
        if s.is_empty() || r.2 <= 0 {
            return 0;
        }
        // width() picks the upright face: measure first, then switch to the italic one.
        let w = self.width(size, false, s);
        self.face_italic(size);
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
    /// A glyph from Steam's own SVG in a box `size` px square centred on (x, y): its viewBox fitted inside the box
    /// (preserveAspectRatio meet), the subpaths filled with `evenodd` or nonzero winding, turned `turn` radians
    /// about the box's centre when the page rotates it (the carousel chevrons).
    fn glyph(&self, x: i32, y: i32, size: i32, vb: (f64, f64), ops: &[Op], evenodd: bool, turn: f64) {
        let size = size as f64;
        let scale = (size / vb.0).min(size / vb.1);
        let ox = x as f64 - size / 2. + (size - vb.0 * scale) / 2.;
        let oy = y as f64 - size / 2. + (size - vb.1 * scale) / 2.;
        unsafe {
            cairo_save(self.c);
            cairo_translate(self.c, ox, oy);
            cairo_scale(self.c, scale, scale);
            if turn != 0. {
                cairo_translate(self.c, vb.0 / 2., vb.1 / 2.);
                cairo_rotate(self.c, turn);
                cairo_translate(self.c, -vb.0 / 2., -vb.1 / 2.);
            }
            cairo_new_path(self.c);
            for op in ops {
                match *op {
                    Op::M(a, b) => cairo_move_to(self.c, a, b),
                    Op::L(a, b) => cairo_line_to(self.c, a, b),
                    Op::B(a, b, c, d, e, f) => cairo_curve_to(self.c, a, b, c, d, e, f),
                    Op::Z => cairo_close_path(self.c),
                }
            }
            cairo_set_fill_rule(self.c, i32::from(evenodd));
            cairo_fill(self.c);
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
        // The icons come from an open pack (tools/gen_icons.py); Material's glyphs fill 18 of their 24 units.
        if let Some(ops) = material(icon) {
            return self.glyph(x, y, size * 6 / 5, (24., 24.), ops, false, 0.);
        }
        let (fx, fy) = (x as f64, y as f64);
        let path = |pts: &[(i32, i32)]| self.line(x, y, pts);
        let tau = std::f64::consts::TAU;
        let q = (36., 36.);
        match icon {
            // Steam's own filled glyphs, by the numbers in its VR dashboard's SVGs.
            Icon::Home => self.glyph(x, y, size, q, HOME, true, 0.),
            Icon::Library => self.glyph(x, y, size, q, LIBRARY, false, 0.),
            Icon::Store => self.glyph(x, y, size, q, STORE, true, 0.),
            Icon::Friends => self.glyph(x, y, size, q, FRIENDS, false, 0.),
            Icon::Media => self.glyph(x, y, size, (18., 14.), MEDIA, false, 0.),
            Icon::Downloads => self.glyph(x, y, size, q, DOWNLOADS, true, 0.),
            Icon::Settings => self.glyph(x, y, size, q, SETTINGS, false, 0.),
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
            // 2026-12-15, after SteamVR's dock in Pier's pictures: a solid disc with a ring cut out at its upper
            // right, joined by a bar to a smaller ring at its lower left (drawn here, not taken from Valve's art).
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
            Icon::Search => self.glyph(x, y, size, q, SEARCH, false, 0.),
            Icon::Close => {
                path(&[(-5, -5), (5, 5)]);
                path(&[(-5, 5), (5, -5)]);
            }
            // Steam's 36 px back arrow; the carousel chevron is the same glyph turned 90 degrees either way.
            Icon::Back => self.glyph(x, y, size, q, BACK, false, 0.),
            Icon::Prev => self.glyph(x, y, size, q, CHEVRON, false, std::f64::consts::FRAC_PI_2),
            Icon::Next => self.glyph(x, y, size, q, CHEVRON, false, -std::f64::consts::FRAC_PI_2),
            Icon::Down => self.glyph(x, y, size, q, CHEVRON, false, 0.),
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
            Icon::Card => {
                path(&[(-10, -7), (10, -7), (10, 7), (-10, 7), (-10, -7)]);
                path(&[(-10, -2), (10, -2)]);
                path(&[(-6, 3), (0, 3)]);
            }
            Icon::Hidden => {
                path(&[(-11, 0), (-6, -5), (0, -7), (6, -5), (11, 0), (6, 5), (0, 7), (-6, 5), (-11, 0)]);
                self.circle(x, y, 3, n);
                path(&[(-9, 9), (9, -9)]);
            }
            Icon::Pencil => {
                path(&[(-9, 9), (-8, 3), (4, -9), (9, -4), (-3, 8), (-9, 9)]);
                path(&[(1, -6), (6, -1)]);
            }
            Icon::Leave => {
                path(&[(-2, -8), (8, -8), (8, 8), (-2, 8)]);
                path(&[(3, 0), (-9, 0)]);
                path(&[(-5, -4), (-9, 0), (-5, 4)]);
            }
            Icon::Pad => {
                path(&[(-6, -5), (6, -5), (10, -1), (11, 6), (8, 7), (4, 3), (-4, 3), (-8, 7), (-11, 6), (-10, -1), (-6, -5)]);
                path(&[(-6, -2), (-6, 2)]);
                path(&[(-8, 0), (-4, 0)]);
                self.circle(x + 5, y - 1, 1, n);
            }
            Icon::Cart => {
                path(&[(-10, -8), (-6, -8), (-3, 3), (7, 3), (10, -5), (-5, -5)]);
                self.circle(x - 2, y + 7, 2, n);
                self.circle(x + 6, y + 7, 2, n);
            }
            Icon::Globe => {
                self.arc(fx, fy, 9., 0., tau);
                path(&[(-9, 0), (9, 0)]);
                path(&[(0, -9), (-3, -6), (-4, 0), (-3, 6), (0, 9)]);
                path(&[(0, -9), (3, -6), (4, 0), (3, 6), (0, 9)]);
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
                    let k = f64::from(size) / 20.;
                    let (a, b) = (fx + f64::from(a) * k, fy + f64::from(b) * k);
                    if i == 0 { cairo_move_to(self.c, a, b) } else { cairo_line_to(self.c, a, b) }
                }
                cairo_close_path(self.c);
                cairo_fill(self.c)
            },
            Icon::Headset => {
                path(&[(-9, -5), (9, -5), (9, 5), (3, 5), (0, 2), (-3, 5), (-9, 5), (-9, -5)]);
            }
            // The taskbar of Steam Link VR (2026-12-15 screenshots): a keyboard, a box with an arrow out, a screen with a
            // chevron under it, three dots.
            Icon::Keyboard => {
                path(&[(-10, -5), (10, -5), (10, 5), (-10, 5), (-10, -5)]);
                path(&[(-6, -1), (-5, -1)]);
                path(&[(-2, -1), (-1, -1)]);
                path(&[(2, -1), (3, -1)]);
                path(&[(6, -1), (7, -1)]);
                path(&[(-5, 2), (5, 2)]);
            }
            Icon::Share => {
                path(&[(1, -7), (-8, -7), (-8, 7), (6, 7), (6, 1)]);
                path(&[(0, 1), (9, -8)]);
                path(&[(3, -8), (9, -8), (9, -2)]);
            }
            Icon::Cast => {
                path(&[(-10, -8), (10, -8), (10, 2), (-10, 2), (-10, -8)]);
                path(&[(-5, 9), (0, 5), (5, 9)]);
            }
            Icon::Dots => {
                self.circle(x, y - 7, 2, n);
                self.circle(x, y, 2, n);
                self.circle(x, y + 7, 2, n);
            }
            // the settings menu's icons come from the pack (material()); nothing by hand
            Icon::Cloud | Icon::Mic | Icon::Rss | Icon::Drive | Icon::Access | Icon::Alert | Icon::Overlay
            | Icon::Family | Icon::Remote | Icon::Rec | Icon::Bolt => {}
            // SteamVR's "bring the dashboard here": a person standing on a ring on the floor.
            Icon::Person => {
                self.circle(x, y - 7, 3, n);
                unsafe {
                    cairo_new_path(self.c);
                    cairo_move_to(self.c, fx - 4., fy + 5.);
                    cairo_line_to(self.c, fx - 2.5, fy - 2.5);
                    cairo_line_to(self.c, fx + 2.5, fy - 2.5);
                    cairo_line_to(self.c, fx + 4., fy + 5.);
                    cairo_close_path(self.c);
                    cairo_fill(self.c);
                    cairo_save(self.c);
                    cairo_translate(self.c, fx, fy + 6.);
                    cairo_scale(self.c, 1., 0.4);
                    cairo_new_path(self.c);
                    cairo_arc(self.c, 0., 0., 8., 0., tau);
                    cairo_restore(self.c);
                    cairo_set_line_width(self.c, 1.6);
                    cairo_stroke(self.c)
                }
            }
            // A VR controller held tilted, as SteamVR's dock shows the controllers: a ring and its handle.
            Icon::Wand => {
                self.arc(fx + 3., fy - 4., 4.5, 0., tau);
                path(&[(0, 0), (-6, 9)]);
                path(&[(-2, 1), (-7, 8)]);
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
    Down, Sun, Pointer, Help, Globe,
    Card, Hidden, Pencil, Leave, Pad, Cart, Keyboard, Share, Cast, Dots, Person, Wand,
    Cloud, Mic, Rss, Drive, Access, Alert, Overlay, Family, Remote, Rec, Bolt,
}

#[derive(Clone, Copy)]
enum Op {
    M(f64, f64),
    L(f64, f64),
    B(f64, f64, f64, f64, f64, f64),
    Z,
}
// The rail's, top bar's and carousel's glyphs: the coordinates of Steam's own SVGs (viewBox 36x36, Media 18x14),
// redrawn as filled cairo paths. They are geometry, not Steam code.
use Op::*;
include!("material_icons.rs");
/// The pack's glyph for an icon; None for Steam's logo, which is drawn by hand.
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
        Icon::Menu => M_MENU,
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
        Icon::Cast => M_CAST,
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
        // SteamVR draws these three as outlines or its own marks, not as Material's filled glyphs.
        Icon::Steam | Icon::Wand | Icon::Person | Icon::Screen => return None,
    })
}

// Home: viewBox 36x36, evenodd=True
const HOME: &[Op] = &[
    M(32.,15.), L(32.,32.), L(22.,32.), L(22.,22.), L(14.,22.), L(14.,32.), L(4.,32.), L(4.,15.), L(18.,3.), L(32.,15.), Z
];
// Library: viewBox 36x36, evenodd=False
const LIBRARY: &[Op] = &[
    M(16.,4.), L(4.,4.), L(4.,16.), L(16.,16.), L(16.,4.), Z, M(16.,20.), L(4.,20.), L(4.,32.), L(16.,32.), L(16.,20.), Z, M(32.,4.),
    L(20.,4.), L(20.,16.), L(32.,16.), L(32.,4.), Z, M(32.,20.), L(20.,20.), L(20.,32.), L(32.,32.), L(32.,20.), Z
];
// Store: viewBox 36x36, evenodd=True
const STORE: &[Op] = &[
    M(33.78,19.22), L(19.22,33.78), L(4.,18.56), L(4.,4.), L(18.56,4.), L(33.78,19.22), Z
];
// Friends: viewBox 36x36, evenodd=False
const FRIENDS: &[Op] = &[
    M(18.,26.), L(18.,31.), L(2.,31.), L(2.,26.), B(2.,23.8783,2.8428,21.8434,4.3431,20.3431),
    B(5.8434,18.8429,7.8783,18.,10.,18.), B(12.1217,18.,14.1566,18.8429,15.6569,20.3431),
    B(17.1571,21.8434,18.,23.8783,18.,26.), Z, M(10.,15.), B(10.89,15.,11.76,14.7361,12.5001,14.2416),
    B(13.2401,13.7471,13.8169,13.0443,14.1575,12.2221), B(14.4981,11.3998,14.5872,10.495,14.4135,9.6221),
    B(14.2399,8.7492,13.8113,7.9474,13.182,7.318), B(12.5526,6.6887,11.7508,6.2601,10.8779,6.0865),
    B(10.005,5.9128,9.1002,6.0019,8.2779,6.3425), B(7.4557,6.6831,6.7528,7.2599,6.2584,7.9999),
    B(5.7639,8.74,5.5,9.61,5.5,10.5), B(5.4987,11.0913,5.6142,11.6771,5.8399,12.2236),
    B(6.0655,12.7702,6.397,13.2668,6.8151,13.6849), B(7.2332,14.103,7.7298,14.4345,8.2764,14.6601),
    B(8.8229,14.8858,9.4087,15.0013,10.,15.), Z, M(31.66,18.34), B(30.8643,17.5434,29.9094,16.9238,28.8578,16.5216),
    B(27.8062,16.1194,26.6815,15.9437,25.5574,16.006), B(24.4332,16.0683,23.3348,16.3672,22.3341,16.8831),
    B(21.3334,17.399,20.4528,18.1204,19.75,19.), B(21.2201,21.0373,22.0077,23.4877,22.,26.), L(22.,29.), L(34.,29.),
    L(34.,24.), B(34.0008,22.9491,33.7946,21.9084,33.3931,20.9372), B(32.9916,19.966,32.4027,19.0835,31.66,18.34), Z,
    M(26.,13.), B(26.89,13.,27.76,12.7361,28.5001,12.2416), B(29.2401,11.7471,29.8169,11.0443,30.1575,10.2221),
    B(30.4981,9.3998,30.5872,8.495,30.4135,7.6221), B(30.2399,6.7492,29.8113,5.9474,29.182,5.318),
    B(28.5526,4.6887,27.7508,4.2601,26.8779,4.0865), B(26.005,3.9128,25.1002,4.0019,24.2779,4.3425),
    B(23.4557,4.6831,22.7529,5.2599,22.2584,5.9999), B(21.7639,6.74,21.5,7.61,21.5,8.5),
    B(21.4987,9.0913,21.6142,9.6771,21.8399,10.2236), B(22.0655,10.7702,22.397,11.2668,22.8151,11.6849),
    B(23.2332,12.103,23.7298,12.4345,24.2764,12.6601), B(24.8229,12.8858,25.4087,13.0013,26.,13.), Z
];
// Media: viewBox 18x14, evenodd=False
const MEDIA: &[Op] = &[
    M(0.1111,0.3611), L(0.1111,13.6944), L(17.8889,13.6944), L(17.8889,0.3611), L(0.1111,0.3611), Z,
    M(12.8889,2.5833), B(13.2185,2.5833,13.5408,2.681,13.8148,2.8642),
    B(14.0889,3.0473,14.3025,3.3076,14.4287,3.6122), B(14.5548,3.9167,14.5878,4.2518,14.5235,4.5751),
    B(14.4592,4.8984,14.3005,5.1954,14.0674,5.4285), B(13.8343,5.6616,13.5373,5.8203,13.214,5.8846),
    B(12.8907,5.9489,12.5556,5.9159,12.2511,5.7898), B(11.9465,5.6636,11.6862,5.45,11.5031,5.1759),
    B(11.32,4.9018,11.2222,4.5796,11.2222,4.25), B(11.2222,3.8079,11.3978,3.384,11.7104,3.0715),
    B(12.0229,2.7589,12.4469,2.5833,12.8889,2.5833), L(12.8889,2.5833), Z, M(11.7778,11.4722), L(2.3333,11.4722),
    L(7.0556,5.3611), L(9.7778,8.8833), L(11.2222,7.0278), L(14.6778,11.4722), L(11.7778,11.4722), Z
];
// Downloads: viewBox 36x36, evenodd=True
const DOWNLOADS: &[Op] = &[
    M(29.,23.), L(29.,27.), L(7.,27.), L(7.,23.), L(2.,23.), L(2.,32.), L(34.,32.), L(34.,23.), L(29.,23.), Z, M(20.,14.1716),
    L(24.5858,9.5858), L(27.4142,12.4142), L(18.,21.8284), L(8.5858,12.4142), L(11.4142,9.5858), L(16.,14.1715),
    L(16.,2.), L(20.,2.), L(20.,14.1716), Z
];
// Settings: viewBox 36x36, nonzero (the hole winds the other way)
const SETTINGS: &[Op] = &[
    M(33.,20.38), L(33.,15.62), L(29.07,14.9), B(28.8121,14.015,28.453,13.1628,28.,12.36), L(30.27,9.08),
    L(26.92,5.71), L(23.64,8.), B(22.8372,7.547,21.985,7.1879,21.1,6.93), L(20.38,3.), L(15.62,3.), L(14.9,6.93),
    B(14.015,7.1879,13.1628,7.547,12.36,8.), L(9.08,5.71), L(5.71,9.08), L(8.,12.36),
    B(7.547,13.1628,7.1879,14.015,6.93,14.9), L(3.,15.62), L(3.,20.38), L(6.93,21.1),
    B(7.1879,21.985,7.547,22.8372,8.,23.64), L(5.71,26.92), L(9.08,30.29), L(12.36,28.),
    B(13.1637,28.4461,14.0159,28.7984,14.9,29.05), L(15.62,33.), L(20.38,33.), L(21.1,29.07),
    B(21.985,28.8121,22.8372,28.453,23.64,28.), L(26.92,30.27), L(30.29,26.9), L(28.,23.64),
    B(28.4461,22.8363,28.7984,21.9841,29.05,21.1), L(33.,20.38), Z, M(18.,23.),
    B(17.0111,23.,16.0444,22.7068,15.2221,22.1573), B(14.3999,21.6079,13.759,20.827,13.3806,19.9134),
    B(13.0022,18.9998,12.9031,17.9945,13.0961,17.0245), B(13.289,16.0546,13.7652,15.1637,14.4645,14.4645),
    B(15.1637,13.7652,16.0546,13.289,17.0245,13.0961), B(17.9945,12.9031,18.9998,13.0022,19.9134,13.3806),
    B(20.827,13.759,21.6079,14.3999,22.1573,15.2221), B(22.7068,16.0444,23.,17.0111,23.,18.),
    B(23.,18.6566,22.8707,19.3068,22.6194,19.9134), B(22.3681,20.52,21.9998,21.0712,21.5355,21.5355),
    B(21.0712,21.9998,20.52,22.3681,19.9134,22.6194), B(19.3068,22.8707,18.6566,23.,18.,23.), Z
];
// Back: viewBox 36x36, evenodd=False
const BACK: &[Op] = &[
    M(17.54,9.54), L(11.81,15.27), L(33.77,15.27), L(33.77,20.27), L(11.81,20.27), L(17.54,26.), L(14.,29.54),
    L(2.23,17.77), L(14.,6.), L(17.54,9.54), Z
];
// Search: viewBox 36x36, evenodd=False
const SEARCH: &[Op] = &[
    M(27.5,24.), B(29.4972,21.1283,30.3471,17.6129,29.8823,14.146), B(29.4174,10.679,27.6716,7.5117,24.9884,5.2675),
    B(22.3052,3.0233,18.8792,1.8649,15.3846,2.0202), B(11.8901,2.1756,8.5804,3.6335,6.1069,6.1069),
    B(3.6335,8.5804,2.1756,11.8901,2.0202,15.3846), B(1.8649,18.8792,3.0233,22.3052,5.2675,24.9884),
    B(7.5117,27.6716,10.679,29.4174,14.146,29.8823), B(17.6129,30.3471,21.1283,29.4972,24.,27.5), L(30.26,33.77),
    L(30.62,33.41), L(33.44,30.59), L(33.8,30.23), L(27.5,24.), Z, M(16.,25.),
    B(14.22,25.,12.4799,24.4722,10.9999,23.4832), B(9.5198,22.4943,8.3663,21.0887,7.6851,19.4442),
    B(7.0039,17.7996,6.8257,15.99,7.1729,14.2442), B(7.5202,12.4984,8.3774,10.8947,9.636,9.636),
    B(10.8947,8.3774,12.4984,7.5202,14.2442,7.1729), B(15.99,6.8257,17.7996,7.0039,19.4442,7.6851),
    B(21.0887,8.3663,22.4943,9.5198,23.4832,10.9999), B(24.4722,12.4799,25.,14.22,25.,16.),
    B(25.,18.387,24.0518,20.6761,22.364,22.364), B(20.6761,24.0518,18.387,25.,16.,25.), Z
];
// Chevron: viewBox 36x36, evenodd=False
const CHEVRON: &[Op] = &[
    M(17.5316,18.0962), L(9.4354,10.), L(5.8999,13.5355), L(17.5316,25.1673), L(29.1633,13.5355), L(25.6278,10.),
    L(17.5316,18.0962), Z
];

#[test]
fn colours_mix() {
    assert_eq!(mix(0x000000, 0xffffff, 0.), 0);
    assert_eq!(mix(0x000000, 0xffffff, 1.), 0xffffff);
    assert_eq!(mix(0x102030, 0x304050, 0.5), 0x203040);
}
