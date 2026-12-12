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
}
fn activate(ui: &mut Panel, command: Command) -> Option<Action> {
    let confirm = ui.confirm.take();
    ui.status = "";
    match command {
        Command::Go(v) => {
            if ui.view != v {
                if ui.history.len() >= 16 {
                    ui.history.remove(0);
                }
                ui.history.push((ui.view, ui.offset));
                ui.view = v;
                ui.offset = 0;
                ui.hover = None;
            }
        }
        Command::Back => {
            (ui.view, ui.offset) = ui.history.pop().unwrap_or_default();
            ui.hover = None
        }
        Command::Turn(right) => {
            let step = ui.step();
            ui.offset = if right {
                ui.offset.saturating_add(step)
            } else {
                ui.offset.saturating_sub(step)
            };
        }
        Command::Key(c) => {
            if c == '<' {
                ui.query.pop();
            } else if ui.query.len() < 32 {
                ui.query.push(c)
            }
            ui.offset = 0
        }
        Command::Prev => ui.page = ui.page.saturating_sub(1),
        Command::Next => ui.page = (ui.page + 1).min(ui.games.len().saturating_sub(1) / 4),
        Command::Run(a @ (Action::Power | Action::Sleep)) if confirm != Some(a) => {
            ui.confirm = Some(a);
            ui.status = "Press again to confirm"
        }
        Command::Run(a) => {
            ui.status = "Requesting…";
            return Some(a);
        }
        _ => (),
    }
    None
}
fn run() -> Result<()> {
    let mut ui = Panel::default();
    let mut previous = None;
    let mut counter = 0;
    let mut renderer = gpu::Renderer::new()?;
    ui.stats = device::sample(&mut previous, &mut counter);
    let refresh = || {
        thread::Builder::new()
            .stack_size(1024 * 1024)
            .spawn(|| {
                let list = device::games();
                let catalog = library::load(&list);
                (list, catalog, news::load())
            })
            .ok()
    };
    let mut loading = refresh();
    ui.status = "Loading library…";
    renderer.draw(H, |p| ui.paint(p, true))?;
    if !unsafe { show(W, H) } {
        return Err(ash::vk::Result::ERROR_INITIALIZATION_FAILED);
    }
    let mut last = Instant::now();
    let mut stats = last;
    let mut games = last;
    let mut worker: Option<thread::JoinHandle<bool>> = None;
    let mut streaming = false;
    let mut dirty = false;
    let mut header = false;
    let mut confirm_time = last;
    loop {
        let active =
            unsafe { visible() } && !std::path::Path::new("/tmp/quest1-panels-off").exists();
        if active {
            last = Instant::now()
        } else {
            if last.elapsed() > Duration::from_secs(10) && worker.is_none() {
                return Ok(());
            }
            if ui.confirm.take().is_some() {
                ui.status = "";
                dirty = true
            }
        }
        if worker.as_ref().is_some_and(|w| w.is_finished()) {
            ui.status = match (streaming, worker.take().unwrap().join().unwrap_or(false)) {
                (true, true) => "PC launch requested",
                (true, false) => "Check Steam Link on PC",
                (false, true) => "Request sent",
                _ => "Action unavailable",
            };
            dirty = true;
            stats = Instant::now() - Duration::from_secs(2);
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
            let hit = ui.hit(x, y);
            let hover = hit.map(|v| v.0);
            if hover != ui.hover {
                ui.hover = hover;
                dirty = true
            }
            if event == 2
                && let Some((_, cmd)) = hit
            {
                if worker.is_some() {
                    continue;
                }
                if cmd == Command::Close {
                    return Ok(());
                }
                if let Some(action) = activate(&mut ui, cmd) {
                    streaming = matches!(action, Action::Stream(_));
                    worker = thread::Builder::new()
                        .stack_size(512 * 1024)
                        .spawn(move || device::perform(action))
                        .ok();
                    if worker.is_none() {
                        ui.status = "Action unavailable"
                    }
                }
                confirm_time = Instant::now();
                dirty = true;
                break;
            }
        }
        if active {
            if ui.view == View::Controls && stats.elapsed() >= Duration::from_secs(2) {
                let s = device::sample(&mut previous, &mut counter);
                dirty |= s.refresh != ui.stats.refresh
                    || s.hands != ui.stats.hands
                    || s.room != ui.stats.room
                    || s.link != ui.stats.link;
                header |= s != ui.stats;
                ui.stats = s;
                stats = Instant::now()
            }
            if loading.is_none() && games.elapsed() >= Duration::from_secs(30) {
                loading = refresh();
                games = Instant::now();
            }
        }
        if loading.as_ref().is_some_and(|w| w.is_finished())
            && let Ok((list, catalog, posts)) = loading.take().unwrap().join()
        {
            if ui.status == "Loading library…" {
                ui.status = ""
            }
            dirty = true;
            ui.catalog = catalog;
            ui.posts = posts;
            ui.covers = crate::art::Cache::default();
            ui.games = list;
            ui.page = ui.page.min(ui.games.len().saturating_sub(1) / 4);
            games = Instant::now()
        }
        if active && (dirty || header) {
            let full = dirty || ui.view != View::Controls;
            renderer.draw(if full { H } else { ui::HEADER }, |p| ui.paint(p, full))?;
            dirty = false;
            header = false
        }
        thread::sleep(Duration::from_millis(if active { 20 } else { 250 }));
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
fn controls() {
    let mut ui = Panel::default();
    let power = Command::Run(Action::Power);
    assert!(activate(&mut ui, power).is_none());
    activate(&mut ui, Command::Cancel);
    assert!(activate(&mut ui, power).is_none());
    assert!(activate(&mut ui, power) == Some(Action::Power));
    assert!(activate(&mut ui, Command::Run(Action::Mute)) == Some(Action::Mute));
}
