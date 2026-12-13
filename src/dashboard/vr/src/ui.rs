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
    #[allow(dead_code)] // used once the bar is its own overlay
    fn cairo_translate(c: C, x: f64, y: f64);
}
// The bottom dock alone, as its own surface: the size the dock takes inside the panel.
#[allow(dead_code)]
pub const BAR_W: u32 = 860;
#[allow(dead_code)]
pub const BAR_H: u32 = 56;
const BG: u32 = 0x131922;
const RAIL: u32 = 0x151b24;
const CARD: u32 = 0x1c2430;
const CARD_ACTIVE: u32 = 0x263547;
const FOCUS: u32 = 0x3b4e63;
const LIGHT: u32 = 0xf2f6fa;
const SUB: u32 = 0x9aa6b5;
const MINT: u32 = 0x48a7ff;
const GREEN: u32 = 0x508e1d;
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
#[derive(Clone, Default, PartialEq)]
pub struct Row {
    pub title: String,
    pub detail: String,
    pub key: String,
    pub active: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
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
    Steam,
    AcceptSteam,
    RowAction(usize),
    RefreshPage,
    Menu,
    MenuDismiss,
    LibraryTab(usize),
}
#[derive(Default)]
pub struct Panel {
    pub warning: bool,
    pub rows: Vec<Row>,
    pub wifi_rescan: bool,
    pub posts: Vec<crate::news::Post>,
    pub view: View,
    pub catalog: Vec<crate::library::Game>,
    pub avatar: Option<std::path::PathBuf>,
    pub covers: crate::art::Cache,
    pub offset: usize,
    pub query: String,
    pub history: Vec<(View, usize)>,
    pub stats: Stats,
    pub ctrl_bat: [Option<u8>; 2],
    pub clock: String,
    pub games: Vec<(u32, String)>,
    pub page: usize,
    pub status: &'static str,
    pub confirm: Option<Action>,
    pub hover: Option<Rect>,
    pub targets: Vec<(Rect, Command)>,
    pub bar_targets: Vec<(Rect, Command)>,
    pub menu: bool,
    pub library_tab: usize,
    pub bar_only: bool,
    pub quick: bool,
    pub quick_back: bool,
}
impl Panel {
    fn find(&self, x: f32, y: f32) -> Option<(Rect, Command)> {
        self.targets
            .iter()
            .copied()
            .find(|(r, _)| r.contains(x, H as f32 - 1. - y))
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<(Rect, Command)> {
        self.find(x, y)
    }
    // The bar surface is the dock's area of the panel: translate its coordinates back.
    // The dock's bottom edge is 8 px above the panel's (608 - 600).
    pub fn hit_bar(&self, x: f32, y: f32) -> Option<(Rect, Command)> {
        let (x, y) = (x + 112., y + (H - 600) as f32);
        self.bar_targets
            .iter()
            .copied()
            .find(|(r, _)| r.contains(x, H as f32 - 1. - y))
    }
    pub fn paint(&mut self, pixels: &mut [u8], full: bool) -> bool {
        if pixels.len() != super::memory::BYTES {
            return false;
        }
        let rows = if full || self.menu { H } else { HEADER };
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
            if self.warning {
                self.warning_page(&p);
            } else if self.view == View::Controls {
                if full {
                    self.targets.clear();
                    self.controls_header(&p, true);
                    self.body(&p)
                } else {
                    self.controls_header(&p, false);
                }
            } else if full {
                self.home(&p);
            }
            if self.menu && !self.warning {
                self.menu_popup(&p);
            }
            cairo_surface_flush(s);
            let ok = cairo_status(p.0) == 0;
            cairo_destroy(p.0);
            cairo_surface_destroy(s);
            ok
        }
    }
    // Draws only the bottom dock into its own BAR_W x BAR_H surface, for the bar
    // overlay that can outlive the dashboard. Hit testing for it is hit_bar.
    pub fn paint_bar(&mut self, pixels: &mut [u8]) -> bool {
        if pixels.len() != (BAR_W * BAR_H * 4) as usize {
            return false;
        }
        // The dock's targets go to their own list: both surfaces can be painted in
        // one frame and each keeps its hit testing.
        std::mem::swap(&mut self.targets, &mut self.bar_targets);
        self.targets.clear();
        let ok = unsafe {
            let s = cairo_image_surface_create_for_data(
                pixels.as_mut_ptr(),
                0,
                BAR_W as i32,
                BAR_H as i32,
                BAR_W as i32 * 4,
            );
            let p = Pen(cairo_create(s));
            // The dock is drawn at (112, 544) in the panel; bring it to the origin.
            cairo_translate(p.0, -112., -544.);
            self.chrome(&p, true, false);
            cairo_surface_flush(s);
            let ok = cairo_status(p.0) == 0;
            cairo_destroy(p.0);
            cairo_surface_destroy(s);
            ok
        };
        std::mem::swap(&mut self.targets, &mut self.bar_targets);
        ok
    }
    fn controls_header(&mut self, p: &Pen, interactive: bool) {
        self.rail(p, interactive);
        self.top_bar(p, interactive);
        let s = &self.stats;
        for (i, (label, value)) in [
            ("CPU", &s.cpu),
            ("GPU", &s.gpu),
            ("MEMORY", &s.ram),
            ("RENDER", &s.fps),
        ]
        .into_iter()
        .enumerate()
        {
            let x = [92, 278, 464, 736][i];
            let w = [174, 174, 260, 260][i];
            p.block(Rect(x, 48, w, 68), CARD);
            p.text(x + 14, 70, 12, SUB, label);
            p.text(x + 14, 100, 20, LIGHT, value);
        }
    }
    fn body(&mut self, p: &Pen) {
        use Action::*;
        use Command::*;
        let mut button = |r: Rect, title: &str, action: Command, on: bool| {
            let Rect(x, y, w, h) = r;
            self.targets.push((r, action));
            let focus = self.hover == Some(r);
            p.block(
                r,
                if focus {
                    FOCUS
                } else if on {
                    CARD_ACTIVE
                } else {
                    CARD
                },
            );
            if on {
                p.block(Rect(x, y, 4, h), MINT);
            }
            unsafe {
                cairo_rectangle(p.0, (x + 10) as f64, y as f64, (w - 18) as f64, h as f64);
                cairo_clip(p.0)
            }
            p.text(
                x + 14,
                y + h / 2 + 6,
                if title == "Performance" { 15 } else { 16 },
                LIGHT,
                title,
            );
            unsafe { cairo_reset_clip(p.0) }
        };
        p.text(92, 146, 17, LIGHT, "Settings & Headset Controls");
        p.text(350, 146, 13, SUB, &self.stats.refresh);
        p.text(544, 146, 17, LIGHT, "Installed games");
        let s = &self.stats;
        let hands = s.hands == "hands";
        for (i, (label, cmd, on)) in [
            ("Volume −", Run(Volume(false)), false),
            ("Volume +", Run(Volume(true)), false),
            ("Mute", Run(Mute), false),
            ("Room view", Run(Room(!s.room)), s.room),
            ("Hands", Run(Hands(!hands)), hands),
            ("Steam Link", Go(View::Link), s.link),
            ("Wi-Fi", Go(View::Wifi), false),
            ("Bluetooth", Go(View::Blue), false),
            ("Performance", Go(View::Performance), false),
            ("Library", Go(View::Library), false),
            ("Sleep", Run(Sleep), self.confirm == Some(Sleep)),
            ("Power", Go(View::Power), false),
        ]
        .into_iter()
        .enumerate()
        {
            let i = i as i32;
            button(
                Rect(92 + i % 3 * 144, 162 + i / 3 * 64, 136, 56),
                label,
                cmd,
                on,
            );
        }
        button(
            Rect(92, 434, 280, 48),
            "Open Steam dashboard",
            Steam,
            false,
        );
        if self.games.is_empty() {
            p.text(544, 198, 15, SUB, "No installed games found")
        }
        for (i, (id, name)) in self.games.iter().skip(self.page * 4).take(4).enumerate() {
            button(
                Rect(544, 162 + i as i32 * 66, 452, 56),
                name,
                Run(Start(*id)),
                false,
            )
        }
        if self.page > 0 {
            button(Rect(544, 438, 118, 42), "‹ Previous", Prev, false)
        }
        let pages = self.games.len().div_ceil(4);
        if pages > 1 {
            p.text(746, 464, 15, SUB, &format!("{} / {}", self.page + 1, pages))
        }
        if self.page + 1 < pages {
            button(Rect(878, 438, 118, 42), "Next ›", Next, false)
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
        ui.hit(600., H as f32 - 190.),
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

#[test]
fn bar_surface() {
    let mut ui = Panel::default();
    ui.clock = "9:25 AM".into();
    ui.ctrl_bat = [Some(50), None];
    // Both surfaces are painted in one frame: the main panel keeps its targets.
    let mut panel = vec![0; super::memory::BYTES];
    assert!(ui.paint(&mut panel, true));
    let main = ui.targets.len();
    let mut pixels = vec![0; (BAR_W * BAR_H * 4) as usize];
    assert!(ui.paint_bar(&mut pixels));
    assert_eq!(ui.targets.len(), main);
    assert!(pixels.chunks_exact(4).any(|px| px[3] != 0));
    // Quest Home is (466, 545)-(524, 599) in the panel, so (354, 1)-(412, 55) here.
    assert_eq!(
        ui.hit_bar(383., 27.).map(|v| v.1),
        Some(Command::Go(View::Home))
    );
    // Only the dock is drawn: no rail entries on the bar surface.
    assert!(
        !ui.bar_targets
            .iter()
            .any(|t| t.1 == Command::Go(View::Library))
    );
    assert!(!ui.paint_bar(&mut []));
}
