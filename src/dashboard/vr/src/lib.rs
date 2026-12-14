mod art;
#[path = "../../src/device.rs"]
mod device;
mod gpu;
mod library;
mod memory;
mod news;
mod ui;
use device::Action;
use std::{
    thread,
    time::{Duration, Instant},
};
use ui::{Command, Panel, View};
const W: u32 = 1024;
const H: u32 = 608;
type Result<T> = std::result::Result<T, ash::vk::Result>;
unsafe extern "C" {
    fn next_event(x: *mut f32, y: *mut f32) -> i32;
    fn show(w: u32, h: u32) -> bool;
    fn visible() -> bool;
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
    fn theater_recenter();
    fn quick_reset();
    fn theater_cinema(enable: bool);
    fn theater_config(width: f32, dist: f32, curv: f32);
    fn theater_focus();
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
fn clock() -> String {
    let mut now = 0i64;
    let mut tm = Tm::default();
    if unsafe { time(&mut now); localtime_r(&now, &mut tm) }.is_null() {
        return String::new();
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
fn dock(ui: &mut Panel) -> bool {
    let mut left = -1.;
    let mut right = -1.;
    unsafe { controller_batteries(&mut left, &mut right) };
    let pct = |v: f32| (0. ..=1.).contains(&v).then(|| (v * 100.).round() as u8);
    let batteries = [pct(left), pct(right)];
    let clock = clock();
    let changed = batteries != ui.ctrl_bat || clock != ui.clock;
    ui.ctrl_bat = batteries;
    ui.clock = clock;
    changed
}
fn activate(ui: &mut Panel, command: Command) -> Option<Action> {
    let confirm = ui.confirm.take();
    ui.status = "";
    // The quick bar only covers the dock: anything that opens a page or the menu
    // first brings the full dashboard back.
    if matches!(command, Command::Go(_) | Command::Menu | Command::Steam) {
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
        Command::Menu => ui.menu = !ui.menu,
        Command::MenuDismiss => ui.menu = false,
        Command::LibraryTab(tab) => {
            ui.library_tab = tab;
            ui.reset_scroll()
        }
        Command::LibraryVr(vr) => {
            ui.library_vr = vr % 3;
            ui.reset_scroll()
        }
        Command::LibrarySort => {
            ui.library_alpha = !ui.library_alpha;
            ui.reset_scroll()
        }
        Command::HomeTab(tab) => {
            ui.home_tab = tab % 3;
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
            ui.status = "Theater size updated";
        }
        Command::TheaterDist(delta) => {
            let d = (ui.theater_d() + delta as f32 * 0.2).clamp(1.6, 4.0);
            ui.theater_width = ui.theater_w();
            ui.theater_dist = d;
            ui.theater_curve = ui.theater_c();
            ui.status = "Theater distance updated";
        }
        Command::TheaterCurve(delta) => {
            let c = (ui.theater_c() + delta as f32 * 0.06).clamp(0.0, 0.54);
            ui.theater_width = ui.theater_w();
            ui.theater_dist = ui.theater_d();
            ui.theater_curve = c;
            ui.status = "Theater curve updated";
        }
        Command::SelectScreen(idx) => {
            ui.active_screen = idx % 3;
            let (w, d, c) = match ui.active_screen {
                0 => (3.0, 2.6, 0.28), // Display 1 · Standard 16:9
                1 => (2.4, 2.2, 0.16), // Display 2 · Compact Desk
                _ => (4.2, 3.0, 0.42), // Cinema · Ultrawide IMAX
            };
            ui.theater_width = w;
            ui.theater_dist = d;
            ui.theater_curve = c;
            ui.status = match ui.active_screen {
                0 => "Display 1 (Standard)",
                1 => "Display 2 (Desk)",
                _ => "Cinema Screen (Large)",
            };
        }
        // "Connect" on a display: choose that screen and stream the PC desktop onto it. Outside a Steam Link VR
        // session (there the PC renders the scene itself, so there is no screen of ours to fill).
        Command::ScreenConnect(idx) => {
            let screen = idx % 3;
            ui.active_screen = screen;
            let (w, d, c) = match screen {
                0 => (3.0, 2.6, 0.28),
                1 => (2.4, 2.2, 0.16),
                _ => (4.2, 3.0, 0.42),
            };
            ui.theater_width = w;
            ui.theater_dist = d;
            ui.theater_curve = c;
            if ui.vr_stream_active {
                ui.status = "Steam Link VR owns the scene: this display is used by Theater next time";
            } else if ui.stream_active {
                // already connected: the running stream moves to this screen
                ui.status = "Screen changed";
            } else {
                ui.active_stream_name = "PC Desktop".into();
                ui.status = match screen {
                    0 => "Connecting Display 1…",
                    1 => "Connecting Display 2…",
                    _ => "Connecting the large cinema screen…",
                };
                return Some(Action::Desktop);
            }
        }
        Command::ResetPanel => {
            ui.status = "Position reset";
            ui.picking = false;
        }
        Command::PickApp(on) => {
            ui.picking = on;
            ui.status = if on {
                "Pick any PC app to add"
            } else {
                ""
            };
            ui.reset_scroll();
            ui.hover = None;
        }
        Command::TheaterRecenter => {
            ui.status = "Screen recentered";
        }
        Command::ToggleCinema => {
            ui.cinema_off = !ui.cinema_off;
            ui.status = if ui.cinema_on() {
                "3D Luxury Cinema enabled"
            } else {
                "Passthrough Theater enabled"
            };
        }
        Command::TheaterFocus => {
            ui.menu = false;
            ui.status = "Returning to Theater";
        }
        Command::Go(v) => {
            ui.menu = false;
            ui.picking = false;
            if ui.view != v {
                if ui.history.len() >= 16 {
                    ui.history.remove(0);
                }
                ui.history.push((ui.view, ui.scroll_target));
                ui.view = v;
                ui.reset_scroll();
                ui.hover = None;
            }
        }
        Command::Back => {
            ui.menu = false;
            if ui.quick {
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
        Command::Turn(right) => ui.nudge_scroll(right),
        Command::Key(c) => {
            if c == '<' {
                ui.query.pop();
            } else if ui.query.len() < 32 {
                ui.query.push(c)
            }
            ui.reset_scroll()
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
                ui.status = "Steam Link VR is running: stop it to use Theater";
                return None;
            }
            match a {
                Action::Desktop => {
                    ui.active_stream_name = "PC Desktop".into();
                    ui.status = "Connecting PC Desktop…";
                }
                Action::Stream(id) => {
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
                    pins_save(&ui.remote_recent);
                    ui.status = "Launching on PC…";
                }
                Action::StopStream => {
                    ui.active_stream_name.clear();
                    ui.status = "Disconnecting PC…";
                }
                Action::VrStream => {
                    ui.active_stream_name = "SteamVR on PC".into();
                    ui.status = "Starting Steam Link VR on PC…";
                }
                Action::StopVrStream => {
                    ui.active_stream_name.clear();
                    ui.status = "Stopping Steam Link VR…";
                }
                _ => ui.status = "Requesting…",
            }
            return Some(a);
        }
        _ => (),
    }
    None
}
fn run() -> Result<()> {
    let resident = std::env::var_os("Q1_HOME_SERVICE").is_some();
    let mut ui = Panel::default();
    ui.remote_recent = pins_load();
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
                let list = device::games();
                let catalog = library::load(&list);
                let posts = news::load();
                let avatar = library::avatar();
                let friends = View::Friends.fetch(false);
                (list, catalog, posts, avatar, friends)
            })
            .ok()
    };
    let mut loading = refresh();
    ui.status = "Loading library…";
    renderer.draw(H, |p| ui.paint(p, true))?;
    if unsafe { bar_active() } && ui.paint_bar(&mut bar) {
        unsafe { bar_submit(bar.as_ptr(), ui::BAR_W, ui::BAR_H) };
    }
    if !unsafe { show(W, H) } {
        return Err(ash::vk::Result::ERROR_INITIALIZATION_FAILED);
    }
    let mut last = Instant::now();
    let mut stats = last;
    let mut dock_time = last;
    let mut games = last;
    let mut worker: Option<thread::JoinHandle<(bool, bool)>> = None;
    let mut streaming = false;
    let mut dirty = false;
    let mut header = false;
    let mut confirm_time = last;
    let mut idle = false;
    let mut page_task = None;
    let mut requested = None;
    let mut page_time = last;
    let mut shown = false;
    loop {
        let active =
            unsafe { visible() } && !std::path::Path::new("/tmp/quest1-panels-off").exists();
        let streaming_now = unsafe { stream_active() };
        let vr_now = unsafe { vr_stream_active() };
        if vr_now != ui.vr_stream_active {
            ui.vr_stream_active = vr_now;
            dirty = true;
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
        if active {
            if idle {
                idle = false;
                dirty = true;
                games = Instant::now() - Duration::from_secs(30)
            }
            last = Instant::now()
        } else {
            if last.elapsed() > Duration::from_secs(10) && worker.is_none() {
                if !resident {
                    return Ok(());
                }
                if !idle {
                    ui.covers = Default::default();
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
            let (ok, refresh_page) = worker.take().unwrap().join().unwrap_or((false, false));
            ui.status = match (streaming, ok) {
                (true, true) => "PC stream starting in Theater…",
                (true, false) => "Check Steam Link on PC",
                (false, true) => "Request sent",
                _ => "Action unavailable",
            };
            if refresh_page {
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
            if !active {
                continue;
            }
            // 1/2/3 are the main panel, 4/5/6 the bar overlay, 7/8 the quick panel.
            let hit = match event {
                4 | 5 => ui.hit_bar(x, y),
                1 | 2 | 7 | 8 => ui.hit(x, y),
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
            // The bar is 56 px tall: a page or the menu opens in the quick panel.
            if matches!(event, 4 | 5)
                && let Some((_, cmd)) = hit
                && matches!(cmd, Command::Go(_) | Command::Menu | Command::Steam)
            {
                unsafe { quick_show() };
            }
            // Smoothly scroll the active list/grid; accumulate all deltas in the frame.
            if event == 3 {
                ui.scroll_by(x, y);
                dirty = true;
                continue;
            }
            if matches!(event, 2 | 5 | 8)
                && let Some((_, cmd)) = hit
            {
                if worker.is_some() {
                    continue;
                }
                if cmd == Command::Close {
                    ui.menu = false;
                    unsafe {
                        dashboard_action(false);
                    }
                    if !resident {
                        return Ok(());
                    }
                    break;
                }
                if cmd == Command::AcceptSteam {
                    if std::mem::take(&mut ui.warning) && !unsafe { dashboard_action(true) } {
                        ui.status = "Steam is unavailable"
                    }
                    ui.hover = None;
                    dirty = true;
                    break;
                }
                if cmd == Command::RefreshPage {
                    ui.wifi_rescan = ui.view == View::Wifi;
                    ui.status = "Refreshing…";
                    page_time = Instant::now() - Duration::from_secs(60);
                    dirty = true;
                    break;
                }
                if let Command::RowAction(idx) = cmd {
                    if let Some(row) = ui.rows.get(idx).cloned()
                        && !row.key.is_empty()
                    {
                        let view = ui.view;
                        streaming = false;
                        ui.status = if view == View::Wifi {
                            "Connecting to Wi-Fi…"
                        } else if row.active {
                            "Disconnecting…"
                        } else {
                            "Connecting…"
                        };
                        worker = thread::Builder::new()
                            .stack_size(512 * 1024)
                            .spawn(move || {
                                let ok = match view {
                                    View::Wifi => device::connect_wifi(&row.key),
                                    View::Blue => device::toggle_bluetooth(&row.key, !row.active),
                                    _ => false,
                                };
                                (ok, true)
                            })
                            .ok();
                        if worker.is_none() {
                            ui.status = "Action unavailable";
                        }
                        dirty = true;
                    }
                    break;
                }
                if let Some(action) = activate(&mut ui, cmd) {
                    streaming = matches!(action, Action::Stream(_) | Action::Desktop);
                    worker = thread::Builder::new()
                        .stack_size(512 * 1024)
                        .spawn(move || (device::perform(action), false))
                        .ok();
                    if worker.is_none() {
                        ui.status = "Action unavailable"
                    }
                }
                match cmd {
                    Command::TheaterRecenter => unsafe { theater_recenter() },
                    Command::ResetPanel => unsafe { quick_reset() },
                    Command::ToggleCinema => unsafe { theater_cinema(ui.cinema_on()) },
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
        if active {
            if dock_time.elapsed() >= Duration::from_secs(10) {
                dirty |= dock(&mut ui);
                dock_time = Instant::now();
            }
            if matches!(ui.view, View::Controls | View::Performance | View::Power)
                && stats.elapsed() >= Duration::from_secs(2)
            {
                let s = device::sample(&mut previous, &mut counter);
                dirty |= s.refresh != ui.stats.refresh
                    || s.hands != ui.stats.hands
                    || s.room != ui.stats.room
                    || s.link != ui.stats.link;
                header |= s != ui.stats;
                ui.stats = s;
                stats = Instant::now()
            }
            if requested != Some(ui.view) {
                ui.rows.clear();
                requested = Some(ui.view);
                page_time = Instant::now() - Duration::from_secs(60);
            }
            if ui.view.remote_rows()
                && page_task.is_none()
                && page_time.elapsed() >= Duration::from_secs(30)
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
            } else if ui.view == View::Home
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
            if loading.is_none() && games.elapsed() >= Duration::from_secs(30) {
                loading = refresh();
                games = Instant::now();
            }
        }
        if page_task.as_ref().is_some_and(|w| w.is_finished())
            && let Ok((view, rows)) = page_task.take().unwrap().join()
            && !idle
        {
            if let Some(ref list) = rows {
                if view == View::Friends {
                    ui.home_friends = list.clone();
                } else if view == View::Store {
                    ui.home_recommended = list.clone();
                }
            }
            if ui.view == view {
                ui.status = if rows.is_some() {
                    ""
                } else {
                    "Data unavailable"
                };
                ui.rows = rows.unwrap_or_default();
                dirty = true;
            } else if ui.view == View::Home && view == View::Store && rows.is_some() {
                dirty = true;
            }
        }
        if loading.as_ref().is_some_and(|w| w.is_finished())
            && let Ok((list, catalog, posts, avatar, friends)) = loading.take().unwrap().join()
        {
            if ui.status == "Loading library…" {
                ui.status = ""
            }
            dirty = true;
            ui.catalog = catalog;
            ui.posts = posts;
            ui.avatar = avatar;
            if let Some(friends) = friends {
                ui.home_friends = friends;
            }
            ui.covers = crate::art::Cache::default();
            ui.games = list;
            games = Instant::now()
        }
        let scrolling = ui.tick_scroll();
        if scrolling {
            dirty = true;
        }
        if active && (dirty || header) {
            let full = dirty || ui.warning || ui.view != View::Controls;
            renderer.draw(if full { H } else { ui::HEADER }, |p| ui.paint(p, full))?;
            if full && unsafe { bar_active() } && ui.paint_bar(&mut bar) {
                unsafe { bar_submit(bar.as_ptr(), ui::BAR_W, ui::BAR_H) };
            }
            dirty = false;
            header = false
        }
        // Closed or panels off: 4 Hz is enough to notice the dashboard opening and
        // cuts the resident wakeups from 12.5 to 4 a second. During smooth scrolling,
        // pace at ~72 Hz (14 ms) to match the headset panels.
        if scrolling || active {
            thread::sleep(Duration::from_millis(if scrolling { 14 } else { 20 }));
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
    assert!(ui.paint(&mut pixels, true));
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
    assert_eq!(activate(&mut ui, Command::Run(Action::Desktop)), Some(Action::Desktop));
    assert_eq!(ui.active_stream_name, "PC Desktop");
    assert_eq!(activate(&mut ui, Command::Run(Action::Stream(77))), Some(Action::Stream(77)));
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
    assert!(ui.paint(&mut pixels, true));
    assert!(ui.targets.iter().any(|(_, c)| *c == Command::TheaterFocus));
    assert!(ui.targets.iter().any(|(_, c)| *c == Command::TheaterRecenter));
    assert!(ui.targets.iter().any(|(_, c)| *c == Command::ToggleCinema));
    assert!(ui.targets.iter().any(|(_, c)| *c == Command::Run(Action::StopStream)));

    assert!(ui.cinema_on());
    activate(&mut ui, Command::ToggleCinema);
    assert!(!ui.cinema_on());
    activate(&mut ui, Command::ToggleCinema);
    assert!(ui.cinema_on());

    assert_eq!(activate(&mut ui, Command::Run(Action::StopStream)), Some(Action::StopStream));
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
    ui.games.push((10, "Test VR".into()));
    let mut buf = vec![0; memory::BYTES];
    let views = [
        View::Home,
        View::Library,
        View::Pc,
        View::Search,
        View::Game(10),
        View::Controls,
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
        View::Link,
    ];
    for view in views {
        ui.view = view;
        ui.warning = false;
        assert!(ui.paint(&mut buf, true));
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
    assert!(ui.paint(&mut buf, true));
    assert!(ui.targets.iter().any(|t| t.1 == Command::Cancel));
    assert!(ui.targets.iter().any(|t| t.1 == Command::AcceptSteam));
    assert!(ui.targets.len() == 2);
    activate(&mut ui, Command::Cancel);
    assert!(!ui.warning);
}
