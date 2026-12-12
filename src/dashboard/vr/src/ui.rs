use super::{
    H, W,
    device::{Action, Stats},
};
use std::ffi::{CString, c_char, c_void};
type C = *mut c_void;
mod home;
pub use home::View;
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_image_surface_create_for_data(
        p: *mut u8,
        format: i32,
        w: i32,
        h: i32,
        stride: i32,
    ) -> C;
    fn cairo_create(s: C) -> C;
    fn cairo_destroy(c: C);
    fn cairo_surface_destroy(s: C);
    fn cairo_surface_flush(s: C);
    fn cairo_status(c: C) -> i32;
    fn cairo_set_source_rgb(c: C, r: f64, g: f64, b: f64);
    fn cairo_rectangle(c: C, x: f64, y: f64, w: f64, h: f64);
    fn cairo_clip(c: C);
    fn cairo_arc(c: C, x: f64, y: f64, r: f64, a: f64, b: f64);
    fn cairo_fill(c: C);
    fn cairo_new_path(c: C);
    fn cairo_set_source_surface(c: C, s: C, x: f64, y: f64);
    fn cairo_paint(c: C);
    fn cairo_select_font_face(c: C, name: *const c_char, slant: i32, weight: i32);
    fn cairo_set_font_size(c: C, size: f64);
    fn cairo_move_to(c: C, x: f64, y: f64);
    fn cairo_show_text(c: C, s: *const c_char);
}
const BG: u32 = 0x0d1524;
const CARD: u32 = 0x1c2b41;
const LIGHT: u32 = 0xeef6ff;
const SUB: u32 = 0xa5bdd5;
const MINT: u32 = 0x61efd0;
pub const HEADER: u32 = 144;
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rect(i32, i32, i32, i32);
impl Rect {
    fn contains(self, x: f32, y: f32) -> bool {
        let Self(a, b, w, h) = self;
        (a as f32..(a + w) as f32).contains(&x) && (b as f32..(b + h) as f32).contains(&y)
    }
}
struct Pen(C);
impl Pen {
    fn color(&self, n: u32) {
        let v = |shift: u32| ((n >> shift) & 255) as f64 / 255.;
        unsafe { cairo_set_source_rgb(self.0, v(16), v(8), v(0)) }
    }
    fn card(&self, Rect(x, y, w, h): Rect, n: u32) {
        self.color(n);
        let q = std::f64::consts::FRAC_PI_2;
        unsafe {
            cairo_new_path(self.0);
            for (i, (a, b)) in [
                (x + w - 12, y + 12),
                (x + w - 12, y + h - 12),
                (x + 12, y + h - 12),
                (x + 12, y + 12),
            ]
            .into_iter()
            .enumerate()
            {
                cairo_arc(
                    self.0,
                    a as f64,
                    b as f64,
                    12.,
                    (i as f64 - 1.) * q,
                    i as f64 * q,
                )
            }
            cairo_fill(self.0)
        }
    }
    fn text(&self, x: i32, y: i32, size: i32, n: u32, s: &str) {
        let Ok(s) = CString::new(s) else { return };
        self.color(n);
        unsafe {
            cairo_select_font_face(self.0, c"sans".as_ptr(), 0, i32::from(size >= 20));
            cairo_set_font_size(self.0, size as f64);
            cairo_move_to(self.0, x as f64, y as f64);
            cairo_show_text(self.0, s.as_ptr())
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Command {
    Go(View),
    Key(char),
    Turn(bool),
    Back,
    Run(Action),
    Prev,
    Next,
    Cancel,
    Close,
}
#[derive(Default)]
pub struct Panel {
    pub posts: Vec<crate::news::Post>,
    pub view: View,
    pub catalog: Vec<crate::library::Game>,
    pub covers: crate::art::Cache,
    pub offset: usize,
    pub query: String,
    pub history: Vec<(View, usize)>,
    pub stats: Stats,
    pub games: Vec<(u32, String)>,
    pub page: usize,
    pub status: &'static str,
    pub confirm: Option<Action>,
    pub hover: Option<Rect>,
    pub targets: Vec<(Rect, Command)>,
}
impl Panel {
    pub fn hit(&self, x: f32, y: f32) -> Option<(Rect, Command)> {
        self.targets
            .iter()
            .copied()
            .find(|(r, _)| r.contains(x, H as f32 - 1. - y))
    }
    pub fn paint(&mut self, pixels: &mut [u8], full: bool) -> bool {
        if pixels.len() != super::memory::BYTES {
            return false;
        }
        let rows = if full { H } else { HEADER };
        unsafe {
            let s = cairo_image_surface_create_for_data(
                pixels.as_mut_ptr(),
                0,
                W as i32,
                rows as i32,
                W as i32 * 4,
            );
            let p = Pen(cairo_create(s));
            p.color(BG);
            cairo_rectangle(p.0, 0., 0., W as f64, rows as f64);
            cairo_fill(p.0);
            if self.view == View::Controls {
                self.header(&p);
                if full {
                    self.body(&p)
                }
            } else if full {
                self.home(&p);
            }
            cairo_surface_flush(s);
            let ok = cairo_status(p.0) == 0;
            cairo_destroy(p.0);
            cairo_surface_destroy(s);
            ok
        }
    }
    fn header(&self, p: &Pen) {
        let s = &self.stats;
        let close = Rect(886, 14, 106, 46);
        let focused = self.hover == Some(close);
        p.card(close, if focused { MINT } else { CARD });
        p.text(900, 44, 20, if focused { BG } else { LIGHT }, "Close");
        p.text(32, 47, 24, MINT, "‹ Home");
        p.text(
            158,
            45,
            18,
            MINT,
            if s.link {
                "Steam Link active"
            } else {
                "Local session"
            },
        );
        p.text(
            430,
            45,
            18,
            SUB,
            &format!("Wi-Fi  {}     •     {}  {}", s.wifi, s.battery, s.charging),
        );
        for (i, (label, value)) in [
            ("CPU", &s.cpu),
            ("GPU", &s.gpu),
            ("Memory", &s.ram),
            ("Render", &s.fps),
        ]
        .into_iter()
        .enumerate()
        {
            let x = [32, 236, 440, 748][i];
            p.card(Rect(x, 70, [192, 192, 296, 244][i], 62), CARD);
            p.text(x + 16, 107, 17, SUB, label);
            p.text(x + [68, 68, 98, 94][i], 109, 21, LIGHT, value);
        }
    }
    fn body(&mut self, p: &Pen) {
        use Action::*;
        use Command::*;
        self.targets.clear();
        self.targets.push((Rect(16, 10, 130, 52), Go(View::Home)));
        self.targets.push((Rect(886, 14, 106, 46), Close));
        let mut button = |r: Rect, title: &str, action: Command, on: bool| {
            let Rect(x, y, w, h) = r;
            self.targets.push((r, action));
            let focus = self.hover == Some(r);
            p.card(
                r,
                if focus {
                    MINT
                } else if on {
                    0x174d50
                } else {
                    CARD
                },
            );
            unsafe {
                cairo_rectangle(p.0, (x + 8) as f64, y as f64, (w - 18) as f64, h as f64);
                cairo_clip(p.0)
            }
            p.text(
                x + 14,
                y + h / 2 + 7,
                if title == "Performance" { 16 } else { 20 },
                if focus {
                    BG
                } else if on {
                    MINT
                } else {
                    LIGHT
                },
                title,
            );
            unsafe { cairo_reset_clip(p.0) }
        };
        p.text(32, 176, 21, LIGHT, "Controls");
        p.text(160, 176, 17, SUB, &self.stats.refresh);
        p.text(536, 176, 22, LIGHT, "Installed games");
        let s = &self.stats;
        let hands = s.hands == "hands";
        for (i, (label, a, on)) in [
            ("Volume −", Volume(false), false),
            ("Volume +", Volume(true), false),
            ("Mute", Mute, false),
            ("Room view", Room(!s.room), s.room),
            ("Hands", Hands(!hands), hands),
            ("Steam Link", Link, s.link),
            ("Wi-Fi", Wifi, false),
            ("Bluetooth", Blue, false),
            ("Performance", Performance, false),
            ("Library", Library, false),
            ("Sleep", Sleep, false),
            ("Power", Power, false),
        ]
        .into_iter()
        .enumerate()
        {
            let i = i as i32;
            button(
                Rect(32 + i % 3 * 162, 196 + i / 3 * 80, 154, 68),
                label,
                Run(a),
                on,
            );
        }
        if self.games.is_empty() {
            p.text(536, 242, 18, SUB, "No installed games found")
        }
        for (i, (id, name)) in self.games.iter().skip(self.page * 4).take(4).enumerate() {
            button(
                Rect(536, 196 + i as i32 * 80, 456, 68),
                name,
                Run(Start(*id)),
                false,
            )
        }
        p.text(32, 565, 18, SUB, self.status);
        if self.confirm.is_some() {
            button(Rect(376, 530, 134, 56), "Cancel", Cancel, false)
        }
        if self.page > 0 {
            button(Rect(536, 530, 128, 56), "Previous", Prev, false)
        }
        let pages = self.games.len().div_ceil(4);
        if pages > 1 {
            p.text(732, 565, 18, SUB, &format!("{} / {}", self.page + 1, pages))
        }
        if self.page + 1 < pages {
            button(Rect(864, 530, 128, 56), "Next", Next, false)
        }
    }
}
unsafe extern "C" {
    fn cairo_reset_clip(c: C);
}
#[test]
fn render_and_hit() {
    let mut ui = Panel {
        view: View::Controls,
        ..Default::default()
    };
    ui.games.push((12, "Demo".into()));
    let mut pixels = vec![0; super::memory::BYTES];
    assert!(ui.paint(&mut pixels, true));
    assert!(matches!(
        ui.hit(600., H as f32 - 220.),
        Some((_, Command::Run(Action::Start(12))))
    ));
    assert!(ui.hit(f32::NAN, 1.).is_none());
    let split = (HEADER * W * 4) as usize;
    let before = pixels.clone();
    ui.stats.cpu = "50%".into();
    assert!(ui.paint(&mut pixels, false));
    assert_ne!(&before[..split], &pixels[..split]);
    assert_eq!(&before[split..], &pixels[split..]);
    assert!(!ui.paint(&mut [], true))
}
