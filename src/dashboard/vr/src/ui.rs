//! The dashboard's panel: its state, what is clickable, and the surface the pages are drawn on.
use super::{
    H, W,
    device::{Action, Stats},
};
use std::ffi::c_void;
type C = *mut c_void;
mod chrome;
mod fetch;
mod fonts;
mod games;
mod detail;
mod home;
mod icons;
mod kit;
mod pages;
mod pen;
mod remote;
mod settings;
pub(crate) mod steam_settings;
mod vr_settings;
use Command::*;
use pen::*;
pub use pen::GRAPH_POINTS;
pub use remote::SCREENS;
#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_image_surface_create_for_data(p: *mut u8, format: i32, w: i32, h: i32, stride: i32) -> C;
    fn cairo_create(s: C) -> C;
    fn cairo_destroy(c: C);
    fn cairo_surface_destroy(s: C);
    fn cairo_surface_flush(s: C);
    fn cairo_status(c: C) -> i32;
}
// Measurements from the headset captures, 2026-12-16. The page stays fixed when the
// rail opens to the left. Only the texture has a gutter, the panel keeps its coordinates.
const MAIN_X: i32 = 76;
const MAIN_W: i32 = W as i32 - MAIN_X;
const SURFACE: i32 = 542;
const CORNER: i32 = 2;
const TOPBAR_H: i32 = 30;
const RAIL_W: i32 = 46;
const RAIL_X: i32 = MAIN_X - 7 - RAIL_W;
const RAIL_GAP: i32 = 5;
const RAIL_H: i32 = 9 * RAIL_W + RAIL_GAP;
const RAIL_Y: i32 = (SURFACE - RAIL_H) / 2;
pub const BAR_W: u32 = 864;
const DOCK_H: i32 = 50;
const LINK_DOCK: Rect = Rect(MAIN_X + (MAIN_W - 156) / 2, DOCK_Y, 156, 28);
const DOCK_X: i32 = MAIN_X + (MAIN_W - BAR_W as i32) / 2;
const DOCK_Y: i32 = SURFACE + 10;
pub const BAR_H: u32 = DOCK_H as u32 + 12; // standalone bar includes its own handle

