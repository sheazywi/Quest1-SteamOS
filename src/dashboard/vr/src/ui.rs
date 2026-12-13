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
    fn cairo_save(c: C);
    fn cairo_restore(c: C);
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
    pub(super) fn intersect(self, other: Rect) -> Option<Rect> {
        let x0 = self.0.max(other.0);
        let y0 = self.1.max(other.1);
        let x1 = (self.0 + self.2).min(other.0 + other.2);
        let y1 = (self.1 + self.3).min(other.1 + other.3);
        if x1 > x0 && y1 > y0 {
            Some(Rect(x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }
}
struct Pen(C);
impl Pen {
    pub(super) fn clip(&self, r: Rect, f: impl FnOnce()) {
        unsafe {
            cairo_save(self.0);
            cairo_rectangle(self.0, r.0 as f64, r.1 as f64, r.2 as f64, r.3 as f64);
            cairo_clip(self.0);
        }
        f();
        unsafe { cairo_restore(self.0) }
    }
    pub(super) fn scrollbar_v(&self, track: Rect, scroll: f32, max_scroll: f32) {
        if max_scroll <= 1.0 {
            return;
        }
        let total = track.3 as f32 + max_scroll;
        let thumb_h = ((track.3 as f32 / total) * track.3 as f32).clamp(28.0, track.3 as f32);
        let thumb_y = track.1 as f32 + (scroll / max_scroll) * (track.3 as f32 - thumb_h);
        let rad = track.2 as f64 / 2.0;
        self.round(track, 0x1a222d, rad);
        self.round(
            Rect(track.0, thumb_y.round() as i32, track.2, thumb_h.round() as i32),
            0x4f6176,
            rad,
        );
    }
    pub(super) fn scrollbar_h(&self, track: Rect, scroll: f32, max_scroll: f32) {
        if max_scroll <= 1.0 {
            return;
        }
        let total = track.2 as f32 + max_scroll;
        let thumb_w = ((track.2 as f32 / total) * track.2 as f32).clamp(40.0, track.2 as f32);
        let thumb_x = track.0 as f32 + (scroll / max_scroll) * (track.2 as f32 - thumb_w);
        let rad = track.3 as f64 / 2.0;
        self.round(track, 0x1a222d, rad);
        self.round(
            Rect(thumb_x.round() as i32, track.1, thumb_w.round() as i32, track.3),
            0x4f6176,
            rad,
        );
    }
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
    Cancel,
    Close,
    Steam,
    AcceptSteam,
    RowAction(usize),
    RefreshPage,
    Menu,
    MenuDismiss,
    LibraryTab(usize),
    LibraryVr(usize),
    LibrarySort,
    HomeTab(usize),
    SelectFriend(usize),
    FriendsFilter(usize),
    TheaterRecenter,
    TheaterFocus,
    TheaterSize(i8),
    TheaterDist(i8),
    TheaterCurve(i8),
    SelectScreen(usize),
    ScreenConnect(usize),
    ResetPanel,
    PickApp(bool),
    ToggleCinema,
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
    pub scroll: f32,
    pub scroll_target: f32,
    pub scroll_max: f32,
    pub clip_rect: Option<Rect>,
    pub query: String,
    pub history: Vec<(View, f32)>,
    pub stats: Stats,
    pub ctrl_bat: [Option<u8>; 2],
    pub clock: String,
    pub games: Vec<(u32, String)>,
    pub status: &'static str,
    pub confirm: Option<Action>,
    pub hover: Option<Rect>,
    pub targets: Vec<(Rect, Command)>,
    pub bar_targets: Vec<(Rect, Command)>,
    pub menu: bool,
    pub library_tab: usize,
    pub library_vr: usize,
    pub library_alpha: bool,
    pub home_tab: usize,
    pub home_friends: Vec<Row>,
    pub home_recommended: Vec<Row>,
    pub selected_friend: usize,
    pub friends_filter: usize,
    pub bar_only: bool,
    pub quick: bool,
    pub quick_back: bool,
    pub stream_active: bool,
    pub vr_stream_active: bool,
    pub active_stream_name: String,
    pub theater_width: f32,
    pub theater_dist: f32,
    pub theater_curve: f32,
    pub active_screen: usize,
    pub cinema_off: bool,
    pub picking: bool,
    pub remote_recent: Vec<(u32, String)>,
}
impl Panel {
    pub fn cinema_on(&self) -> bool {
        !self.cinema_off
    }
    pub fn theater_w(&self) -> f32 {
        if self.theater_width >= 1.5 { self.theater_width } else { 3.0 }
    }
    pub fn theater_d(&self) -> f32 {
        if self.theater_dist >= 1.4 { self.theater_dist } else { 2.6 }
    }
    pub fn theater_c(&self) -> f32 {
        if self.theater_width >= 1.5 { self.theater_curve } else { 0.28 }
    }
    pub fn reset_scroll(&mut self) {
        self.scroll = 0.0;
        self.scroll_target = 0.0;
        self.scroll_max = 0.0;
    }
    pub fn scroll_is_horizontal(&self) -> bool {
        matches!(self.view, View::Home | View::Search)
    }
    pub(super) fn set_scroll_max(&mut self, max_scroll: f32) -> i32 {
        self.scroll_max = max_scroll.max(0.0);
        self.scroll_target = self.scroll_target.clamp(0.0, self.scroll_max);
        self.scroll = self.scroll.clamp(0.0, self.scroll_max);
        self.scroll.round() as i32
    }
    pub fn scroll_by(&mut self, x: f32, y: f32) {
        let delta = if self.scroll_is_horizontal() {
            if x.abs() >= y.abs() { x } else { -y }
        } else if y != 0.0 {
            -y
        } else {
            x
        };
        if delta == 0.0 {
            return;
        }
        const PX_PER_UNIT: f32 = 260.0;
        let next = (self.scroll_target + delta * PX_PER_UNIT).max(0.0);
        self.scroll_target = if self.scroll_max > 0.0 {
            next.min(self.scroll_max)
        } else {
            next
        };
    }
    pub fn nudge_scroll(&mut self, forward: bool) {
        let step = if self.scroll_is_horizontal() { 378.0 } else { 260.0 };
        let next = (self.scroll_target + if forward { step } else { -step }).max(0.0);
        self.scroll_target = if self.scroll_max > 0.0 {
            next.min(self.scroll_max)
        } else {
            next
        };
    }
    pub fn tick_scroll(&mut self) -> bool {
        let diff = self.scroll_target - self.scroll;
        if diff.abs() < 0.5 {
            if diff != 0.0 {
                self.scroll = self.scroll_target;
                return true;
            }
            return false;
        }
        self.scroll += diff * 0.35;
        true
    }
    pub(super) fn push_target(&mut self, r: Rect, cmd: Command) {
        if let Some(clip) = self.clip_rect {
            if let Some(vis) = r.intersect(clip) {
                self.targets.push((vis, cmd));
            }
        } else {
            self.targets.push((r, cmd));
        }
    }
    pub(super) fn is_hovered(&self, r: Rect) -> bool {
        match (self.hover, self.clip_rect) {
            (Some(h), Some(clip)) => r.intersect(clip) == Some(h),
            (Some(h), None) => h == r,
            _ => false,
        }
    }
    fn with_clip(&mut self, p: &Pen, clip: Rect, f: impl FnOnce(&mut Self)) {
        let prev = self.clip_rect;
        self.clip_rect = Some(match prev {
            Some(outer) => outer.intersect(clip).unwrap_or(Rect(0, 0, 0, 0)),
            None => clip,
        });
        p.clip(clip, || f(self));
        self.clip_rect = prev;
    }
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
    fn ctrl_button(&mut self, p: &Pen, r: Rect, title: &str, action: Command, on: bool) {
        let Rect(x, y, w, h) = r;
        self.push_target(r, action);
        let focus = self.is_hovered(r);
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
        p.clip(Rect(x + 10, y, w - 18, h), || {
            p.text(
                x + 14,
                y + h / 2 + 6,
                if title == "Performance" { 15 } else { 16 },
                LIGHT,
                title,
            );
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn seg_row(
        &mut self,
        p: &Pen,
        y: i32,
        label: &str,
        left_lbl: &str,
        left_cmd: Command,
        left_on: bool,
        right_lbl: &str,
        right_cmd: Command,
        right_on: bool,
    ) {
        p.block(Rect(236, y, 296, 44), 0x18202b);
        p.label(Rect(246, y, 126, 44), 14, LIGHT, label);
        let lr = Rect(376, y + 6, 72, 32);
        let rr = Rect(452, y + 6, 72, 32);
        self.targets.push((lr, left_cmd));
        self.targets.push((rr, right_cmd));
        p.round(
            lr,
            if self.hover == Some(lr) {
                FOCUS
            } else if left_on {
                0x3e4c5e
            } else {
                0x222a36
            },
            6.,
        );
        p.round(
            rr,
            if self.hover == Some(rr) {
                FOCUS
            } else if right_on {
                0x3e4c5e
            } else {
                0x222a36
            },
            6.,
        );
        p.label(
            Rect(lr.0 + 10, lr.1, lr.2 - 20, lr.3),
            12,
            if left_on { LIGHT } else { SUB },
            left_lbl,
        );
        p.label(
            Rect(rr.0 + 10, rr.1, rr.2 - 20, rr.3),
            12,
            if right_on { LIGHT } else { SUB },
            right_lbl,
        );
    }
    fn body(&mut self, p: &Pen) {
        use Action::*;
        use Command::*;
        // Left settings category sidebar (Screenshot_10 / Screenshot_11 style)
        p.block(Rect(76, 134, 146, 396), 0x161d27);
        for (i, (label, view, selected)) in [
            ("General", View::Controls, true),
            ("Internet", View::Wifi, false),
            ("Bluetooth", View::Blue, false),
            ("Performance", View::Performance, false),
            ("Steam Link", View::Link, false),
            ("Power", View::Power, false),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 142 + i as i32 * 44;
            let r = Rect(76, y, 146, 38);
            self.targets.push((r, Go(view)));
            let focus = self.hover == Some(r);
            if selected || focus {
                p.block(r, if focus { FOCUS } else { 0x243347 });
            }
            if selected {
                p.block(Rect(76, y, 3, 38), 0x1a9fff);
            }
            p.label(
                Rect(90, y, 126, 38),
                14,
                if selected || focus { LIGHT } else { SUB },
                label,
            );
        }
        self.ctrl_button(p, Rect(84, 482, 130, 38), "Steam UI", Steam, false);

        // Middle: VR Settings segmented toggles (Screenshot_11 style)
        p.text(236, 152, 16, LIGHT, "VR Settings");
        p.text(544, 152, 16, LIGHT, "Installed games");
        let room = self.stats.room;
        let hands = self.stats.hands == "hands";
        let refresh = self.stats.refresh.clone();
        let battery = self.stats.battery.clone();
        let charging = self.stats.charging.clone();
        let link = self.stats.link;

        // Refresh rate info row
        p.block(Rect(236, 164, 296, 40), 0x18202b);
        p.label(Rect(246, 164, 136, 40), 14, LIGHT, "Refresh Rate");
        p.label(Rect(390, 164, 134, 40), 14, MINT, &refresh);

        self.seg_row(
            p,
            212,
            "Room View",
            "Off",
            Run(Room(false)),
            !room,
            "On",
            Run(Room(true)),
            room,
        );
        self.seg_row(
            p,
            264,
            "Input Mode",
            "Ctrl",
            Run(Hands(false)),
            !hands,
            "Hands",
            Run(Hands(true)),
            hands,
        );

        // Audio controls row
        p.block(Rect(236, 316, 296, 44), 0x18202b);
        p.label(Rect(246, 316, 86, 44), 14, LIGHT, "Audio");
        for (idx, (lbl, cmd)) in [
            ("−", Run(Volume(false))),
            ("Mute", Run(Mute)),
            ("+", Run(Volume(true))),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(336 + idx as i32 * 64, 322, 58, 32);
            self.targets.push((r, cmd));
            p.round(
                r,
                if self.hover == Some(r) {
                    FOCUS
                } else {
                    0x26303d
                },
                6.,
            );
            p.label(Rect(r.0 + 10, r.1, r.2 - 20, r.3), 12, LIGHT, lbl);
        }

        // Quick Sleep & Library actions
        self.ctrl_button(
            p,
            Rect(236, 372, 142, 46),
            "Sleep",
            Run(Sleep),
            self.confirm == Some(Sleep),
        );
        self.ctrl_button(p, Rect(390, 372, 142, 46), "Library", Go(View::Library), false);
        p.block(Rect(236, 430, 296, 90), 0x18202b);
        p.text(248, 454, 11, SUB, "HEADSET STATUS");
        p.label(
            Rect(248, 462, 272, 24),
            13,
            LIGHT,
            &format!("Battery {battery} · {charging}"),
        );
        p.label(
            Rect(248, 488, 272, 22),
            12,
            if link { 0x94d766 } else { SUB },
            if link {
                "Steam Link active"
            } else {
                "Steam Link idle"
            },
        );
        if self.games.is_empty() {
            self.set_scroll_max(0.0);
            p.text(544, 198, 15, SUB, "No installed games found");
            return;
        }
        let clip = Rect(540, 158, 460, 362);
        let content_h = self.games.len() as i32 * 66 - 10;
        let scroll = self.set_scroll_max((content_h - clip.3).max(0) as f32);
        let games = self.games.clone();
        self.with_clip(p, clip, |this| {
            for (i, (id, name)) in games.iter().enumerate() {
                let y = 162 + i as i32 * 66 - scroll;
                if y + 56 < clip.1 || y > clip.1 + clip.3 {
                    continue;
                }
                this.ctrl_button(
                    p,
                    Rect(544, y, 452, 56),
                    name,
                    Run(Start(*id)),
                    false,
                )
            }
        });
        p.scrollbar_v(Rect(1002, 162, 4, 354), self.scroll, self.scroll_max);
    }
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
