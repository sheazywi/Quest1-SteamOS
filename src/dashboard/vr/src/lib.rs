//! q1-panel: the headset's VR dashboard. `ui/` lays out the pages with Cairo, `gpu.rs` uploads
//! the finished page to a Vulkan image and hands it to the compositor bridge, `device.rs`
//! samples status and performs actions on the headset, and this module runs the main loop,
//! turning input into commands and jobs.
mod art;
#[path = "../../src/device.rs"]
mod device;
mod gpu;
mod library;
mod memory;
mod mirror;
mod news;
mod options;
mod pages_cache;
#[cfg(test)]
mod preview;
mod sound;
mod tasks;
mod ui;
mod vrsettings;
use device::Action;
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tasks::{Ask, Outcome, Secret, Task};
use ui::{Command, Panel, Row, View};
/// Visible page width in pixels.
const W: u32 = 1024;
/// Left texture margin in pixels: the rail slides into it when opened (the page itself stays
/// fixed in place).
const GUTTER: u32 = 160;
/// Full texture width: visible page plus the left gutter.
const TEX_W: u32 = W + GUTTER;
/// Panel height in pixels.
const H: u32 = 608;
/// Vulkan result type used across the renderer and frame allocation.
type Result<T> = std::result::Result<T, ash::vk::Result>;
/// The bridge C API implemented in the quest1 SteamVR driver / compositor side.
unsafe extern "C" {
    fn next_event(x: *mut f32, y: *mut f32) -> i32;
    fn show(w: u32, h: u32, layout: *const ui::Layout) -> bool;
    fn panel_layout(open: bool, link: bool);
    fn visible() -> bool;
    fn grabbing() -> bool;
    fn grab_hot() -> bool;
    fn frame_tick(period_ns: *mut i64) -> i64;
    fn frame_wait(deadline_ns: i64);
    fn panel_wait(ms: u32);
    fn dashboard_action(stock: bool) -> bool;
    fn steam_requested() -> bool;
    fn game_running() -> bool;
    fn controller_batteries(left: *mut f32, right: *mut f32);
    fn bar_active() -> bool;
    fn bar_submit(pixels: *const u8, w: u32, h: u32) -> bool;
    fn quick_show();
    fn stream_active() -> bool;
    fn vr_stream_active() -> bool;
    fn perf_stats(out: *mut f32) -> bool;
    fn steam_available() -> bool;
    fn theater_recenter();
    fn quick_reset();
    fn theater_cinema(enable: bool);
    fn theater_pad(on: bool);
    fn theater_config(width: f32, dist: f32, curv: f32);
    fn theater_focus();
    fn pc_dashboard_toggle() -> bool;
    fn steam_here(on: bool);
    fn stock_dashboard_mode(on: bool);
    fn panel_config(width: f32, dist: f32, height: f32, curve: f32, place: bool);
    fn tzset();
    fn time(t: *mut i64) -> i64;
    fn localtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm;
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
    tm_zone: *const std::ffi::c_char,
}
fn clock(h24: bool) -> String {
    let mut now = 0i64;
    unsafe { time(&mut now) };
    clock_of(now, h24)
}
/// A time of day on the 12 h clock, "4:31 PM".
pub(crate) fn clock_at(t: i64) -> String {
    clock_of(t, false)
}
fn clock_of(now: i64, h24: bool) -> String {
    let mut tm = Tm::default();
    // the zone is a setting of ours: tzset sees a changed /etc/localtime, localtime_r does not
    if unsafe {
        tzset();
        localtime_r(&now, &mut tm)
    }
    .is_null()
    {
        return String::new();
    }
    if h24 {
        return format!("{}:{:02}", tm.tm_hour, tm.tm_min);
    }
    let hour = match tm.tm_hour % 12 {
        0 => 12,
        h => h,
    };
    format!(
        "{hour}:{:02} {}",
        tm.tm_min,
        if tm.tm_hour < 12 { "AM" } else { "PM" }
    )
}
// Pinned PC apps ("+ Add app" in the Remote PC view): id and title, one per line, so the row survives a panel
// restart. The panel runs as the Steam user; an unwritable home only costs the pins.
fn pins_path() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/steamos".into());
    std::path::PathBuf::from(home).join(".config/q1-panel/pinned.tsv")
}
/// Reads the pinned PC apps, at most 6.
fn pins_load() -> Vec<(u32, String)> {
    let mut list = Vec::new();
    if let Ok(text) = std::fs::read_to_string(pins_path()) {
        for line in text.lines().take(6) {
            let Some((id, name)) = line.split_once('\t') else {
                continue;
            };
            if let Ok(id) = id.parse::<u32>() {
                if !name.trim().is_empty() {
                    list.push((id, name.trim().to_owned()));
                }
            }
        }
    }
    list
}
/// Developer switch (2026-12-15): `/run/quest1-devvr/on` is watched by the device's quest1-dev-vr
/// (device/holo-dev-vr.sh), which restarts Monado with QUEST1_IGNORE_PROX=1 and SteamVR with no standby
/// pause. The folder is on /run (tmpfs): the switch is off after every boot, so it can never strand a
/// headset that someone wears again.
const DEV_VR_DIR: &str = "/run/quest1-devvr";
fn dev_vr_on() -> bool {
    std::path::Path::new(DEV_VR_DIR).join("on").exists()
}
/// Sets the flag; returns the state that is true afterwards (the folder is made by the device script).
fn dev_vr_set(on: bool) -> bool {
    let flag = std::path::Path::new(DEV_VR_DIR).join("on");
    if on {
        let _ = std::fs::write(&flag, b"1");
    } else {
        let _ = std::fs::remove_file(&flag);
    }
    flag.exists()
}
/// Writes the pinned PC apps back to disk (best effort).
fn pins_save(list: &[(u32, String)]) {
    let path = pins_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let body: String = list
        .iter()
        .map(|(id, name)| format!("{id}\t{}\n", name.replace('\t', " ")))
        .collect();
    let _ = std::fs::write(path, body);
}
/// Refreshes the dock's controller batteries and clock; true when either changed.
fn dock(ui: &mut Panel) -> bool {
    let mut left = -1.;
    let mut right = -1.;
    unsafe { controller_batteries(&mut left, &mut right) };
    let pct = |v: f32| (0. ..=1.).contains(&v).then(|| (v * 100.).round() as u8);
    let batteries = [pct(left), pct(right)];
    let clock = clock(ui.clock24);
    let changed = batteries != ui.ctrl_bat || clock != ui.clock;
    ui.ctrl_bat = batteries;
    ui.clock = clock;
    changed
}
/// The volume keys, done at once on their own.
fn quiet_press(command: Command) -> bool {
    let Command::Run(a) = command else {
        return false;
    };
    if quiet(a) {
        let _ = thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || device::perform(a));
    }
    quiet(a)
}
/// Actions that need no answer and can be repeated quickly.
fn quiet(action: Action) -> bool {
    matches!(action, Action::Volume(_) | Action::Mute)
}
/// The sound an accepted click plays, or none when Steam's UI sounds are off. A sound is never played twice for one
/// click: each target has one sound and one press is handled once.
fn click_sound(ui: &Panel, sound: Option<sound::Sound>, accepted: bool) -> Option<sound::Sound> {
    (accepted && ui.ui_sounds != Some(false))
        .then_some(sound)
        .flatten()
}
fn play_click(ui: &Panel, sound: Option<sound::Sound>, accepted: bool) {
    if let Some(sound) = click_sound(ui, sound, accepted) {
        sound::play(sound);
    }
}
/// Why a game did not start on the PC: Steam's k_ERemoteClientLaunch codes.
fn refusal(code: u8) -> &'static str {
    match code {
        3 | 13 => "Your PC asks something on its own screen first",
        5 => "Accept the game's licence on your PC, then try again",
        9 => "Another game is running on your PC: close it first",
        10 => "Your PC is still downloading this game",
        14 | 29 => "Your PC refused: allow Remote Play for this headset",
        18 => "Your PC is locked: unlock it first",
        22 | 23 | 30 => "Your PC is busy with another stream",
        31 => "The cloud save and the PC's differ: choose one on your PC",
        _ => "Your PC does not answer. Is Steam running on it?",
    }
}
/// Applies a UI command to the panel state. Returns an `Action` for the device when the
/// command runs immediately on the headset; most commands only change panel state.
fn activate(ui: &mut Panel, command: Command) -> Option<Action> {
    let confirm = ui.confirm.take();
    let resetting = std::mem::take(&mut ui.resetting);
    ui.status = "";
    // The quick bar only covers the dock: anything that opens a page or the menu
    // first brings the full dashboard back.
    if matches!(
        command,
        Command::Go(_) | Command::Menu | Command::Glance | Command::Steam
    ) {
        ui.bar_only = false;
    }
    match command {
        Command::Steam => {
            ui.warning = true;
            ui.menu = false;
            ui.hover = None
        }
        Command::Cancel => {
            ui.warning = false;
            ui.hover = None
        }
        Command::Menu => {
            let open = !ui.menu;
            ui.close_popups();
            ui.menu = open;
            ui.hover = None;
        }
        Command::DismissStore => ui.store_unavailable = false,
        Command::MenuDismiss => ui.menu = false,
        Command::LibraryTab(tab) => {
            ui.library_tab = tab.min(5);
            ui.library_set = 0;
            ui.library_sets = false;
            ui.reset_scroll()
        }
        Command::LibraryVr(vr) => {
            ui.library_vr = vr % 3;
            ui.reset_scroll()
        }
        Command::SearchTab(tab) => {
            ui.search_tab = tab;
            ui.hover = None;
            ui.reset_scroll()
        }
        Command::ClearQuery => {
            ui.query.clear();
            ui.hover = None;
            ui.reset_scroll()
        }
        Command::LibrarySort => {
            ui.library_recent = !ui.library_recent;
            ui.reset_scroll()
        }
        Command::GameTab(tab) => {
            ui.game_tab = tab % 4;
            ui.ways_open = false;
            ui.reset_scroll()
        }
        Command::Ways(open) => ui.ways_open = open,
        Command::HomeTab(tab) => {
            ui.home_tab = tab % 3;
            if ui.home_tab == 0 {
                ui.news_seen = ui.posts.iter().map(|p| p.time).max().unwrap_or(0);
            }
            ui.shelves[1] = Default::default();
            ui.hover = None
        }
        Command::SelectFriend(idx) => {
            ui.selected_friend = idx;
            ui.hover = None
        }
        Command::FriendsFilter(f) => {
            ui.friends_filter = f % 3;
            ui.selected_friend = 0;
            ui.reset_scroll();
            ui.hover = None
        }
        Command::TheaterSize(delta) => {
            let w = (ui.theater_w() + delta as f32 * 0.25).clamp(1.75, 4.75);
            ui.theater_width = w;
            ui.theater_dist = ui.theater_d();
            ui.theater_curve = ui.theater_c();
            ui.status = "";
        }
        Command::TheaterDist(delta) => {
            let d = (ui.theater_d() + delta as f32 * 0.2).clamp(1.6, 4.0);
            ui.theater_width = ui.theater_w();
            ui.theater_dist = d;
            ui.theater_curve = ui.theater_c();
            ui.status = "";
        }
        Command::TheaterCurve(delta) => {
            let c = (ui.theater_c() + delta as f32 * 0.06).clamp(0.0, 0.54);
            ui.theater_width = ui.theater_w();
            ui.theater_dist = ui.theater_d();
            ui.theater_curve = c;
            ui.status = "";
        }
        Command::SelectScreen(idx) => {
            ui.active_screen = idx % 3;
            (_, ui.theater_width, ui.theater_dist, ui.theater_curve) =
                ui::SCREENS[ui.active_screen];
            ui.status = "Screen changed";
        }
        // "Connect" on a display: choose that screen and stream the PC desktop onto it. Outside a Steam Link VR
        // session (there the PC renders the scene itself, so there is no screen of ours to fill).
        Command::ScreenConnect(idx) => {
            ui.active_screen = idx % 3;
            (_, ui.theater_width, ui.theater_dist, ui.theater_curve) =
                ui::SCREENS[ui.active_screen];
            if ui.vr_stream_active {
                ui.status = "Kept for the next time: Steam Link VR draws its own screen";
            } else if ui.stream_active {
                // already connected: the running stream moves to this screen
                ui.status = "Screen changed";
            } else {
                ui.active_stream_name = "PC Desktop".into();
                ui.status = "Connecting to your PC…";
                ui.mouse = true;
                return Some(Action::Desktop);
            }
        }
        Command::ResetPanel => {
            ui.status = "Panel moved in front of you";
            ui.picking = false;
        }
        Command::PickApp(on) => {
            ui.picking = on;
            ui.reset_scroll();
            ui.hover = None;
        }
        Command::TheaterRecenter => {
            ui.status = "Screen moved in front of you";
        }
        Command::Cinema(on) => {
            ui.cinema_off = !on;
            ui.status = if on {
                "The screen is in the cinema"
            } else {
                "The screen is in your room"
            };
        }
        Command::Pad(on) => {
            ui.mouse = !on;
            ui.status = if on {
                "Your controllers are the gamepad"
            } else {
                "Your controllers point at the screen"
            };
        }
        Command::TheaterFocus => {
            ui.menu = false;
            ui.status = "";
        }
        Command::JoinNow => ui.status = "",
        Command::ShowSecret => {
            if let Some(join) = &mut ui.join {
                join.shown = !join.shown;
            }
        }
        Command::No => ui.ask = None,
        Command::Glance => {
            ui.close_popups();
            ui.glance = true;
            ui.hover = None
        }
        Command::CloseGlance => {
            ui.glance = false;
            ui.hover = None
        }
        Command::LibrarySets(open) => {
            ui.library_sets = open;
            ui.hover = None
        }
        Command::LibrarySet(n) => {
            ui.library_tab = if n == 0 { 0 } else { 3 };
            ui.library_set = n;
            ui.library_sets = false;
            ui.reset_scroll()
        }
        Command::Go(View::Store) if ui.vr_stream_active => {
            ui.close_popups();
            ui.store_unavailable = true;
        }
        Command::Go(v) => {
            if v == View::VrSettings {
                ui.vr_cached = false;
            }
            ui.close_popups();
            ui.picking = false;
            ui.ways_open = false;
            if ui.view != v {
                ui.game_tab = 0;
                if ui.history.len() >= 16 {
                    ui.history.remove(0);
                }
                ui.history.push((ui.view, ui.scroll_target));
                // the Performance page and VR & My PC's graphs start again when either is opened from elsewhere
                if matches!(v, View::Performance | View::Link | View::Pc)
                    && !matches!(ui.view, View::Performance | View::Link | View::Pc)
                {
                    ui.perf = ui::Perf::default();
                }
                ui.view = v;
                ui.reset_scroll();
                // The pointer still rests on the same rail row after navigation.
                // Clearing it shrinks the overlay until the next motion event.
                ui.hover = ui.rail_hover();
            }
        }
        Command::Back => {
            // out of a password, a question or a menu first
            let held = ui.store_unavailable
                || ui.menu
                || ui.join.is_some()
                || ui.ask.is_some()
                || ui.glance
                || ui.library_sets
                || ui.steam_sheet.is_some()
                || ui.steam_text.is_some();
            ui.close_popups();
            if held {
            } else if ui.quick {
                // Back on the quick panel leaves it for the Rust dashboard.
                ui.quick_back = true;
            } else {
                let (view, scroll) = ui.history.pop().unwrap_or((View::default(), 0.0));
                ui.view = view;
                ui.scroll = scroll;
                ui.scroll_target = scroll;
                ui.scroll_max = 0.0;
            }
            ui.hover = None
        }
        // from one screenshot to the next: Back still leaves for the list
        Command::ShowShot(i) => {
            ui.view = View::Shot(i);
            ui.hover = None
        }
        Command::Set(i, v) => {
            ui.sheet = None;
            ui.set_value(i, v)
        }
        Command::Sheet(i) => {
            ui.sheet = Some(i);
            ui.hover = None
        }
        Command::CloseSheet => {
            ui.sheet = None;
            ui.hover = None
        }
        Command::Defaults if resetting => {
            for i in options::of(ui.view.tab().unwrap_or_default()) {
                let v = options::OPTIONS[i].default;
                if !v.is_nan() && ui.value(i).is_some() {
                    ui.set_value(i, v);
                }
            }
            ui.status = "This page is back to its defaults"
        }
        Command::Defaults => ui.resetting = true,
        Command::VrInternals => {
            ui.vr_internals = !ui.vr_internals;
            ui.reset_scroll()
        }
        Command::DevVr => {
            ui.dev_vr = dev_vr_set(!dev_vr_on());
            ui.status = if ui.dev_vr {
                "VR stays on: Monado and SteamVR restart, the panels stay lit (turns itself off in 2 hours)"
            } else {
                "VR is back to normal: it sleeps when the headset is taken off"
            }
        }
        Command::VrSet(key, v) => ui.vr_apply(key as usize, v),
        Command::VrPage(n) => {
            ui.dev_vr = dev_vr_on();
            ui.vr_page = n as usize;
            ui.view = View::VrSettings;
            ui.reset_scroll()
        }
        Command::VrAdvanced(on) => ui.vr_advanced(on),
        Command::VrPut(page, line, v) => ui.vr_put(page as usize, line as usize, v),
        Command::SteamSheet(key, title, code) => {
            let options = ui::steam_settings::options_of(key, &ui.rows);
            if !options.is_empty() {
                ui.steam_sheet = Some(ui::SteamSheet {
                    key,
                    title,
                    kind: ui::steam_settings::Kind::of(code),
                    options,
                });
                ui.steam_drag = None;
            }
            ui.hover = None;
        }
        Command::SteamClose => {
            ui.steam_sheet = None;
            ui.hover = None;
        }
        Command::SteamField(key, title, code, numeric) => {
            let mut raw = ui
                .rows
                .iter()
                .find(|r| r.key == key)
                .map(|r| r.detail.clone())
                .unwrap_or_default();
            if key == "download_throttle_rate"
                && ui::steam_settings::get(&ui.rows, "download_rate_bits_per_s") != Some("1")
            {
                raw = raw
                    .parse::<i64>()
                    .map(|v| (v / 8).to_string())
                    .unwrap_or(raw);
            }
            ui.steam_text = Some(ui::SteamText {
                key,
                title,
                kind: ui::steam_settings::Kind::of(code),
                numeric,
                value: if raw == "—" { String::new() } else { raw },
            });
            ui.steam_sheet = None;
            ui.hover = None;
            ui.reset_scroll();
        }
        Command::SteamCancel => {
            ui.steam_text = None;
            ui.hover = None;
        }
        Command::Key(ui::SHIFT) => ui.shift = !ui.shift,
        Command::Key(ui::SYMBOLS) => ui.symbols = !ui.symbols,
        // a Steam setting's text is typed on the keyboard first
        Command::Key(c) if ui.steam_text.is_some() => {
            if let Some(t) = ui.steam_text.as_mut() {
                if c == ui::DELETE {
                    t.value.pop();
                } else if t.numeric {
                    if c.is_ascii_digit() && t.value.len() < 9 {
                        t.value.push(c);
                    }
                } else if (c.is_ascii_graphic() || c == ' ') && t.value.len() < 240 {
                    t.value.push(c);
                }
            }
            ui.shift = false
        }
        // the keyboard types a password while one is asked, the search otherwise
        Command::Key(c) => {
            let (text, most) = match &mut ui.join {
                Some(join) => (&mut join.secret.0, 64),
                None => (&mut ui.query, 32),
            };
            if c == ui::DELETE {
                text.pop();
            } else if text.len() < most {
                text.push(c)
            }
            if ui.join.is_none() {
                ui.reset_scroll()
            } else {
                ui.shift = false
            }
        }
        Command::Run(a @ (Action::Sleep | Action::Restart | Action::Shutdown))
            if confirm != Some(a) =>
        {
            ui.confirm = Some(a);
            ui.status = "Press again to confirm"
        }
        Command::Run(
            a @ (Action::Sleep
            | Action::Restart
            | Action::Shutdown
            | Action::Start(_)
            | Action::Stream(_)
            | Action::StreamVr(_)
            | Action::Desktop
            | Action::StopStream
            | Action::VrStream
            | Action::StopVrStream
            | Action::Hands(_)
            | Action::Volume(_)
            | Action::Mute
            | Action::Room(_)),
        ) => {
            // A Steam Link VR session owns the VR scene on the PC: starting a flat Remote Play stream beside it
            // breaks it (a second streaming_client over vrlink), so those tiles only explain themselves here.
            if ui.vr_stream_active && matches!(a, Action::Stream(_) | Action::Desktop) {
                ui.status =
                    "You are in SteamVR: tap STEAM for your PC's screen, or disconnect first";
                return None;
            }
            match a {
                // a desktop is for pointing, a game for a gamepad; My PC changes it at any time
                Action::Desktop => {
                    ui.mouse = true;
                    ui.active_stream_name = "PC Desktop".into();
                    ui.status = "Connecting to your PC…";
                }
                Action::Stream(id) | Action::StreamVr(id) => {
                    ui.mouse = false;
                    let name = ui
                        .catalog
                        .iter()
                        .find(|g| g.id == id)
                        .map(|g| g.title.clone())
                        .unwrap_or_else(|| format!("PC Game #{id}"));
                    ui.active_stream_name = name.clone();
                    ui.remote_recent.retain(|(gid, _)| *gid != id);
                    ui.remote_recent.insert(0, (id, name));
                    ui.remote_recent.truncate(6);
                    ui.picking = false;
                    pins_save(&ui.remote_recent);
                    ui.status = if matches!(a, Action::StreamVr(_)) && !ui.vr_stream_active {
                        "Starting SteamVR and the game on your PC…"
                    } else {
                        "Starting it on your PC…"
                    };
                }
                Action::StopStream => {
                    ui.active_stream_name.clear();
                    ui.status = "Disconnecting…";
                }
                Action::VrStream => {
                    ui.active_stream_name = "SteamVR on PC".into();
                    ui.status = "Starting SteamVR on your PC…";
                }
                Action::StopVrStream => {
                    ui.active_stream_name.clear();
                    ui.status = "Disconnecting…";
                }
                _ => (),
            }
            return Some(a);
        }
        _ => (),
    }
    None
}
/// What a press starts that takes a while, or the question to ask first. What only changes the panel is `activate`'s.
fn begin(ui: &mut Panel, command: Command) -> Option<Task> {
    begin_tracked(ui, command).0
}
/// Like [`begin`], plus whether the press did anything (but was not rejected and is not busy): the UI click sound
/// plays only for an accepted press. A question, a confirmation or a direct page change is accepted even when it
/// spawns no task; a missing row, an invalid password or an unavailable action is not.
fn begin_tracked(ui: &mut Panel, command: Command) -> (Option<Task>, bool) {
    use Command::*;
    // the volume is not one of them: it answers at once, outside
    if let Command::Run(a) = command {
        // Starting a flat stream during a Steam Link VR session only explains why it cannot start.
        let blocked = ui.vr_stream_active && matches!(a, Action::Stream(_) | Action::Desktop);
        let task = activate(ui, command).filter(|_| !quiet(a)).map(Task::Act);
        // Sleep/Restart/Shutdown ask to be pressed twice: the first press opens the confirmation.
        let confirm = !blocked && matches!(a, Action::Sleep | Action::Restart | Action::Shutdown);
        let accepted = !blocked && (task.is_some() || confirm || quiet(a));
        return (task, accepted);
    }
    if let SteamPick(n) = command {
        let picked = ui.steam_sheet.take().and_then(|s| {
            let value = s.options.get(n)?.1.clone();
            Some((s.key, s.kind, value))
        });
        ui.hover = None;
        ui.status = "";
        let Some((key, kind, value)) = picked else {
            return (None, false);
        };
        ui.steam_set_row(key, &value);
        return (
            Some(Task::Setting {
                key: key.into(),
                value,
                kind: kind.name(),
            }),
            true,
        );
    }
    if command == SteamSave {
        let Some(t) = ui.steam_text.take() else {
            return (None, false);
        };
        ui.hover = None;
        ui.status = "";
        if t.numeric && (t.value.is_empty() || !t.value.bytes().all(|b| b.is_ascii_digit())) {
            ui.steam_text = Some(t);
            ui.status = "Type a number";
            return (None, false);
        }
        // Steam keeps the limit in kbit/s: the field shows KB/s when rates are not shown in bits
        let value = if t.key == "download_throttle_rate"
            && ui::steam_settings::get(&ui.rows, "download_rate_bits_per_s") != Some("1")
        {
            (t.value.parse::<i64>().unwrap_or(0) * 8).to_string()
        } else {
            t.value.clone()
        };
        ui.steam_set_row(t.key, &value);
        return (
            Some(Task::Setting {
                key: t.key.into(),
                value,
                kind: t.kind.name(),
            }),
            true,
        );
    }
    activate(ui, command);
    let ask = |ui: &mut Panel, title: String, text: &str, yes, task| {
        ui.ask = Some(Ask {
            title,
            text: text.into(),
            yes,
            danger: true,
            task,
        });
        ui.hover = None;
        (None, true)
    };
    match command {
        RowAction(i) => {
            let Some(row) = ui.rows.get(i).filter(|r| !r.key.is_empty()).cloned() else {
                return (None, false);
            };
            let known = !row.saved.is_empty();
            if ui.view == View::Blue {
                return (
                    Some(Task::Blue {
                        mac: row.key,
                        known,
                        on: !row.active,
                    }),
                    true,
                );
            }
            if ui.view != View::Wifi {
                return (None, false);
            }
            if known || row.detail.starts_with("Open") {
                let connect = !row.active;
                let task = connect.then_some(Task::Wifi {
                    ssid: row.key,
                    saved: row.saved,
                });
                return (task, connect);
            }
            if row.detail.contains("802.1X") {
                ui.status = "This network asks for a user name: set it up on your PC first";
                return (None, false);
            }
            // WPA3 alone needs its own way of using the password
            let sae = row.detail.contains("WPA3") && !row.detail.contains("WPA2");
            ui.join = Some(ui::Join {
                ssid: row.key,
                secret: Secret::default(),
                sae,
                shown: false,
            });
            ui.hover = None;
            (None, true)
        }
        Forget(i) => {
            let Some(row) = ui.rows.get(i).filter(|r| !r.saved.is_empty()).cloned() else {
                return (None, false);
            };
            let title = format!("Forget {}?", row.title);
            let (text, task) = match ui.view {
                View::Blue => (
                    "The headset will have to pair with it again.",
                    Task::ForgetBlue(row.key),
                ),
                _ if row.active => (
                    "You are connected to it: the headset leaves this network.",
                    Task::ForgetWifi(row.saved),
                ),
                _ => (
                    "Its password will be asked again.",
                    Task::ForgetWifi(row.saved),
                ),
            };
            ask(ui, title, text, "Forget", task)
        }
        JoinNow => {
            let Some(join) = ui.join.as_ref().filter(|j| tasks::fits(&j.secret.0)) else {
                return (None, false);
            };
            let task = Task::Join {
                ssid: join.ssid.clone(),
                secret: join.secret.clone(),
                sae: join.sae,
            };
            ui.close_popups();
            (Some(task), true)
        }
        Install(id) => {
            let Some(title) = ui.catalog.iter().find(|g| g.id == id).map(|g| g.title.clone())
            else {
                return (None, false);
            };
            (Some(Task::Check(id, title)), true)
        }
        Uninstall(id) => {
            let Some(title) = ui.catalog.iter().find(|g| g.id == id).map(|g| g.title.clone())
            else {
                return (None, false);
            };
            ask(
                ui,
                format!("Uninstall {title}?"),
                "Its files leave the headset. Your saves in the cloud stay.",
                "Uninstall",
                Task::Uninstall(id),
            )
        }
        Transfer("remove", id) => {
            let title = ui
                .rows
                .iter()
                .find(|r| r.app == id)
                .map(|r| r.title.clone())
                .unwrap_or_default();
            let text = "What was downloaded so far is kept by Steam until the game is uninstalled.";
            ask(
                ui,
                format!("Remove {title} from the downloads?"),
                text,
                "Remove",
                Task::Transfer("remove", id),
            )
        }
        Transfer(what, id) => (Some(Task::Transfer(what, id)), true),
        ReadAll => (Some(Task::ReadAll), true),
        Revoke(i) => {
            let Some(key) = ui.rows.get(i).map(|r| r.key.clone()) else {
                return (None, false);
            };
            ask(
                ui,
                "Revoke this PC?".into(),
                "This blocks new SSH connections. Existing sessions stay connected.",
                "Revoke",
                Task::Revoke(key),
            )
        }
        SteamPut(key, value, code) => {
            ui.steam_set_row(key, value);
            (
                Some(Task::Setting {
                    key: key.into(),
                    value: value.into(),
                    kind: ui::steam_settings::Kind::of(code).name(),
                }),
                true,
            )
        }
        SteamAct("_clear_download_cache") => {
            let title = "Clear Download Cache?".to_string();
            let text = "This will clear your local download cache and restart Steam. You will need to login to Steam again. Do you wish to continue?";
            let task = Task::Setting {
                key: "_clear_download_cache".into(),
                value: "1".into(),
                kind: "b",
            };
            ask(ui, title, text, "Clear Cache", task)
        }
        SteamAct(_) => (None, false),
        Yes => match ui.ask.take() {
            Some(a) => (Some(a.task), true),
            None => (None, false),
        },
        _ => (None, true),
    }
}
/// A setting to write, or a page to read: done one after the other on the settings' own thread.
enum Job {
    Write(options::Store, f32),
    Read(options::Tab),
}
/// Result of a job from the settings thread: a failed write, or a page's values and
/// (for the System tab) its version lines.
enum Answer {
    Failed,
    Values(
        options::Tab,
        Vec<(usize, Option<f32>)>,
        Vec<(&'static str, String)>,
    ),
}
/// Starts the settings worker thread; returns the job sender and answer receiver.
fn settings_thread() -> Option<(mpsc::Sender<Job>, mpsc::Receiver<Answer>)> {
    let (jobs, todo) = mpsc::channel::<Job>();
    let (say, answers) = mpsc::channel();
    let work = move || {
        while let Ok(first) = todo.recv() {
            let mut list: Vec<Job> = std::iter::once(first).chain(todo.try_iter()).collect();
            // a slider on the move leaves a value every turn: only its last one counts
            let mut seen = vec![];
            list.reverse();
            list.retain(|job| match job {
                Job::Write(store, _) => {
                    let new = !seen.contains(store);
                    seen.push(*store);
                    new
                }
                _ => true,
            });
            for job in list.into_iter().rev() {
                let answer = match job {
                    Job::Write(store, v) if options::write_slow(store, v) => continue,
                    Job::Write(..) => Answer::Failed,
                    Job::Read(tab) => {
                        let about = if tab == options::Tab::System {
                            options::about()
                        } else {
                            vec![]
                        };
                        Answer::Values(tab, options::read_slow(tab), about)
                    }
                };
                if say.send(answer).is_err() {
                    return;
                }
            }
        }
    };
    thread::Builder::new()
        .stack_size(512 * 1024)
        .spawn(work)
        .ok()?;
    Some((jobs, answers))
}
/// Applies what was changed on the settings pages. What moves the panel itself waits until the slider is let go: the
/// panel would run away from the laser that holds it.
fn apply(ui: &mut Panel, jobs: Option<&mpsc::Sender<Job>>) {
    use options::{Own, Store};
    let held = ui.drag.map(|d| d.0);
    let (later, now): (Vec<_>, Vec<_>) = std::mem::take(&mut ui.changed)
        .into_iter()
        .partition(|&i| Some(i) == held && matches!(options::OPTIONS[i].store, Store::Own(_)));
    ui.changed = later;
    let mut own = false;
    for i in now {
        let (store, v) = (options::OPTIONS[i].store, ui.value(i).unwrap_or_default());
        let done = match store {
            Store::Own(what) => {
                own = true;
                match what {
                    Own::PanelWidth | Own::PanelDist | Own::PanelDown | Own::PanelCurve => {
                        let [w, d, h, c] = ui.placed.0;
                        unsafe { panel_config(w, d, h, c, true) };
                    }
                    Own::Cinema => unsafe { theater_cinema(v > 0.5) },
                    Own::ScreenWidth | Own::ScreenDist | Own::ScreenCurve => unsafe {
                        theater_config(ui.theater_w(), ui.theater_d(), ui.theater_c())
                    },
                    Own::Clock24 => {
                        dock(ui);
                    }
                    Own::SteamHere => unsafe { steam_here(v > 0.5) },
                    Own::Stock => unsafe { stock_dashboard_mode(v > 0.5) },
                }
                true
            }
            Store::Room => device::perform(Action::Room(v > 0.5)),
            store if store.slow() => jobs.is_some_and(|j| j.send(Job::Write(store, v)).is_ok()),
            store => options::write_vr(store, v),
        };
        if !done {
            ui.status = "That setting could not be changed";
        }
    }
    if own {
        ui.save_own();
    }
}
/// Panel main loop: creates the Vulkan renderer, then each frame handles bridge events and
/// commands, draws the UI and submits the page.
fn run() -> Result<()> {
    let resident = std::env::var_os("Q1_HOME_SERVICE").is_some();
    let mut ui = Panel::default();
    ui.remote_recent = pins_load();
    ui.values = vec![None; options::OPTIONS.len()];
    for (own, v) in options::own_load() {
        ui.set_own(own, v);
    }
    let settings = settings_thread();
    let jobs = settings.as_ref().map(|s| &s.0);
    let [w, d, h, c] = ui.placed.0;
    unsafe {
        panel_config(w, d, h, c, false);
        steam_here(ui.steam_here);
        stock_dashboard_mode(ui.stock);
        theater_cinema(ui.cinema_on());
        theater_config(ui.theater_w(), ui.theater_d(), ui.theater_c())
    };
    let mut bar = vec![0; (ui::BAR_W * ui::BAR_H * 4) as usize];
    let mut previous = None;
    let mut counter = 0;
    let mut renderer = gpu::Renderer::new()?;
    ui.stats = device::sample(&mut previous, &mut counter);
    dock(&mut ui);
    let refresh = || {
        thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(|| {
                Panel::load_style();
                let catalog = library::load(&device::games());
                let posts = news::load();
                let avatar = library::avatar();
                let friends = View::Friends.fetch(false);
                let order = library::alphabetical(&catalog.0);
                (
                    catalog,
                    order,
                    posts,
                    avatar,
                    friends,
                    library::screenshots(),
                    device::updates(),
                )
            })
            .ok()
    };
    let mut loading = refresh();
    ui.status = "Loading library…";
    renderer.draw(|p| ui.paint(p))?;
    if !unsafe { show(TEX_W, H, &ui::LAYOUT) } {
        return Err(ash::vk::Result::ERROR_INITIALIZATION_FAILED);
    }
    if unsafe { bar_active() } && ui.paint_bar(&mut bar) {
        unsafe { bar_submit(bar.as_ptr(), ui::BAR_W, ui::BAR_H) };
    }
    // Again, now that every window exists: the side menu and the dock were made by show(), and only a submitted
    // picture reaches them.
    renderer.draw(|p| ui.paint(p))?;
    let mut last = Instant::now();
    let mut stats = last;
    let mut dock_time = last;
    let mut games = last;
    let mut worker: Option<thread::JoinHandle<Outcome>> = None;
    let mut notices_task: Option<thread::JoinHandle<Option<Vec<Row>>>> = None;
    let mut notices_time = None;
    let mut dirty = false;
    let mut store_time = None;
    let mut cache = pages_cache::Pages::default();
    let mut warm = None;
    let mut preload = vec![
        View::Options(options::Tab::System),
        View::SteamSettings(2),
        View::Store,
    ];
    let mut pointed = (None, last, false);
    let mut said = ("", last);
    let mut input = last;
    let mut confirm_time = last;
    let mut idle = false;
    let mut fresh = true;
    let mut page_task = None;
    let mut requested = None;
    let mut page_time = last;
    let mut shown = false;
    let mut glance_read = false;
    let mut settled = last - Duration::from_secs(2);
    let mut mirror = mirror::Mirror::open();
    loop {
        let frame = Instant::now();
        let shown_now = unsafe { visible() };
        let active = shown_now && !std::path::Path::new("/tmp/quest1-panels-off").exists();
        let streaming_now = unsafe { stream_active() };
        let vr_now = unsafe { vr_stream_active() };
        if vr_now != ui.vr_stream_active {
            ui.vr_stream_active = vr_now;
            dirty = true;
        }
        let steam = unsafe { steam_available() };
        if steam != ui.steam {
            ui.steam = steam;
            dirty = true;
        }
        if !shown_now {
            ui.glance = false;
        }
        if streaming_now != ui.stream_active {
            ui.stream_active = streaming_now;
            if streaming_now && ui.active_stream_name.is_empty() {
                ui.active_stream_name = "PC Desktop".into();
            } else if !streaming_now {
                ui.active_stream_name.clear();
            }
            dirty = true;
        }
        if active != shown {
            shown = active;
            if active {
                // Opened over a running game: only the bar, until something is chosen.
                ui.bar_only = unsafe { game_running() } && !ui.stream_active;
                // The dock only ticks every 10 s while active: refresh it now so the
                // clock and the batteries are not the ones from the last session.
                dock(&mut ui);
                dirty = true;
            }
        }
        if unsafe { steam_requested() } {
            activate(&mut ui, Command::Steam);
            confirm_time = Instant::now();
            dirty = true;
        }
        // One speculative job at a time. A passing laser should never fan out into
        // requests for every game on a shelf, or delay an unrelated page action.
        let focus = ui.hover.filter(|_| active).and_then(|rect| {
            ui.targets.iter().find_map(|&(r, cmd)| match cmd {
                Command::Go(v @ (View::Game(_) | View::StoreItem(_))) if r == rect => Some(v),
                _ => None,
            })
        });
        if focus != pointed.0 {
            pointed = (focus, frame, false);
        }
        if !vr_now
            && !streaming_now
            && warm.is_none()
            && page_task.is_none()
            && let Some(view) = preload.pop().or_else(|| {
                if !pointed.2 && pointed.1.elapsed() >= Duration::from_millis(400) {
                    pointed.2 = true;
                    focus
                } else {
                    None
                }
            })
            && (view != View::Store || ui.home_recommended.is_empty())
            && !cache.contains(view)
        {
            warm = thread::Builder::new()
                .stack_size(1024 * 1024)
                .spawn(move || view.fetch(false))
                .ok()
                .map(|task| (view, task));
        }
        if warm.as_ref().is_some_and(|(_, task)| task.is_finished()) {
            let (view, task) = warm.take().unwrap();
            if let Ok(Some(rows)) = task.join() {
                if view == View::Store {
                    ui.home_recommended = rows.clone();
                    store_time = Some(Instant::now());
                    ui.covers.retry_missing();
                } else {
                    cache.put(view, &rows);
                }
                if matches!(view, View::SteamSettings(_))
                    && let Some(on) = sound::enabled(&rows)
                {
                    ui.ui_sounds = Some(on);
                }
                if ui.view == view && ui.rows.is_empty() && !idle {
                    ui.rows = rows;
                    dirty = true;
                }
            }
        }
        if active {
            if idle {
                idle = false;
                dirty = true;
                fresh = false;
            }
            last = Instant::now()
        } else {
            if last.elapsed() > Duration::from_secs(10) && worker.is_none() {
                if !resident {
                    return Ok(());
                }
                if !idle {
                    ui.covers.rest();
                    ui.rows.clear();
                    requested = None;
                    ui.hover = None;
                    idle = true;
                }
            }
            if ui.confirm.take().is_some() {
                ui.status = "";
                dirty = true
            }
        }
        if worker.as_ref().is_some_and(|w| w.is_finished()) {
            let failed = || Outcome {
                said: "That did not work",
                ..Default::default()
            };
            let done = worker.take().unwrap().join().unwrap_or_else(|_| failed());
            ui.status = done.said;
            if done.ask.is_some() {
                ui.close_popups();
                ui.ask = done.ask;
            }
            if done.library {
                games = Instant::now() - Duration::from_secs(600);
            }
            if done.refresh {
                page_time = Instant::now() - Duration::from_secs(60);
            }
            dirty = true;
            stats = Instant::now() - Duration::from_secs(2);
        }
        if ui.warning && confirm_time.elapsed() >= Duration::from_secs(15) {
            activate(&mut ui, Command::Cancel);
            dirty = true
        }
        if ui.confirm.is_some() && confirm_time.elapsed() >= Duration::from_secs(5) {
            ui.confirm = None;
            ui.status = "";
            dirty = true
        }
        let (mut x, mut y) = (0., 0.);
        for _ in 0..64 {
            let event = unsafe { next_event(&mut x, &mut y) };
            if event < 0 {
                return Ok(());
            }
            if event == 0 {
                break;
            }
            input = frame;
            if !active {
                continue;
            }
            // 9: the trigger let go, or the laser off the panel. A slider held follows the laser until then.
            if event == 9 || event == 10 {
                if event == 10 {
                    dirty |= ui.hover.take().is_some();
                }
                if let Some((i, _)) = ui.drag.take() {
                    dirty = true;
                    play_click(
                        &ui,
                        Some(sound::slider_sound(options::OPTIONS[i].store)),
                        true,
                    );
                }
                if let Some(d) = ui.steam_drag.take() {
                    if let Some(r) = ui.rows.iter().find(|r| r.key == d.key) {
                        ui.steam_commit = Some(Task::Setting {
                            key: d.key.to_string(),
                            value: r.detail.clone(),
                            kind: ui::steam_settings::Kind::of(d.code).name(),
                        });
                    }
                    play_click(&ui, Some(sound::slider_key_sound(d.key)), true);
                    dirty = true;
                }
                continue;
            }
            if let Some((i, track)) = ui.drag
                && matches!(event, 1 | 7)
            {
                ui.slide_to(i, track, x);
                dirty = true;
                continue;
            }
            if ui.steam_drag.is_some() && matches!(event, 1 | 7) {
                ui.steam_slide_to(x);
                dirty = true;
                continue;
            }
            // Scroll deltas have no position. Keep the last pointer for choosing a shelf or sidebar.
            if event == 3 {
                ui.scroll_by(x, y);
                dirty = true;
                continue;
            }
            // 1/2/3 are the main panel, 4/5/6 the bar overlay, 7/8 the quick panel.
            let hit = match event {
                4 | 5 => ui.hit_bar_sound(x, y),
                1 | 2 | 7 | 8 => ui.hit_sound(x, y),
                _ => None,
            };
            if matches!(event, 7 | 8) {
                ui.quick = true;
            } else if matches!(event, 1 | 2) {
                ui.quick = false;
            }
            let hover = hit.map(|v| v.0);
            if hover != ui.hover {
                ui.hover = hover;
                dirty = true
            }
            // Open the full panel on trigger down. A hover over the bar only lights the target.
            if event == 5
                && let Some((_, cmd, _)) = hit
                && matches!(
                    cmd,
                    Command::Go(_) | Command::Menu | Command::Glance | Command::Steam
                )
            {
                unsafe { quick_show() };
            }
            if matches!(event, 2 | 5 | 8)
                && let Some((rect, cmd, sound)) = hit
            {
                if let Command::Slide(i) = cmd {
                    ui.drag = Some((i, rect));
                    ui.slide_to(i, rect, x);
                    ui.resetting = false;
                    dirty = true;
                    continue;
                }
                if let Command::SteamSlide(key, code, min, max, step) = cmd {
                    ui.steam_drag = Some(ui::SteamDrag {
                        key,
                        code,
                        track: rect,
                        min,
                        max,
                        step,
                    });
                    ui.steam_slide_to(x);
                    dirty = true;
                    continue;
                }
                // Connecting takes up to 35 s: meanwhile the pages still open, only a second request has to wait.
                if worker.is_some()
                    && (matches!(
                        cmd,
                        Command::RowAction(_)
                            | Command::ScreenConnect(_)
                            | Command::Yes
                            | Command::JoinNow
                            | Command::Install(_)
                            | Command::Transfer(..)
                            | Command::ReadAll
                            | Command::SteamPut(..)
                            | Command::SteamPick(_)
                            | Command::SteamSave
                            | Command::SteamAct(_)
                    ) || matches!(cmd, Command::Run(a) if !quiet(a)))
                {
                    ui.status = "Still working on the last one…";
                    dirty = true;
                    break;
                }
                if cmd == Command::Close {
                    play_click(&ui, sound, true);
                    ui.close_popups();
                    unsafe {
                        dashboard_action(false);
                    }
                    if !resident {
                        return Ok(());
                    }
                    break;
                }
                if cmd == Command::AcceptSteam {
                    play_click(&ui, sound, true);
                    if std::mem::take(&mut ui.warning) && !unsafe { dashboard_action(true) } {
                        ui.status = "Steam is unavailable"
                    }
                    ui.hover = None;
                    dirty = true;
                    break;
                }
                if cmd == Command::RefreshPage {
                    play_click(&ui, sound, true);
                    ui.wifi_rescan = matches!(ui.view, View::Wifi | View::Blue);
                    ui.status = "Refreshing…";
                    page_time = Instant::now() - Duration::from_secs(60);
                    dirty = true;
                    break;
                }
                if quiet_press(cmd) {
                    // the volume answers every tap
                    play_click(&ui, sound, true);
                } else {
                    let (task, accepted) = begin_tracked(&mut ui, cmd);
                    play_click(&ui, sound, accepted);
                    if let Some(task) = task {
                        unsafe { theater_pad(!ui.mouse) };
                        ui.status = match task.saying() {
                            "" => ui.status,
                            text => text,
                        };
                        worker = thread::Builder::new()
                            .stack_size(512 * 1024)
                            .spawn(move || task.run())
                            .ok();
                        if worker.is_none() {
                            ui.status = "That did not work"
                        }
                    }
                }
                match cmd {
                    Command::TheaterRecenter => unsafe { theater_recenter() },
                    Command::PcDashboard => {
                        if !unsafe { pc_dashboard_toggle() } {
                            ui.status = "Your PC's dashboard did not answer";
                        }
                    }
                    Command::ResetPanel => unsafe { quick_reset() },
                    Command::Cinema(_) => unsafe { theater_cinema(ui.cinema_on()) },
                    Command::Pad(on) => unsafe { theater_pad(on) },
                    Command::TheaterFocus => unsafe { theater_focus() },
                    Command::TheaterSize(_)
                    | Command::TheaterDist(_)
                    | Command::TheaterCurve(_)
                    | Command::SelectScreen(_)
                    | Command::ScreenConnect(_) => unsafe {
                        theater_config(ui.theater_w(), ui.theater_d(), ui.theater_c())
                    },
                    _ => (),
                }
                if matches!(
                    cmd,
                    Command::Cinema(_)
                        | Command::TheaterSize(_)
                        | Command::TheaterDist(_)
                        | Command::TheaterCurve(_)
                        | Command::SelectScreen(_)
                        | Command::ScreenConnect(_)
                ) {
                    ui.save_own();
                }
                if std::mem::take(&mut ui.quick_back) {
                    unsafe { dashboard_action(false) };
                    ui.quick = false;
                    ui.view = View::Home;
                    ui.reset_scroll();
                }
                confirm_time = Instant::now();
                dirty = true;
                break;
            }
        }
        if !active {
            ui.drag = None;
            ui.steam_drag = None;
        }
        if worker.is_none()
            && let Some(task) = ui.steam_commit.take()
        {
            ui.status = match task.saying() {
                "" => ui.status,
                text => text,
            };
            worker = thread::Builder::new()
                .stack_size(512 * 1024)
                .spawn(move || task.run())
                .ok();
            if worker.is_none() {
                ui.status = "That did not work"
            }
            dirty = true;
        }
        if ui.glance != glance_read {
            glance_read = ui.glance;
            if ui.glance {
                for tab in [options::Tab::Display, options::Tab::Sound] {
                    options::read_vr(tab, &mut ui.values);
                    ui.reading = jobs.is_some_and(|j| j.send(Job::Read(tab)).is_ok());
                }
                stats = Instant::now() - Duration::from_secs(10);
            }
        }
        if !ui.changed.is_empty() {
            apply(&mut ui, jobs);
            settled = Instant::now();
            dirty = true;
        }
        for answer in settings.iter().flat_map(|s| s.1.try_iter()) {
            match answer {
                Answer::Failed => ui.status = "That setting could not be changed",
                Answer::Values(tab, values, about) => {
                    ui.reading = false;
                    // not over what was changed while it was read
                    if settled.elapsed() >= Duration::from_secs(2) || ui.view.tab() != Some(tab) {
                        for (i, v) in values {
                            ui.values[i] = v;
                        }
                    }
                    if !about.is_empty() {
                        ui.about = about;
                    }
                }
            }
            dirty = true;
        }
        if active {
            if dock_time.elapsed() >= Duration::from_secs(10) {
                dirty |= dock(&mut ui);
                dock_time = Instant::now();
            }
            // The PC game grid and the game picker have no live graphs.
            let graphs = !ui.bar_only
                && (ui.view == View::Performance || (ui.view == View::Link && !ui.picking));
            let watched = ui.glance
                || graphs
                || (!ui.bar_only && matches!(ui.view, View::Options(_) | View::Power));
            if stats.elapsed() >= Duration::from_secs(if watched { 2 } else { 10 }) {
                let mut s = device::sample(&mut previous, &mut counter);
                // the Wi-Fi link costs a command: read it only while a page shows it
                if graphs {
                    let (dbm, mbps, ghz) = device::wifi_link();
                    s.detail.wifi_dbm = dbm;
                    s.detail.wifi_mbps = mbps;
                    s.detail.wifi_ghz = ghz;
                }
                // SteamVR's own frame counters (as q1-perfhud reads them): only the Performance page shows them
                if graphs && ui.view == View::Performance {
                    let mut v = [0f32; 5];
                    if unsafe { perf_stats(v.as_mut_ptr()) } {
                        s.detail.gpu_app_ms = Some(v[1].max(0.));
                        s.detail.gpu_cmp_ms = Some(v[2].max(0.));
                        s.detail.reproj = Some(v[3].clamp(0., 100.));
                        s.detail.drops = Some(v[4].max(0.).round() as u32);
                        if v[0] > 0. {
                            s.detail.fps = Some(v[0]);
                        }
                    }
                }
                dirty |= if watched {
                    s != ui.stats
                } else {
                    (&s.wifi, &s.battery, s.link)
                        != (&ui.stats.wifi, &ui.stats.battery, ui.stats.link)
                };
                ui.stats = s;
                if graphs {
                    ui.record_stats();
                    dirty = true; // a repeated value still advances the trace
                }
                stats = Instant::now()
            }
            if requested != Some(ui.view) {
                // what is known already shows at once, and is read again behind it
                ui.rows = match ui.view {
                    View::Friends => ui.home_friends.clone(),
                    View::Store => ui.home_recommended.clone(),
                    _ => cache.get(ui.view).unwrap_or_default(),
                };
                if ui.view == View::Notifications {
                    ui.rows = ui.notices.clone();
                }
                if let Some(tab) = ui.view.tab() {
                    options::read_vr(tab, &mut ui.values);
                    ui.reading = jobs.is_some_and(|j| j.send(Job::Read(tab)).is_ok());
                }
                if matches!(ui.view, View::SteamSettings(_))
                    && let Some(on) = sound::enabled(&ui.rows)
                {
                    ui.ui_sounds = Some(on);
                }
                requested = Some(ui.view);
                page_time = Instant::now() - Duration::from_secs(60);
                dirty = true;
            }
            ui.store_loading = ui.view == View::Store
                && ui.rows.is_empty()
                && warm.as_ref().is_some_and(|(v, _)| *v == View::Store);
            if ui.view.remote_rows()
                && page_task.is_none()
                && warm.as_ref().is_none_or(|(view, _)| *view != ui.view)
                && page_time.elapsed() >= Duration::from_secs(if ui.view == View::Downloads { 3 } else { 30 })
                // a game's pages are read when opened and on Refresh: nothing on them changes by the half minute
                && (!matches!(ui.view, View::Game(_) | View::StoreItem(_))
                    || ui.rows.is_empty()
                    || ui.status == "Refreshing…")
                && (ui.view != View::Store
                    || ui.status == "Refreshing…"
                    || store_time.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(900)))
            {
                let view = ui.view;
                let rescan = std::mem::take(&mut ui.wifi_rescan);
                page_task = thread::Builder::new()
                    .stack_size(1024 * 1024)
                    .spawn(move || (view, view.fetch(rescan)))
                    .ok();
                if ui.rows.is_empty() {
                    ui.status = "Loading…";
                    dirty = true
                }
                page_time = Instant::now()
            } else if warm.is_none()
                && ui.view == View::Home
                && ui.home_tab == 2
                && ui.home_recommended.is_empty()
                && page_task.is_none()
                && page_time.elapsed() >= Duration::from_secs(30)
            {
                page_task = thread::Builder::new()
                    .stack_size(1024 * 1024)
                    .spawn(|| (View::Store, View::Store.fetch(false)))
                    .ok();
                page_time = Instant::now()
            }
            // Steam's files change little: read again when the panel opens, then every two minutes
            let age = Duration::from_secs(if fresh { 120 } else { 45 });
            if loading.is_none() && games.elapsed() >= age {
                loading = refresh();
                games = Instant::now();
                fresh = true;
            }
        }
        if page_task.as_ref().is_some_and(|w| w.is_finished())
            && let Ok((view, rows)) = page_task.take().unwrap().join()
        {
            if let Some(list) = &rows {
                cache.put(view, list);
                if view == View::Friends {
                    ui.home_friends = list.clone();
                } else if view == View::Notifications {
                    ui.notices = list.clone();
                } else if view == View::Store {
                    ui.home_recommended = list.clone();
                    store_time = Some(Instant::now());
                }
                if matches!(view, View::SteamSettings(_))
                    && let Some(on) = sound::enabled(list)
                {
                    ui.ui_sounds = Some(on);
                }
                ui.covers.retry_missing();
            }
            if ui.view == view && !idle {
                if matches!(ui.status, "Loading…" | "Refreshing…") {
                    ui.status = "";
                }
                if let Some(rows) = rows {
                    ui.rows = rows;
                }
            }
            dirty = true;
        }
        if loading.as_ref().is_some_and(|w| w.is_finished())
            && let Ok(((catalog, collections), order, posts, avatar, friends, shots, updated)) =
                loading.take().unwrap().join()
        {
            if ui.status == "Loading library…" {
                ui.status = ""
            }
            dirty = true;
            ui.catalog = catalog;
            ui.library_order = order;
            ui.collections = collections;
            ui.library_set = ui.library_set.min(ui.collections.len());
            ui.posts = posts;
            ui.avatar = avatar;
            ui.shots = shots;
            ui.updated = updated;
            if let Some(friends) = friends {
                ui.home_friends = friends;
            }
            ui.covers.retry_missing();
            games = Instant::now()
        }
        // the bell: Steam's notifications are asked for when the panel is open, every five minutes
        if active
            && notices_task.is_none()
            && notices_time.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(300))
        {
            let read = || View::Notifications.fetch(false);
            notices_task = thread::Builder::new()
                .stack_size(1024 * 1024)
                .spawn(read)
                .ok();
            notices_time = Some(Instant::now());
        }
        if notices_task.as_ref().is_some_and(|t| t.is_finished())
            && let Ok(Some(list)) = notices_task.take().unwrap().join()
        {
            if ui.view == View::Notifications {
                ui.rows = list.clone();
            }
            ui.notices = list;
            dirty = true;
        }
        // A message stays four seconds, or as long as what it is about.
        if said.0 != ui.status {
            said = (ui.status, Instant::now());
        } else if !ui.status.is_empty()
            && said.1.elapsed() >= Duration::from_secs(4)
            && worker.is_none()
            && page_task.is_none()
            && loading.is_none()
            && ui.confirm.is_none()
        {
            ui.status = "";
            dirty = true;
        }
        dirty |= ui.covers.poll();
        let scrolling = ui.tick_scroll();
        if scrolling {
            dirty = true;
        }
        let painted = active && dirty;
        if painted {
            renderer.draw(|p| ui.paint(p))?;
            unsafe { panel_layout(ui.peek, ui.vr_stream_active) };
            if unsafe { bar_active() } && ui.paint_bar(&mut bar) {
                unsafe { bar_submit(bar.as_ptr(), ui::BAR_W, ui::BAR_H) };
            }
            dirty = false;
        }
        if let Some(viewer) = &mut mirror {
            viewer.tick(
                frame,
                &renderer.page,
                active && ui.join.is_none() && ui.steam_text.is_none(),
                painted,
            );
        }
        // Pointed at, scrolling, or holding the grab bar: one tick per vsync of the panels (frame_tick: 1 ms after
        // their own vsync as Monado publishes it, ~71.82 Hz, not a timer of our own that beats against it), what the
        // drawing took included, woken at an absolute instant (frame_wait) so it does not slip under load. Open and
        // left alone: 40 Hz, for the first move of the laser. Closed or panels off: 4 Hz is enough to notice the
        // dashboard opening, and cuts the resident wakeups to 4 a second.
        if active {
            let moving =
                scrolling || unsafe { grab_hot() } || input.elapsed() < Duration::from_secs(1);
            if moving {
                let deadline = unsafe { frame_tick(std::ptr::null_mut()) };
                unsafe { frame_wait(deadline) };
            } else {
                let turn = 25_000u64;
                let left = Duration::from_micros(turn).saturating_sub(frame.elapsed());
                thread::sleep(left.max(Duration::from_millis(1)));
            }
        } else {
            unsafe { panel_wait(250) }; // ends early when a button of the dashboard changes
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn panel_run() -> i32 {
    match run() {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Quest panel render error {}", e.as_raw());
            1
        }
    }
}
#[test]
fn quick_back_returns_to_dashboard() {
    let mut ui = Panel {
        quick: true,
        view: View::Library,
        ..Default::default()
    };
    activate(&mut ui, Command::Back);
    assert!(ui.quick_back);
    let mut ui = Panel {
        view: View::Library,
        ..Default::default()
    };
    activate(&mut ui, Command::Back);
    assert!(!ui.quick_back);
}

#[test]
fn smooth_scrolling() {
    let mut ui = Panel::default();
    for i in 0..30 {
        ui.catalog.push(crate::library::Game {
            id: i,
            title: format!("Game {i}"),
            ..Default::default()
        });
    }
    ui.view = View::Library;
    let mut pixels = vec![0; memory::BYTES];
    assert!(ui.paint(&mut pixels));
    assert!(ui.scroll_max > 0.0);
    ui.scroll_by(0.0, -0.5); // stick down -> scrolls down smoothly
    assert!(ui.scroll_target > 0.0);
    assert!(ui.tick_scroll());
    assert!(ui.scroll > 0.0 && ui.scroll < ui.scroll_target);
    ui.scroll_by(0.0, 10.0); // stick up past top -> clamps at 0
    assert_eq!(ui.scroll_target, 0.0);
}

#[test]
fn remote_pc_and_theater() {
    let mut ui = Panel::default();
    ui.catalog.push(crate::library::Game {
        id: 77,
        title: "PC Action".into(),
        pc: true,
        ..Default::default()
    });
    assert_eq!(
        activate(&mut ui, Command::Run(Action::Desktop)),
        Some(Action::Desktop)
    );
    assert_eq!(ui.active_stream_name, "PC Desktop");
    assert_eq!(
        activate(&mut ui, Command::Run(Action::Stream(77))),
        Some(Action::Stream(77))
    );
    assert_eq!(ui.active_stream_name, "PC Action");
    assert_eq!(ui.remote_recent.len(), 1);

    activate(&mut ui, Command::SelectScreen(2));
    assert_eq!(ui.active_screen, 2);
    assert!(ui.theater_w() > 4.0);
    activate(&mut ui, Command::TheaterSize(-1));
    assert!(ui.theater_w() < 4.2);

    ui.stream_active = true;
    ui.view = View::Link;
    let mut pixels = vec![0; memory::BYTES];
    assert!(ui.paint(&mut pixels));
    assert!(ui.targets.iter().any(|(_, c)| *c == Command::TheaterFocus));
    assert!(
        ui.targets
            .iter()
            .any(|(_, c)| *c == Command::TheaterRecenter)
    );
    assert!(ui.targets.iter().any(|(_, c)| *c == Command::Cinema(false)));
    assert!(
        ui.targets
            .iter()
            .any(|(_, c)| *c == Command::Run(Action::StopStream))
    );

    assert!(ui.cinema_on());
    activate(&mut ui, Command::Cinema(false));
    assert!(!ui.cinema_on());
    activate(&mut ui, Command::Cinema(true));
    assert!(ui.cinema_on());

    assert_eq!(
        activate(&mut ui, Command::Run(Action::StopStream)),
        Some(Action::StopStream)
    );
    assert!(ui.active_stream_name.is_empty());
}

#[test]
fn controls() {
    let mut ui = Panel::default();
    for action in [Action::Sleep, Action::Restart, Action::Shutdown] {
        let cmd = Command::Run(action);
        assert!(activate(&mut ui, cmd).is_none());
        activate(&mut ui, Command::Cancel);
        assert!(activate(&mut ui, cmd).is_none());
        assert!(activate(&mut ui, cmd) == Some(action));
    }
    assert!(activate(&mut ui, Command::Run(Action::Mute)) == Some(Action::Mute));
}
#[test]
fn interface_sounds_match_the_control_and_backdrops_are_silent() {
    use crate::sound::Sound;
    let mut px = vec![0; memory::BYTES];
    let mut ui = Panel::default();
    assert!(ui.paint(&mut px));
    assert_eq!(ui.targets.len(), ui.target_sounds.len());
    let sound_of = |ui: &Panel, cmd: Command| {
        ui.targets
            .iter()
            .zip(&ui.target_sounds)
            .find(|(target, _)| target.1 == cmd)
            .map(|(_, sound)| *sound)
    };
    assert_eq!(
        sound_of(&ui, Command::Glance),
        Some(Some(Sound::ControlBarButtonClick))
    );
    assert_eq!(
        sound_of(&ui, Command::Back),
        Some(Some(Sound::ButtonClick))
    );
    // a slider is silent until it is let go
    ui.values = vec![Some(0.5); options::OPTIONS.len()];
    ui.view = View::Options(options::Tab::Sound);
    assert!(ui.paint(&mut px));
    assert!(
        ui.targets
            .iter()
            .zip(&ui.target_sounds)
            .any(|(target, sound)| matches!(target.1, Command::Slide(_)) && sound.is_none())
    );
    // the settings sidebar has the paged navigation sound
    ui.view = View::Options(options::Tab::Display);
    assert!(ui.paint(&mut px));
    let nav = ui
        .targets
        .iter()
        .zip(&ui.target_sounds)
        .find(|(target, _)| target.1 == Command::Go(View::Options(options::Tab::Sound)))
        .map(|(_, sound)| *sound);
    assert_eq!(nav, Some(Some(Sound::PagedSettingsNavigation)));
    // a Steam settings slider (voice gain) previews the volume; its press is silent too
    ui.rows = vec![Row {
        key: "voice_input_gain".into(),
        detail: "1".into(),
        ..Default::default()
    }];
    ui.view = View::SteamSettings(5);
    assert!(ui.paint(&mut px));
    assert!(
        ui.targets.iter().zip(&ui.target_sounds).any(
            |(target, sound)| matches!(target.1, Command::SteamSlide(..)) && sound.is_none()
        )
    );
    // closing a popup by its backdrop does not click
    ui.menu = true;
    assert!(ui.paint(&mut px));
    assert!(
        ui.targets
            .iter()
            .zip(&ui.target_sounds)
            .any(|(target, sound)| target.1 == Command::MenuDismiss && sound.is_none())
    );
    // the bar keeps its own target sounds
    let mut bar = vec![0; (ui::BAR_W * ui::BAR_H * 4) as usize];
    assert!(ui.paint_bar(&mut bar));
    assert_eq!(ui.bar_targets.len(), ui.bar_sounds.len());
    let home = ui
        .bar_targets
        .iter()
        .zip(&ui.bar_sounds)
        .find(|(target, _)| target.1 == Command::Go(View::Home))
        .map(|(_, sound)| *sound);
    assert_eq!(home, Some(Some(Sound::ControlBarButtonClick)));
}

#[test]
fn clicks_only_sound_when_accepted_and_enabled() {
    use crate::sound::Sound;
    let mut ui = Panel::default();
    assert_eq!(
        click_sound(&ui, Some(Sound::ButtonClick), true),
        Some(Sound::ButtonClick)
    );
    assert_eq!(click_sound(&ui, Some(Sound::ButtonClick), false), None);
    assert_eq!(click_sound(&ui, None, true), None);
    // volume sliders preview on release; other sliders and keys grab
    assert_eq!(
        click_sound(
            &ui,
            Some(sound::slider_sound(options::VOLUME)),
            true
        ),
        Some(Sound::VolumePreview)
    );
    assert_eq!(
        click_sound(
            &ui,
            Some(sound::slider_sound(options::BRIGHTNESS)),
            true
        ),
        Some(Sound::GrabRelease)
    );
    assert_eq!(
        click_sound(&ui, Some(sound::slider_key_sound("voice_input_gain")), true),
        Some(Sound::VolumePreview)
    );
    assert_eq!(
        click_sound(
            &ui,
            Some(sound::slider_key_sound("accessibility_minimum_font_size")),
            true
        ),
        Some(Sound::GrabRelease)
    );
    // Steam's setting turns every click off, and an updated row flips it
    ui.ui_sounds = Some(false);
    assert_eq!(
        click_sound(&ui, Some(Sound::ControlBarButtonClick), true),
        None
    );
    ui.steam_set_row("enable_ui_sounds", "1");
    assert_eq!(ui.ui_sounds, Some(true));
    assert_eq!(
        click_sound(&ui, Some(Sound::VolumePreview), true),
        Some(Sound::VolumePreview)
    );
    ui.steam_set_row("enable_ui_sounds", "0");
    assert_eq!(
        click_sound(&ui, Some(Sound::VolumePreview), true),
        None
    );
    // a direct page change is accepted; a missing field or confirmation target is not
    assert!(begin_tracked(&mut ui, Command::Go(View::Library)).1);
    assert!(!begin_tracked(&mut ui, Command::SteamSave).1);
    assert!(!begin_tracked(&mut ui, Command::Yes).1);
    // the first press on Sleep opens its confirmation and still clicks
    let (task, accepted) = begin_tracked(&mut ui, Command::Run(Action::Sleep));
    assert!(task.is_none() && accepted);
    // a flat stream blocked during a Steam Link VR session explains itself and does not click
    ui.vr_stream_active = true;
    let (task, accepted) = begin_tracked(&mut ui, Command::Run(Action::Desktop));
    assert!(task.is_none() && !accepted);
}

#[test]
fn steam_setting_rows_write_and_update_at_once() {
    let mut ui = Panel::default();
    ui.view = View::SteamSettings(12);
    ui.rows = vec![Row {
        key: "cloud_enabled".into(),
        detail: "1".into(),
        ..Default::default()
    }];
    let task = begin(&mut ui, Command::SteamPut("cloud_enabled", "0", 0));
    assert!(matches!(
        task,
        Some(Task::Setting { ref key, ref value, kind }) if key == "cloud_enabled" && value == "0" && kind == "b"
    ));
    assert_eq!(ui.rows[0].detail, "0");
    // a menu opens with the options the client knows and picking writes the value
    ui.rows.push(Row {
        key: "@regions".into(),
        detail: "[{\"id\":14,\"label\":\"Vienna\"}]".into(),
        ..Default::default()
    });
    ui.rows.push(Row {
        key: "download_region".into(),
        detail: "14".into(),
        ..Default::default()
    });
    activate(
        &mut ui,
        Command::SteamSheet("download_region", "Download region", 1),
    );
    assert_eq!(ui.steam_sheet.as_ref().unwrap().options.len(), 1);
    let task = begin(&mut ui, Command::SteamPick(0));
    assert!(matches!(task, Some(Task::Setting { .. })));
    assert!(ui.steam_sheet.is_none());
    // a text field opens on the current value and saves what is typed
    ui.rows.push(Row {
        key: "download_throttle_rate".into(),
        detail: "1000".into(),
        ..Default::default()
    });
    activate(
        &mut ui,
        Command::SteamField("download_throttle_rate", "Limit", 1, true),
    );
    let task = begin(&mut ui, Command::SteamSave);
    assert!(matches!(task, Some(Task::Setting { ref value, kind: "i", .. }) if value == "1000"));
    // clearing the download cache asks first
    assert!(begin(&mut ui, Command::SteamAct("_clear_download_cache")).is_none());
    assert!(ui.ask.is_some());
}

#[test]
fn all_pages_stay_in_quest_and_warn_for_steam() {
    let mut ui = Panel::default();
    ui.catalog.push(crate::library::Game {
        id: 10,
        title: "Test VR".into(),
        installed: true,
        pc: true,
        vr: true,
        ..Default::default()
    });
    ui.posts.push(crate::news::Post {
        id: 10,
        gid: 99,
        title: "Patch 1".into(),
        summary: "Details".into(),
        time: 100,
    });
    let mut buf = vec![0; memory::BYTES];
    let views = [
        View::Home,
        View::Library,
        View::Pc,
        View::Search,
        View::Game(10),
        View::Controls,
        View::Options(options::Tab::Room),
        View::Options(options::Tab::Input),
        View::Options(options::Tab::Sound),
        View::Options(options::Tab::Theater),
        View::Options(options::Tab::Stream),
        View::Options(options::Tab::System),
        View::Store,
        View::Friends,
        View::Downloads,
        View::News,
        View::Article(99),
        View::Notifications,
        View::Shots,
        View::Shot(0),
        View::Wifi,
        View::Blue,
        View::Performance,
        View::Power,
        View::VrSettings,
        View::VrSection(0),
        View::Link,
    ];
    for view in views {
        ui.view = view;
        ui.warning = false;
        assert!(ui.paint(&mut buf));
        for &(_, cmd) in &ui.targets {
            assert!(!matches!(
                cmd,
                Command::AcceptSteam
                    | Command::Run(
                        Action::Wifi
                            | Action::Blue
                            | Action::Library
                            | Action::Link
                            | Action::Performance
                            | Action::Power
                    )
            ));
        }
    }
    activate(&mut ui, Command::Steam);
    assert!(ui.warning);
    assert!(ui.paint(&mut buf));
    assert!(ui.targets.iter().any(|t| t.1 == Command::Cancel));
    assert!(ui.targets.iter().any(|t| t.1 == Command::AcceptSteam));
    assert!(ui.targets.len() == 2);
    activate(&mut ui, Command::Cancel);
    assert!(!ui.warning);
}