// One layout for the renderer, OpenVR texture bounds and pointer input. See bridge.cpp.
#[repr(C)]
pub struct Layout {
    page: Rect,
    rail: Rect,
    dock: Rect,
    link_dock: Rect,
    gutter: u32,
}
pub const LAYOUT: Layout = Layout {
    page: Rect(MAIN_X, 0, MAIN_W, SURFACE),
    rail: Rect(RAIL_X, RAIL_Y, RAIL_W, RAIL_H),
    dock: Rect(DOCK_X, DOCK_Y, BAR_W as i32, DOCK_H),
    link_dock: LINK_DOCK,
    gutter: crate::GUTTER,
};
const LEFT: i32 = MAIN_X + 27;
const RIGHT: i32 = W as i32 - 27;
#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub enum View {
    #[default]
    Home,
    Library,
    Pc,
    Search,
    Game(u32),
    Controls,
    /// a page of settings (Controls is the first one, Display)
    Options(crate::options::Tab),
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
    /// One of Steam's settings pages the panel has nothing for, by its place in the list.
    SteamSettings(u8),
    Profile,
    /// SteamVR's settings, section by section (vrsettings.rs), and one section by its place in the tree.
    VrSettings,
    VrSection(u8),
    /// A game's page in the store.
    StoreItem(u32),
}
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(C)]
pub struct Rect(i32, i32, i32, i32); // x, y, width, height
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
#[derive(Clone, Default, PartialEq)]
pub struct Row {
    pub title: String,
    pub detail: String,
    pub key: String,
    pub active: bool,
    /// Wi-Fi: the known network's id; Bluetooth: "paired"; a notification: its kind. Empty otherwise.
    pub saved: String,
    pub app: u32,
    pub time: u64,
}
/// The Wi-Fi password being typed.
#[derive(Default, Clone)]
pub struct Join {
    pub ssid: String,
    pub secret: crate::tasks::Secret,
    pub sae: bool,
    pub shown: bool,
}
/// A Steam setting's slider being held: its key, kind, track and range.
#[derive(Clone)]
pub struct SteamDrag {
    pub key: &'static str,
    pub code: u8,
    pub track: Rect,
    pub min: f32,
    pub max: f32,
    pub step: f32,
}
/// A Steam setting's menu, over the page.
#[derive(Clone)]
pub struct SteamSheet {
    pub key: &'static str,
    pub title: &'static str,
    pub kind: steam_settings::Kind,
    pub options: Vec<(String, String)>,
}
/// A Steam setting's text being typed on the on-screen keyboard.
#[derive(Clone)]
pub struct SteamText {
    pub key: &'static str,
    pub title: &'static str,
    pub kind: steam_settings::Kind,
    pub numeric: bool,
    pub value: String,
}
// What the keyboards' wide keys type
pub const DELETE: char = '\u{8}';
pub const SHIFT: char = '\u{e}';
pub const SYMBOLS: char = '\u{f}';
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    Go(View),
    Key(char),
    Back,
    Run(Action),
    Cancel,
    Close,
    Steam,
    AcceptSteam,
    RowAction(usize),
    /// forgets a known network or device
    Forget(usize),
    /// connects with the password typed
    JoinNow,
    ShowSecret,
    /// a game on the headset itself
    Install(u32),
    Uninstall(u32),
    Transfer(&'static str, u32),
    ReadAll,
    /// the answers to a question over the page
    Yes,
    No,
    /// the quick settings
    Glance,
    CloseGlance,
    /// the PC's own SteamVR dashboard, in a session
    PcDashboard,
    /// a collection of games (0: none), and the list to choose one from
    LibrarySet(usize),
    LibrarySets(bool),
    RefreshPage,
    /// A game page's tab, and the list of the other ways to play it.
    GameTab(usize),
    Ways(bool),
    Menu,
    MenuDismiss,
    DismissStore,
    LibraryTab(usize),
    LibraryVr(usize),
    LibrarySort,
    SearchTab(usize),
    ClearQuery,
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
    Cinema(bool),
    Pad(bool),
    ShowShot(usize),
    /// a setting of options.rs: its new value, its slider, its menu
    Set(usize, f32),
    Slide(usize),
    Sheet(usize),
    CloseSheet,
    /// the page's settings back to their defaults
    Defaults,
    /// VR Settings: Valve internals on or off; a key of the open section, and its new value
    VrInternals,
    /// VR Settings > Developer: keep VR running (Monado shows frames unworn, SteamVR does not go to standby)
    DevVr,
    VrSet(u16, f32),
    /// the VR Settings page shown, Advanced Settings Hide / Show, a line of the page and its value
    VrPage(u8),
    VrAdvanced(bool),
    VrPut(u8, u8, f32),
    /// Steam's own settings: a setting's key, its new value, its kind code; a slider's least, most and step;
    /// a menu to open (key, title, kind code), a choice in it, closing it; a text field and saving it;
    /// a button that runs one of a few actions.
    SteamPut(&'static str, &'static str, u8),
    SteamSlide(&'static str, u8, f32, f32, f32),
    SteamSheet(&'static str, &'static str, u8),
    SteamPick(usize),
    SteamClose,
    SteamField(&'static str, &'static str, u8, bool),
    SteamSave,
    SteamCancel,
    SteamAct(&'static str),
}
/// This panel in the room: width, distance, height over the eyes (metres), curve.
pub struct Placed(pub [f32; 4]);
impl Default for Placed {
    fn default() -> Self {
        Self([1.18, 1.15, -0.21, 0.14])
    }
}
/// The Performance and VR & My PC pages' graphs: one reading every 2 s, newest at the end, at most GRAPH_POINTS
/// (two minutes). Filled in by `Panel::record_stats` while one of those pages is open.
#[derive(Clone, Default)]
pub struct Perf {
    pub cpu: Vec<f32>,
    pub gpu: Vec<f32>,
    pub fps: Vec<f32>,
    pub ram: Vec<f32>,
    pub soc: Vec<f32>,
    pub watts: Vec<f32>,
    /// Wi-Fi quality, 0..60 standing for -90..-30 dBm.
    pub wifi: Vec<f32>,
}
impl Perf {
    fn add(v: &mut Vec<f32>, x: Option<f32>) {
        if let Some(x) = x {
            v.push(x);
            if v.len() > GRAPH_POINTS {
                v.remove(0);
            }
        }
    }
    pub fn push(&mut self, d: &crate::device::Detail, wifi_up: bool) {
        Self::add(&mut self.cpu, d.cpu);
        Self::add(&mut self.gpu, d.gpu);
        Self::add(&mut self.fps, d.fps);
        Self::add(&mut self.ram, d.ram_used);
        Self::add(&mut self.soc, d.soc_c);
        Self::add(&mut self.watts, d.watts.map(f32::abs));
        Self::add(&mut self.wifi, d.wifi_dbm.filter(|_| wifi_up).map(|dbm| (dbm + 90) as f32));
    }
}
/// A row of Home that turns sideways on its own, while the page under it scrolls up and down.
#[derive(Default, Clone, Copy)]
pub struct Shelf {
    pub pos: f32,
    pub target: f32,
    pub max: f32,
    /// Where the last paint put it on the panel (top, bottom); equal when it was not drawn.
    pub band: (i32, i32),
}
#[derive(Default)]
pub struct Panel {
    pub warning: bool,
    pub rows: Vec<Row>,
    pub wifi_rescan: bool,
    pub posts: Vec<crate::news::Post>,
    pub news_seen: u64,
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
    pub perf: Perf,
    pub ctrl_bat: [Option<u8>; 2],
    pub clock: String,
    pub status: &'static str,
    pub confirm: Option<Action>,
    pub hover: Option<Rect>,
    pub targets: Vec<(Rect, Command)>,
    pub bar_targets: Vec<(Rect, Command)>,
    pub menu: bool,
    pub library_tab: usize,
    /// All, Library, Friends, Store, Tools.
    pub search_tab: usize,
    pub library_vr: usize,
    pub library_recent: bool,
    pub library_order: Vec<usize>,
    pub home_tab: usize,
    pub game_tab: usize,
    pub ways_open: bool,
    /// The settings' list of pages goes up and down on its own; the page it was last drawn for.
    pub side: Shelf,
    pub side_view: Option<View>,
    pub vr: Vec<crate::vrsettings::Section>,
    pub vr_loaded: bool,
    pub vr_internals: bool,
    /// the developer switch "Keep VR running": the flag file the device's quest1-dev-vr watches exists
    pub dev_vr: bool,
    pub vr_live: Vec<Option<f32>>,
    pub vr_live_of: Option<usize>,
    pub vr_page: usize,
    /// The cut sent to the bridge includes the label gutter when this is true.
    pub peek: bool,
    pub vr_cache: Vec<((&'static str, &'static str), Option<f32>)>,
    pub vr_cached: bool,
    pub vr_rate: u32,
    pub vr_eye: Option<(u32, u32)>,
    /// Home's rows: the recent games, the tab's own row, the library picks.
    pub shelves: [Shelf; 4],
    pub home_friends: Vec<Row>,
    /// Installed games' size and last update (app id, bytes, unix time), newest first.
    pub updated: Vec<(u32, u64, u64)>,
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
    /// The controllers point at the stream's screen instead of being the game's gamepad.
    pub mouse: bool,
    pub picking: bool,
    /// Steam's own dashboard can be opened.
    pub steam: bool,
    pub remote_recent: Vec<(u32, String)>,
    /// Screenshots: app, file name, path.
    pub shots: Vec<(u32, String, std::path::PathBuf)>,
    /// The game the home page tells about.
    pub chosen: u32,
    /// The colour of the picture at the top of the page.
    pub tint: u32,
    pub hint: Option<(Rect, &'static str)>,
    // the page's own buttons, which the top bar draws: painted by the page itself they were under the bar
    pub(crate) page_buttons: Vec<(Icon, &'static str, Command)>,
    /// The settings' values, by their place in options.rs; None: not read, or not there.
    pub values: Vec<Option<f32>>,
    /// Settings changed and not applied yet.
    pub changed: Vec<usize>,
    /// The slider held, and its track.
    pub drag: Option<(usize, Rect)>,
    /// The setting whose menu is open.
    pub sheet: Option<usize>,
    /// Steam's own settings: a slider held, an open menu, a text being typed, a write waiting for the worker.
    pub steam_drag: Option<SteamDrag>,
    pub steam_sheet: Option<SteamSheet>,
    pub steam_text: Option<SteamText>,
    pub steam_commit: Option<crate::tasks::Task>,
    pub resetting: bool,
    pub reading: bool,
    pub about: Vec<(&'static str, String)>,
    pub placed: Placed,
    pub clock24: bool,
    /// The STEAM button opens this panel in a Steam Link VR session too, rather than the PC's dashboard.
    pub steam_here: bool,
    /// Steam's own dashboard is the one the STEAM button opens, not this panel.
    pub stock: bool,
    pub collections: crate::library::Sets,
    /// The collection shown in the library, counted from 1.
    pub library_set: usize,
    pub library_sets: bool,
    pub join: Option<Join>,
    pub shift: bool,
    pub symbols: bool,
    pub ask: Option<crate::tasks::Ask>,
    pub glance: bool,
    pub store_unavailable: bool,
    /// Steam's notifications, for the bell.
    pub notices: Vec<Row>,
}
impl Panel {
    pub(crate) fn load_style() {
        icons::load();
        fonts::load();
    }
    /// Closes what is over the page.
    pub fn close_popups(&mut self) {
        self.store_unavailable = false;
        (self.menu, self.glance, self.library_sets) = (false, false, false);
        (self.sheet, self.ask, self.join) = (None, None, None);
        (self.steam_sheet, self.steam_text, self.steam_drag) = (None, None, None);
        (self.shift, self.symbols) = (false, false);
    }
    /// Adds the latest reading to the Performance page's and VR & My PC's graphs (once per reading while open).
    pub fn record_stats(&mut self) {
        self.perf.push(&self.stats.detail, self.stats.wifi == "up");
    }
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
    /// Home's row `i`, drawn from `top` to `bottom` and `max` px wider than the page: how far it is turned.
    pub(super) fn shelf(&mut self, i: usize, band: (i32, i32), max: i32) -> i32 {
        // Only what shows counts: a row gone under the docked strip is not one to turn.
        let seen = self.clip_rect.map_or(band, |c| (band.0.max(c.1), band.1.min(c.bottom())));
        let shelf = &mut self.shelves[i];
        shelf.band = seen;
        shelf.max = max.max(0) as f32;
        shelf.target = shelf.target.clamp(0.0, shelf.max);
        shelf.pos = shelf.pos.clamp(0.0, shelf.max);
        shelf.pos.round() as i32
    }
    pub(super) fn set_scroll_max(&mut self, max_scroll: f32) -> i32 {
        self.scroll_max = max_scroll.max(0.0);
        self.scroll_target = self.scroll_target.clamp(0.0, self.scroll_max);
        self.scroll = self.scroll.clamp(0.0, self.scroll_max);
        self.scroll.round() as i32
    }
    pub fn scroll_by(&mut self, x: f32, y: f32) {
        const PX_PER_UNIT: f32 = 260.0;
        // Home goes up and down as one page; sideways turns the row under the laser, else the first one in sight.
        if self.view == View::Home && x.abs() > y.abs() {
            let shown = |s: &Shelf| s.max > 0.0 && s.band.1 - s.band.0 >= 40; // a sliver under the strip is not a row in sight
            let under = self.hover.map(|r| r.1 + r.3 / 2);
            let i = under
                .and_then(|y| self.shelves.iter().position(|s| shown(s) && s.band.0 <= y && y < s.band.1))
                .or_else(|| self.shelves.iter().position(shown));
            if let Some(shelf) = i.map(|i| &mut self.shelves[i]) {
                shelf.target = (shelf.target + x * PX_PER_UNIT).clamp(0.0, shelf.max);
            }
            return;
        }
        let delta = if y != 0.0 { -y } else { x };
        let listed = |r: Rect| r.0 >= MAIN_X && r.0 < settings::SIDE_END && r.1 >= TOPBAR_H;
        if self.settings() && self.hover.is_some_and(listed) {
            self.side.target = (self.side.target + delta * PX_PER_UNIT).clamp(0.0, self.side.max);
            return;
        }
        if delta == 0.0 {
            return;
        }
        let next = (self.scroll_target + delta * PX_PER_UNIT).max(0.0);
        self.scroll_target = if self.scroll_max > 0.0 {
            next.min(self.scroll_max)
        } else {
            next
        };
    }
    /// One frame of the page and the rows easing to where they were sent; true while any of them moves.
    pub fn tick_scroll(&mut self) -> bool {
        fn ease(pos: &mut f32, target: f32) -> bool {
            let diff = target - *pos;
            if diff.abs() < 0.5 {
                *pos = target;
                return diff != 0.0;
            }
            *pos += diff * 0.35;
            true
        }
        let mut moving = ease(&mut self.scroll, self.scroll_target);
        moving |= ease(&mut self.side.pos, self.side.target);
        for shelf in &mut self.shelves {
            moving |= ease(&mut shelf.pos, shelf.target);
        }
        moving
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
    // The bar surface is the dock's area of the panel: bring its coordinates back to the panel's.
    pub fn hit_bar(&self, x: f32, y: f32) -> Option<(Rect, Command)> {
        let (x, y) = (x + DOCK_X as f32, y + (H as i32 - DOCK_Y - BAR_H as i32) as f32);
        self.bar_targets
            .iter()
            .copied()
            .find(|(r, _)| r.contains(x, H as f32 - 1. - y))
    }
    fn surface(pixels: &mut [u8], w: u32, h: u32, draw: impl FnOnce(&Pen)) -> bool {
        if pixels.len() != (w * h * 4) as usize {
            return false;
        }
        unsafe {
            let s = cairo_image_surface_create_for_data(pixels.as_mut_ptr(), 0, w as i32, h as i32, w as i32 * 4);
            let c = cairo_create(s);
            let p = Pen::new(c);
            p.clear();
            draw(&p);
            cairo_surface_flush(s);
            let ok = cairo_status(c) == 0;
            cairo_destroy(c);
            cairo_surface_destroy(s);
            ok
        }
    }
    pub fn paint(&mut self, pixels: &mut [u8]) -> bool {
        self.covers.begin();
        let ok = Self::surface(pixels, crate::TEX_W, H, |p| {
            p.translate(crate::GUTTER as i32, 0);
            self.draw(p);
        });
        self.covers.end();
        ok
    }
    fn draw(&mut self, p: &Pen) {
        self.targets.clear();
        self.hint = None;
        self.page_buttons.clear();
        self.peek = false;
        if self.warning {
            self.warning_page(p);
            return p.cut_corners(Rect(MAIN_X, 0, MAIN_W, SURFACE), CORNER);
        }
        if self.bar_only {
            return self.dock(p, true);
        }
        p.block(Rect(MAIN_X, 0, MAIN_W, SURFACE), SURFACE2);
        self.rail(p);
        match self.view {
            View::Home => self.home_page(p),
            View::Library => self.library_page(p),
            View::Pc => self.pc_page(p),
            View::Link => self.link_page(p),
            View::Search => self.search_page(p),
            View::Game(id) => self.game_page(p, id),
            View::Store => self.store_page(p),
            View::Friends => self.friends_page(p),
            View::Profile => self.profile_page(p),
            View::StoreItem(id) => self.store_item_page(p, id),
            View::Downloads => self.downloads_page(p),
            View::News => self.news_page(p),
            View::Article(gid) => self.article_page(p, gid),
            View::Notifications => self.notifications_page(p),
            View::Shots => self.media_page(p),
            View::Shot(i) => self.shot_page(p, i),
            View::Controls
            | View::Options(_)
            | View::Wifi
            | View::Blue
            | View::Performance
            | View::Power
            | View::VrSettings
            | View::VrSection(_)
            | View::SteamSettings(_) => self.settings_page(p),
        }
        if !matches!(self.view, View::VrSettings | View::VrSection(_)) {
            self.header(p);
        }
        p.cut_corners(Rect(MAIN_X, 0, MAIN_W, SURFACE), CORNER);
        self.dock(p, false);
        self.messages(p);
        if self.store_unavailable {
            self.store_notice(p);
        } else if self.menu {
            self.menu_popup(p);
        } else if self.ask.is_some() {
            self.ask_popup(p);
        } else if self.glance {
            self.glance_popup(p);
        } else if self.library_sets && self.view == View::Library {
            self.sets_popup(p);
        }
    }
    // The dock alone in its own BAR_W x BAR_H surface, for the bar overlay that can outlive the dashboard. Both
    // surfaces can be painted in one frame, each with its own list of targets: hit_bar reads this one's.
    pub fn paint_bar(&mut self, pixels: &mut [u8]) -> bool {
        std::mem::swap(&mut self.targets, &mut self.bar_targets);
        self.targets.clear();
        let ok = Self::surface(pixels, BAR_W, BAR_H, |p| {
            p.translate(-DOCK_X, -DOCK_Y);
            self.dock(p, true);
        });
        std::mem::swap(&mut self.targets, &mut self.bar_targets);
        ok
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{activate, library::Game, memory::BYTES};

    fn paint(ui: &mut Panel) -> Vec<u8> {
        let mut px = vec![0; BYTES];
        assert!(ui.paint(&mut px));
        crate::art::wait(&mut ui.covers);
        assert!(ui.paint(&mut px));
        px
    }
    fn at(ui: &Panel, x: f32, y: f32) -> Option<Command> {
        ui.hit(x, H as f32 - 1. - y).map(|v| v.1)
    }
    fn has(ui: &Panel, cmd: Command) -> bool {
        ui.targets.iter().any(|t| t.1 == cmd)
    }
    fn pixel(px: &[u8], x: usize, y: usize) -> [u8; 4] {
        px[(y * crate::TEX_W as usize + crate::GUTTER as usize + x) * 4..][..4].try_into().unwrap()
    }
    /// Where a solid test colour lands: the first pixel of it, so a layout move does not fail the test.
    fn place_of(px: &[u8], rgb: [u8; 3]) -> Option<(usize, usize)> {
        (0..H as usize).find_map(|y| {
            (0..W as usize).find_map(|x| {
                let p = pixel(px, x, y);
                (p[..3] == rgb && p[3] == 255).then_some((x, y))
            })
        })
    }
    #[test]
    fn wrong_buffers_and_places_are_refused() {
        let mut ui = Panel::default();
        paint(&mut ui);
        assert!(ui.hit(f32::NAN, 1.).is_none());
        assert!(!ui.paint(&mut []));
        assert!(!ui.paint_bar(&mut []));
    }
    #[test]
    fn home_leads_everywhere() {
        let mut ui = Panel { steam: true, ..Default::default() };
        paint(&mut ui);
        for cmd in [
            Go(View::Home),
            Go(View::Library),
            Go(View::Link),
            Go(View::Store),
            Go(View::Friends),
            Go(View::Shots),
            Go(View::Downloads),
            Go(View::Options(crate::options::Tab::System)),
            Go(View::Power),
            Go(View::Search),
            ResetPanel,
            Go(View::Profile),
            Go(View::Notifications),
            Steam,
            Close,
        ] {
            // Steam's own dashboard is one tap further since the dock follows the captures: in Quick settings
            if cmd != Steam {
                assert!(has(&ui, cmd), "{cmd:?}");
            }
        }
        assert!(!has(&ui, AcceptSteam));
        ui.glance = true;
        paint(&mut ui);
        assert!(has(&ui, Steam), "quick settings");
        ui.glance = false;
        // nothing offers Steam's dashboard where it cannot open
        ui.steam = false;
        for view in [View::Home, View::Store, View::Friends, View::Downloads, View::Controls] {
            ui.view = view;
            ui.rows = vec![Row { title: "A".into(), detail: "Online".into(), active: true, ..Default::default() }; 3];
            paint(&mut ui);
            assert!(!has(&ui, Steam), "{view:?}");
        }
        // and the PC's games are one tap further
        ui.view = View::Link;
        paint(&mut ui);
        assert!(has(&ui, Go(View::Pc)));
    }
    #[test]
    fn play_buttons() {
        let mut ui = Panel::default();
        ui.catalog.push(Game { id: 42, pc: true, title: "Example".into(), ..Default::default() });
        // Home has no play buttons since 2026-12-15 (SteamVR's dashboard has none under its row): the game's page has them.
        for (view, x, y) in [(View::Game(42), 190., 294.)] {
            ui.view = view;
            paint(&mut ui);
            let cmd = at(&ui, x, y).unwrap();
            assert_eq!(activate(&mut ui, cmd), Some(Action::Stream(42)));
        }
        // Not on the PC any more, but on the headset
        ui.catalog[0].pc = false;
        ui.catalog[0].installed = true;
        paint(&mut ui);
        assert!(!has(&ui, Run(Action::Stream(42))));
        assert!(has(&ui, Run(Action::Start(42))));
    }
    #[test]
    fn a_games_other_ways_are_behind_the_caret() {
        let mut ui = Panel { view: View::Game(42), steam: true, ..Default::default() };
        ui.catalog.push(Game { id: 42, pc: true, vr: true, installed: true, title: "Example".into(), ..Default::default() });
        paint(&mut ui);
        assert!(has(&ui, Run(Action::StreamVr(42))) && has(&ui, Ways(true)) && !has(&ui, Uninstall(42)));
        ui.ways_open = true;
        paint(&mut ui);
        for cmd in [Run(Action::StreamVr(42)), Run(Action::Stream(42)), Run(Action::Start(42)), Uninstall(42)] {
            assert!(has(&ui, cmd), "{cmd:?}");
        }
        ui.ways_open = false;
        for tab in 0..4 {
            ui.game_tab = tab;
            paint(&mut ui);
            assert!(has(&ui, GameTab((tab + 1) % 4)));
        }
        (ui.scroll, ui.scroll_target) = (9999., 9999.); // Store Page is under the fold
        paint(&mut ui);
        assert!(has(&ui, Go(View::StoreItem(42))));
    }
    #[test]
    fn a_page_scrolled_under_the_top_bar_takes_none_of_its_clicks() {
        let row = |key: &str| Row { key: key.into(), title: "Sample".into(), time: 3, ..Default::default() };
        let mut ui = Panel { steam: true, ..Default::default() };
        ui.catalog.push(Game { id: 42, pc: true, installed: true, title: "Example".into(), ..Default::default() });
        let pages = [(View::Game(42), 0), (View::Game(42), 3), (View::StoreItem(42), 0), (View::Profile, 0)];
        for (view, tab) in pages {
            (ui.view, ui.game_tab) = (view, tab);
            ui.rows = vec![row("name"), row("option"), row("tag")];
            for at in [0., 250., 9999.] {
                (ui.scroll, ui.scroll_target) = (at, at);
                paint(&mut ui);
                for (r, cmd) in &ui.targets {
                    // the bar's own: back, the store's browser buttons, search, close and the page's buttons
                    let bars = matches!(cmd, Back | Close | RefreshPage | Steam | Go(View::Search)) && r.1 < TOPBAR_H;
                    assert!(bars || r.1 >= TOPBAR_H, "{view:?} {at}: {cmd:?} at {r:?}");
                }
            }
        }
    }
    #[test]
    fn the_line_is_about_the_game_pointed_at() {
        let mut ui = Panel::default();
        for id in [7, 8] {
            ui.catalog.push(Game { id, pc: true, title: format!("Game {id}"), ..Default::default() });
        }
        paint(&mut ui);
        // Point at the second game's card, where the panel put it.
        let card = ui
            .targets
            .iter()
            .find(|t| t.1 == Go(View::Game(8)))
            .map(|t| (t.0.0 + t.0.2 / 2, t.0.1 + t.0.3 / 2))
            .expect("the second card");
        ui.hover = ui.hit(card.0 as f32, H as f32 - 1. - card.1 as f32).map(|v| v.0);
        paint(&mut ui);
        assert_eq!(ui.chosen, 8);
        // it stays when the laser leaves the row
        ui.hover = None;
        paint(&mut ui);
        assert_eq!(ui.chosen, 8);
    }
    #[test]
    fn bar_surface() {
        let mut ui = Panel { clock: "9:25 AM".into(), ctrl_bat: [Some(50), None], ..Default::default() };
        // Both surfaces are painted in one frame: the main panel keeps its targets.
        paint(&mut ui);
        let main = ui.targets.len();
        let mut px = vec![0; (BAR_W * BAR_H * 4) as usize];
        assert!(ui.paint_bar(&mut px));
        assert_eq!(ui.targets.len(), main);
        assert!(px.chunks_exact(4).any(|px| px[3] != 0));
        assert_eq!(ui.hit_bar(383., 27.).map(|v| v.1), Some(Go(View::Home)));
        // Only the dock is drawn: no rail entries on the bar surface.
        assert!(!ui.bar_targets.iter().any(|t| t.1 == Go(View::Library)));
    }
    #[test]
    fn bar_only_shows_just_the_dock() {
        let mut ui = Panel { bar_only: true, ..Default::default() };
        let px = paint(&mut ui);
        assert!(has(&ui, Go(View::Home)));
        assert!(!has(&ui, Go(View::Library)));
        assert!(px[..DOCK_Y as usize * W as usize * 4].iter().all(|&b| b == 0));
        activate(&mut ui, Go(View::Library));
        assert!(!ui.bar_only);
    }
    #[test]
    fn the_windows_are_solid_rounded_and_cut_apart() {
        for view in [View::Home, View::Library, View::Controls, View::Downloads] {
            let mut ui = Panel { view, ..Default::default() };
            let px = paint(&mut ui);
            let alpha = |x: i32, y: i32| pixel(&px, x as usize, y as usize)[3];
            // the room: under the side menu, between it and the page, between the page and the dock
            assert_eq!(alpha(30, 590), 0, "{view:?}");
            assert_eq!(alpha(MAIN_X - 6, 300), 0, "{view:?}");
            assert_eq!(alpha(600, (SURFACE + DOCK_Y) / 2), 0, "{view:?}");
            // every window has its corners cut, and is solid
            // a 2 px radius as in the captures: the corner pixel is mostly cut, not all of it
            for (x, y) in [(MAIN_X, 0), (W as i32 - 1, 0), (W as i32 - 1, SURFACE - 1), (MAIN_X, SURFACE - 1)] {
                assert!(alpha(x, y) < 128, "{view:?} {x},{y}: {}", alpha(x, y));
            }
            assert_eq!(alpha(DOCK_X, DOCK_Y), 0, "{view:?}");
            assert_eq!(alpha(W as i32 - 3, 300), 255, "{view:?}");
            assert!(alpha(DOCK_X + 8, DOCK_Y + 25) > 200, "{view:?}");
            // the side menu is translucent: seen, but the room shows through
            assert!((100..255).contains(&alpha(RAIL_X + 3, RAIL_Y + 200)), "{view:?}");
        }
    }
    #[test]
    fn menu_is_modal() {
        let mut ui = Panel::default();
        paint(&mut ui);
        activate(&mut ui, Menu);
        paint(&mut ui);
        assert!(has(&ui, Go(View::Home)));
        assert!(has(&ui, MenuDismiss));
        // The page under the menu is not clickable.
        assert!(!has(&ui, Go(View::Wifi)));
        activate(&mut ui, MenuDismiss);
        assert!(!ui.menu);
    }
    #[test]
    fn navigation() {
        let mut ui = Panel::default();
        ui.catalog.push(Game { id: 5, title: "Demo".into(), ..Default::default() });
        paint(&mut ui);
        let cmd = at(&ui, 244., 180.).unwrap();
        assert_eq!(cmd, Go(View::Game(5)));
        activate(&mut ui, cmd);
        paint(&mut ui);
        assert!(!ui.targets.iter().any(|t| matches!(t.1, Run(Action::Start(_) | Action::Stream(_)))));
        activate(&mut ui, Back);
        assert_eq!(ui.view, View::Home);
        activate(&mut ui, Go(View::Search));
        activate(&mut ui, Key('Z'));
        paint(&mut ui);
        assert!(!ui.targets.iter().any(|t| matches!(t.1, Go(View::Game(_)))));
    }
    #[test]
    fn home_tabs_paint() {
        let row = |t: &str, d: &str| Row { title: t.into(), detail: d.into(), active: true, ..Default::default() };
        let mut ui = Panel {
            home_friends: vec![row("Alex", "Half-Life: Alyx")],
            home_recommended: vec![row("Portal 2", "-80%  ·  $1.99")],
            ..Default::default()
        };
        for tab in 0..3 {
            ui.home_tab = tab;
            paint(&mut ui);
            // The tab's pill is where the panel put it; tapping its middle chooses that tab's page.
            let pill = ui
                .targets
                .iter()
                .find(|t| t.1 == HomeTab(tab))
                .map(|t| (t.0.0 as f32 + t.0.2 as f32 / 2., t.0.1 as f32 + t.0.3 as f32 / 2.))
                .expect("the tab's pill");
            let cmd = at(&ui, pill.0, pill.1).expect("something at the pill");
            assert_eq!(cmd, HomeTab(tab));
        }
    }
    #[test]
    fn home_goes_up_and_down_and_its_rows_sideways() {
        let row = |t: &str, d: &str| Row { title: t.into(), detail: d.into(), active: true, ..Default::default() };
        let mut ui = Panel { home_tab: 1, ..Default::default() };
        ui.home_friends = (0..5).map(|i| row(&format!("F{i}"), &format!("Game {i}"))).collect();
        for id in 1..20 {
            ui.catalog.push(Game { id, pc: true, title: format!("Game {id}"), ..Default::default() });
        }
        let strip = |ui: &Panel| ui.targets.iter().find(|t| t.1 == HomeTab(1)).expect("the strip").0.1;
        paint(&mut ui);
        assert_eq!(strip(&ui), 335);
        // Sideways turns the row, the page stays.
        ui.scroll_by(1.0, 0.0);
        assert!(ui.shelves[0].target > 0.0);
        assert_eq!(ui.scroll_target, 0.0);
        // Down takes the page until the strip stays under the top bar; the body goes on under it.
        ui.scroll_by(0.0, -100.0);
        while ui.tick_scroll() {}
        paint(&mut ui);
        assert_eq!(strip(&ui), TOPBAR_H + 9);
        assert!(ui.shelves[1].max > 0.0, "the friends playing");
        // Nothing of the page reaches under the dock or over the bar.
        let page = |t: &&(Rect, Command)| matches!(t.1, Go(View::Friends)) && t.0.0 >= LEFT;
        assert!(ui.targets.iter().filter(page).any(|t| t.0.1 > TOPBAR_H + 58));
        assert!(!ui.targets.iter().any(|t| t.1 == Go(View::Game(1))), "the recent games are gone above");
    }
    #[test]
    fn search_tabs_narrow_it_and_the_disc_clears_it() {
        let mut ui = Panel { view: View::Search, query: "game".into(), ..Default::default() };
        ui.catalog.push(Game { id: 7, title: "Game 7".into(), ..Default::default() });
        paint(&mut ui);
        assert!(has(&ui, Go(View::Game(7))) && has(&ui, ClearQuery));
        activate(&mut ui, SearchTab(2));
        paint(&mut ui);
        assert!(!has(&ui, Go(View::Game(7))), "friends only");
        activate(&mut ui, ClearQuery);
        paint(&mut ui);
        assert!(ui.query.is_empty() && !has(&ui, ClearQuery));
    }
    #[test]
    fn steams_settings_pages_are_all_reachable_and_the_list_scrolls_alone() {
        let mut ui = Panel { view: View::Controls, steam: true, ..Default::default() };
        paint(&mut ui);
        let entry = *ui.targets.iter().find(|t| t.1 == Go(View::SteamSettings(2))).expect("Storage");
        assert!(!has(&ui, Go(View::Performance)), "further down the list");
        ui.hover = Some(entry.0);
        ui.scroll_by(0.0, -100.0);
        assert!(ui.side.target > 0.0 && ui.scroll_target == 0.0);
        while ui.tick_scroll() {}
        paint(&mut ui);
        assert!(has(&ui, Go(View::Performance)));
        activate(&mut ui, Go(View::SteamSettings(21)));
        paint(&mut ui);
        assert!(has(&ui, Go(View::SteamSettings(21))), "its own entry in sight");
    }
    #[test]
    fn library_filters_and_steps_through_its_tabs() {
        let mut ui = Panel { view: View::Library, library_tab: 1, ..Default::default() };
        paint(&mut ui);
        assert!(has(&ui, LibraryVr(1)));
        let at = |x: i32| ui.targets.iter().find(|t| t.0.0 == x && t.0.2 == 32).map(|t| t.1);
        assert_eq!((at(LEFT), at(965)), (Some(LibraryTab(0)), Some(LibraryTab(2))));
    }
    #[test]
    fn downloads_can_be_paused_started_and_cleared() {
        let row = |key: &str, app| Row { key: key.into(), app, active: key == "active", title: format!("G{app}"), ..Default::default() };
        let mut ui = Panel { view: View::Downloads, ..Default::default() };
        ui.rows = vec![row("active", 1), row("queued", 2), row("done", 3)];
        paint(&mut ui);
        assert!(has(&ui, Transfer("pause", 0)) && has(&ui, Transfer("now", 2)) && has(&ui, Transfer("clear", 0)));
    }
    #[test]
    fn a_row_scrolled_away_does_not_turn() {
        let mut ui = Panel { home_tab: 2, ..Default::default() };
        ui.home_recommended = vec![Row::default(); 12];
        ui.catalog = (1..20).map(|id| Game { id, ..Default::default() }).collect();
        (ui.scroll, ui.scroll_target) = (9999., 9999.);
        paint(&mut ui);
        ui.hover = None;
        ui.scroll_by(1.0, 0.0);
        assert!(ui.shelves[1].target > 0.0 || ui.shelves[2].target > 0.0, "a row in sight turns");
        assert_eq!(ui.shelves[0].target, 0.0, "the recent games, gone above");
    }
    #[test]
    fn home_chevrons_step_through_the_tabs() {
        let mut ui = Panel::default();
        for (tab, back, on) in [(0, 0, 1), (1, 0, 2), (2, 1, 2)] {
            ui.home_tab = tab;
            paint(&mut ui);
            let at = |x: i32| ui.targets.iter().find(|t| t.0.0 == x && t.0.2 == 32).map(|t| t.1);
            assert_eq!(at(LEFT), Some(HomeTab(back)));
            assert_eq!(at(965), Some(HomeTab(on)));
        }
    }
    #[test]
    fn a_screenshot_goes_back_to_media() {
        let mut ui = Panel::default();
        activate(&mut ui, Go(View::Shots));
        ui.shots = vec![(1, "a".into(), "/nonexistent/a".into()), (1, "b".into(), "/nonexistent/b".into())];
        activate(&mut ui, Go(View::Shot(0)));
        paint(&mut ui);
        assert!(has(&ui, ShowShot(1)));
        activate(&mut ui, ShowShot(1));
        assert_eq!(ui.view, View::Shot(1));
        activate(&mut ui, Back);
        assert_eq!(ui.view, View::Shots);
    }
    #[test]
    fn avatars_are_painted() {
        let (green, red) = (crate::art::test_png("me", 0x00ff00), crate::art::test_png("friend", 0xff0000));
        let mut ui = Panel { avatar: Some(green.clone()), view: View::Friends, ..Default::default() };
        ui.rows = vec![Row {
            title: "Friend".into(),
            detail: "Online".into(),
            key: red.to_string_lossy().into_owned(),
            active: true,
            ..Default::default()
        }];
        let px = paint(&mut ui);
        // The rail has no avatar since 2026-12-15 (the screenshots of Steam Link VR have none); the list and the
        // profile pane carry the avatar art.
        let list = place_of(&px, [0, 0, 255]).expect("an avatar in the content");
        assert!(list.0 > 80, "content avatar at {list:?}");
        let _ = std::fs::remove_file(green);
        let _ = std::fs::remove_file(red);
    }
    #[test]
    fn a_pages_buttons_are_in_the_top_bar_and_not_under_the_search_field() {
        let mut ui = Panel::default();
        ui.view = View::Options(crate::options::Tab::System);
        ui.values = crate::options::OPTIONS.iter().map(|o| Some(if o.default.is_nan() { 0. } else { o.default })).collect();
        let px = paint(&mut ui);
        let of = |cmd| ui.targets.iter().find(|t| t.1 == cmd).unwrap().0;
        let (button, search) = (of(Command::Defaults), of(Command::Go(View::Search)));
        assert!(search.right() <= button.0);
        // and it is seen: its face is Steam's button grey, not the bar (BGRA or RGBA, the grey differs from the bar)
        let face = pixel(&px, button.0 as usize + 6, button.1 as usize + 4);
        assert!(face[..3].iter().all(|&v| v > 0x20), "{face:?}");
    }
    #[test]
    fn nothing_is_clickable_outside_the_panel() {
        let mut ui = Panel::default();
        for id in 1..60 {
            ui.catalog.push(Game { id, pc: true, title: format!("Game {id}"), ..Default::default() });
        }
        use crate::options::Tab;
        let all = [Tab::Display, Tab::Room, Tab::Input, Tab::Sound, Tab::Theater, Tab::Stream, Tab::System];
        ui.values = crate::options::OPTIONS.iter().map(|o| Some(if o.default.is_nan() { 0. } else { o.default })).collect();
        let pages = [View::Home, View::Library, View::Pc, View::Search, View::Link, View::Power, View::Controls];
        for view in pages.into_iter().chain(all.map(View::Options)) {
            ui.view = view;
            ui.reset_scroll();
            paint(&mut ui);
            for (r, cmd) in &ui.targets {
                let inside = r.0 >= 0 && r.1 >= 0 && r.right() <= W as i32 && r.bottom() <= H as i32;
                // the rail is a window of its own, left of the page, and may run lower than it
                let rail = r.right() <= MAIN_X;
                assert!(inside && (rail || r.bottom() <= SURFACE || r.1 >= DOCK_Y), "{view:?} {cmd:?} {r:?}");
            }
        }
    }
    #[test]
    fn questions_and_popups_are_modal() {
        use crate::tasks::{Ask, Task};
        let mut ui = Panel { view: View::Wifi, ..Default::default() };
        let row = |name: &str, detail: &str, saved: &str| Row {
            title: name.into(),
            detail: detail.into(),
            key: name.into(),
            saved: saved.into(),
            ..Default::default()
        };
        ui.rows = vec![row("Known", "WPA2", "id"), row("New", "WPA2", ""), row("Open", "Open", "")];
        paint(&mut ui);
        assert!(has(&ui, Forget(0)) && !has(&ui, Forget(1)));
        // a known or an open network connects at once, a new one asks its password first
        assert!(matches!(crate::begin(&mut ui, RowAction(0)), Some(Task::Wifi { .. })));
        assert!(matches!(crate::begin(&mut ui, RowAction(2)), Some(Task::Wifi { .. })));
        assert_eq!(crate::begin(&mut ui, RowAction(1)), None);
        for c in "Pass".chars().chain([DELETE]).chain("s word<".chars()) {
            activate(&mut ui, Key(c));
        }
        assert_eq!(ui.join.as_ref().unwrap().secret.0, "Pass word<");
        assert!(ui.query.is_empty());
        paint(&mut ui);
        assert!(has(&ui, JoinNow) && has(&ui, Key(SHIFT)) && !has(&ui, RowAction(0)));
        // Back leaves the password, not the page
        activate(&mut ui, Back);
        assert!(ui.join.is_none() && ui.view == View::Wifi);
        // forgetting is asked again
        assert_eq!(crate::begin(&mut ui, Forget(0)), None);
        paint(&mut ui);
        assert!(has(&ui, Yes) && has(&ui, No) && !has(&ui, RowAction(0)));
        assert_eq!(crate::begin(&mut ui, Yes), Some(Task::ForgetWifi("id".into())));
        assert!(ui.ask.is_none());
        let task = Task::Uninstall(5);
        ui.ask = Some(Ask { title: "A".into(), text: "B".into(), yes: "Uninstall", danger: true, task });
        activate(&mut ui, No);
        assert!(ui.ask.is_none());
        activate(&mut ui, Glance);
        paint(&mut ui);
        assert!(has(&ui, CloseGlance) && has(&ui, Go(View::Blue)) && !has(&ui, RowAction(0)));
        activate(&mut ui, Go(View::Blue));
        assert!(!ui.glance);
    }
    #[test]
    fn a_collection_filters_the_library() {
        let mut ui = Panel { view: View::Library, ..Default::default() };
        for id in [7, 8] {
            ui.catalog.push(Game { id, title: format!("Game {id}"), ..Default::default() });
        }
        ui.collections = vec![("Fav".into(), vec![8])];
        paint(&mut ui);
        assert!(has(&ui, LibrarySets(true)) && has(&ui, Go(View::Game(7))));
        activate(&mut ui, LibrarySet(1));
        paint(&mut ui);
        assert!(!has(&ui, Go(View::Game(7))) && has(&ui, Go(View::Game(8))));
        ui.view = View::Game(8);
        paint(&mut ui);
        assert!(has(&ui, Install(8)) && !has(&ui, Uninstall(8)));
        ui.catalog[1].installed = true;
        ui.ways_open = true; // installed: playing it is the button, removing it is in the caret's list
        paint(&mut ui);
        assert!(has(&ui, Uninstall(8)) && !has(&ui, Install(8)));
    }
    #[test]
    fn a_pc_game_is_played_both_ways() {
        let game = |vr, vr_only| crate::library::Game { id: 5, pc: true, vr, vr_only, ..Default::default() };
        let actions = |g: &crate::library::Game| games::ways(g).into_iter().map(|w| w.3).collect::<Vec<_>>();
        assert_eq!(actions(&game(false, false)), [Action::Stream(5)]);
        assert_eq!(actions(&game(true, false)), [Action::StreamVr(5), Action::Stream(5)]);
        assert_eq!(actions(&game(true, true)), [Action::StreamVr(5)]);
        let mut ui = Panel { catalog: vec![game(true, true)], ..Default::default() };
        // the desktop is pointed at, a game has a gamepad
        activate(&mut ui, Run(Action::Desktop));
        assert!(ui.mouse);
        let play = ui.play(5);
        assert_eq!(activate(&mut ui, play), Some(Action::StreamVr(5)));
        assert!(!ui.mouse);
        // in SteamVR a VR game starts, a flat one does not
        ui.vr_stream_active = true;
        assert_eq!(activate(&mut ui, Run(Action::StreamVr(5))), Some(Action::StreamVr(5)));
        assert_eq!(activate(&mut ui, Run(Action::Stream(5))), None);
    }
    #[test]
    fn vr_general_reads_resolution_and_only_offers_supported_writes() {
        let mut ui = Panel { view: View::VrSettings, ..Default::default() };
        ui.vr_sample(false);
        paint(&mut ui);
        assert_eq!(at(&ui, 110., 20.), Some(VrPage(0)));
        assert_eq!(at(&ui, 220., 506.), Some(VrAdvanced(true)));
        assert_eq!(at(&ui, 830., 132.), None);
        assert_eq!(at(&ui, 650., 176.), None);
        assert_eq!(at(&ui, 654., 232.), Some(VrPut(0, 3, 0.)));
        assert_eq!(at(&ui, 809., 232.), Some(VrPut(0, 3, 1.)));
        assert!(!has(&ui, VrPut(0, 7, 1.)));
        ui.vr_sample(true);
        paint(&mut ui);
        assert!(has(&ui, VrPut(0, 7, 1.)));
        ui.vr_page = 2;
        paint(&mut ui);
        assert!(!ui.targets.iter().any(|t| matches!(t.1, VrPut(..))));
    }

    #[test]
    fn system_uses_the_steam_language_picker_and_a_local_clock() {
        use crate::options::{self, Own, Store, Tab};
        let mut ui = Panel { view: View::Options(Tab::System), ..Default::default() };
        let clock = options::index(Store::Own(Own::Clock24)).unwrap();
        let lang = SteamSheet("_language", "Steam language", steam_settings::Kind::Str.code());
        paint(&mut ui);
        assert!(has(&ui, Set(clock, 1.)) && !has(&ui, lang));
        let options: Vec<_> = (0..32).map(|i| serde_json::json!({"label": format!("Lang {i}"), "data": i})).collect();
        ui.steam_set_row("_language", "1");
        ui.steam_set_row("@languages", &serde_json::to_string(&options).unwrap());
        ui.steam_set_row("@check", "1");
        paint(&mut ui);
        assert_eq!(at(&ui, 800., 95.), Some(lang));
        assert!(has(&ui, SteamPut("_check_updates", "1", 0)));
        activate(&mut ui, lang);
        paint(&mut ui);
        assert!(has(&ui, SteamPick(31)));
        assert!(!has(&ui, Set(clock, 1.)));
        for (r, cmd) in &ui.targets {
            if matches!(cmd, SteamPick(_)) {
                assert!(r.1 >= TOPBAR_H && r.bottom() <= SURFACE);
            }
        }
    }

    #[test]
    fn pc_stream_actions_and_preset_hits_follow_the_session() {
        let mut ui = Panel { view: View::Link, ..Default::default() };
        paint(&mut ui);
        assert_eq!(at(&ui, 680., 132.), Some(Run(Action::Desktop)));
        assert_eq!(at(&ui, 880., 132.), Some(Run(Action::VrStream)));
        assert_eq!(at(&ui, 932., 52.), Some(Go(View::Performance)));
        for i in 0..3 {
            let x = 635. + i as f32 * 141.;
            assert_eq!(at(&ui, x, 310.), Some(SelectScreen(i)));
            assert_eq!(at(&ui, x, 360.), Some(ScreenConnect(i)));
        }
        ui.stream_active = true;
        paint(&mut ui);
        assert!(has(&ui, TheaterFocus) && has(&ui, Run(Action::StopStream)));
        assert!(!has(&ui, ScreenConnect(0)));
        ui.vr_stream_active = true;
        paint(&mut ui);
        assert!(has(&ui, PcDashboard) && has(&ui, Run(Action::StopVrStream)));
        assert!(!has(&ui, Run(Action::Desktop)));
        assert_eq!(at(&ui, 635., 360.), Some(SelectScreen(0)));
    }

    #[test]
    fn performance_history_is_two_minutes_and_skips_missing_readings() {
        let mut ui = Panel::default();
        for i in 0..70 {
            ui.stats.detail = crate::device::Detail {
                cpu: Some(i as f32),
                gpu: None,
                wifi_dbm: Some(-52),
                ..Default::default()
            };
            ui.stats.wifi = if i % 2 == 0 { "up".into() } else { "off".into() };
            ui.record_stats();
        }
        // 70 readings kept as the last 60 (GRAPH_POINTS), the missing GPU left out, Wi-Fi only while up
        assert_eq!(ui.perf.cpu.len(), GRAPH_POINTS);
        assert_eq!(ui.perf.cpu[0], 10.);
        assert_eq!(ui.perf.cpu[GRAPH_POINTS - 1], 69.);
        assert!(ui.perf.gpu.is_empty());
        assert_eq!(ui.perf.wifi.len(), 35);
        assert!(ui.perf.wifi.iter().all(|v| *v == 38.));
    }
}
