//! q1-control: the standalone Quest 1 controller on the PC — a small gpui window that polls the
//! headset's status over SSH (`headset::sample`), sends actions (`headset::recover`,
//! `headset::update_run`, ...) and manages the wireless pairing (`headset::pair`,
//! `headset::connection`, `headset::discovery`, `headset::unpair`). Every request is one
//! `tools/qsh.py` invocation; nothing here holds SSH keys or runs a daemon. The headset-side
//! panels live in `src/dashboard` (q1-dashboard) and the installer in `app/`; this app is the
//! PC's controller only.
//!
//! 2026-12-17: the layout adapts to any window size and DPI. The title bar and the status
//! footer are pinned, the panels between them scroll, and the metric tiles and buttons wrap on
//! narrow windows, so the status line is never clipped (Hyprland and HiDPI monitors).
mod headset;
use headset::{Stats, Unit, Update, UNITS, RESTARTABLE};
use gpui::{div, prelude::*, px, rgb, *};
use std::time::Duration;

/// Interval between status samples.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(2);
/// Samples between refreshes of the health and update panels.
const PANEL_REFRESH_EVERY: u64 = 15;
/// The message a failed poll leaves. 2026-12-17: it stayed on screen after the headset came
/// back; the poll now clears it when the headset answers again.
const POLL_FAILED: &str = "Status poll failed   /   Check the headset and the pairing";

/// The actions the window sends, each one qsh.py invocation.
#[derive(Clone, Copy, PartialEq)]
enum Action {
    Pair,
    Connection,
    Discovery,
    Unpair,
    /// Restart a tracked unit (its index in `headset::UNITS`).
    Recover(usize),
    Reports,
    Check,
    Update,
    Rollback,
}

/// The destructive actions that ask for a second click first.
#[derive(Clone, Copy, PartialEq)]
enum Confirm {
    Unpair,
    Update,
    Rollback,
}

/// Window state: latest sample, the health and update panels, the pairing state, the pending
/// confirmation and the busy flag (one request at a time).
struct Controller {
    bundle: Option<headset::Bundle>,
    stats: Stats,
    units: Vec<Unit>,
    update: Update,
    paired: Option<bool>,
    status: String,
    confirm: Option<Confirm>,
    busy: bool,
}

impl Controller {
    fn new(cx: &mut Context<Self>) -> Self {
        // Unpack qsh.py and the headset scripts once; without them nothing can be sent.
        let bundle = headset::prepare().ok();
        let status = if bundle.is_some() {
            String::new()
        } else {
            "Could not unpack tools/qsh.py   /   Check the temporary folder".into()
        };
        // Background loop: status every SAMPLE_INTERVAL, the health and update panels every
        // PANEL_REFRESH_EVERY ticks (the dashboard's shape: the CPU counters are copied into
        // each poll and handed back, so no borrow fights the render).
        cx.spawn(async move |this, cx| {
            let bundle = this.update(cx, |t, _| t.bundle.clone()).ok().flatten();
            let Some(bundle) = bundle else { return };
            let mut previous: Option<(u64, u64)> = None;
            let mut ticks = 0u64;
            loop {
                // an owned copy per poll: Bundle implements Drop, so the poll must not borrow it
                let path = bundle.path().to_path_buf();
                let (stats, units, update, prev) = cx
                    .background_spawn(async move {
                        let stats = headset::sample(&path, &mut previous).ok();
                        let units = if ticks % PANEL_REFRESH_EVERY == 0 {
                            headset::health(&path).ok()
                        } else {
                            None
                        };
                        let update = if ticks % PANEL_REFRESH_EVERY == 0 {
                            headset::update_info(&path).ok()
                        } else {
                            None
                        };
                        (stats, units, update, previous)
                    })
                    .await;
                previous = prev;
                let failed = stats.is_none() && ticks > 0;
                if this
                    .update(cx, |this, cx| {
                        if let Some(s) = stats {
                            this.stats = s;
                            // 2026-12-17: recovery clears the stale failure message; any other
                            // message (an action's reply) stays until its own next event.
                            if this.status == POLL_FAILED {
                                this.status = String::new();
                            }
                        } else if failed {
                            this.status = POLL_FAILED.into();
                        }
                        if let Some(u) = units {
                            this.units = u;
                        }
                        if let Some(u) = update {
                            this.update = u;
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                ticks += 1;
                cx.background_executor().timer(SAMPLE_INTERVAL).await;
            }
        })
        .detach();
        // 2026-12-17: probe the pairing state once at startup so the window reflects reality
        // instead of "unknown" until the user presses Connection: the headset may already answer
        // after a controller restart, and qsh.py's first-use auto-connect may pair on its own
        // (the flashing step installed this PC's key). The probe never blocks the window.
        cx.spawn(async move |this, cx| {
            let bundle = this.update(cx, |t, _| t.bundle.clone()).ok().flatten();
            let Some(bundle) = bundle else { return };
            let path = bundle.path().to_path_buf();
            let reply = cx.background_spawn(async move { headset::connection(&path) }).await;
            let _ = this
                .update(cx, |this, cx| {
                    if let Ok(r) = reply {
                        this.paired = Some(r.code == 0);
                    }
                    cx.notify();
                })
                .is_err();
        })
        .detach();
        Self {
            bundle,
            stats: Stats::default(),
            units: vec![],
            update: Update::default(),
            paired: None,
            status,
            confirm: None,
            busy: false,
        }
    }
}

/// Runs one action: confirmation first for the destructive ones, then one qsh.py invocation in
/// the background; only one request is in flight at a time.
fn act(this: &mut Controller, a: Action, cx: &mut Context<Controller>) {
    if this.busy || this.bundle.is_none() {
        return;
    }
    let ask = match a {
        Action::Unpair => Some(Confirm::Unpair),
        Action::Update => Some(Confirm::Update),
        Action::Rollback => Some(Confirm::Rollback),
        _ => None,
    };
    if let Some(c) = ask {
        if this.confirm != Some(c) {
            this.confirm = Some(c);
            this.status = match c {
                Confirm::Unpair => "Press again to confirm, or Cancel. USB will be needed to pair again.".to_owned(),
                Confirm::Update => "Press again to confirm: the headset downloads, stops the VR stack and reboots.".to_owned(),
                Confirm::Rollback => "Press again to confirm: the saved system is restored and the headset reboots.".to_owned(),
            }
            .into();
            cx.notify();
            return;
        }
    }
    this.confirm = None;
    this.busy = true;
    this.status = "Connecting…".into();
    cx.notify();
    let bundle = this.bundle.clone();
    cx.spawn(async move |this, cx| {
        let reply = match bundle {
            Some(b) => cx.background_spawn(async move { run(a, b.path()) }).await,
            None => Err(std::io::Error::other("no bundle")),
        };
        let _ = this.update(cx, |this, cx| {
            this.busy = false;
            // The pairing state follows the wireless operations, read before the reply is moved.
            let paired = match a {
                Action::Connection => reply.as_ref().ok().map(|r| r.code == 0),
                Action::Unpair => Some(false),
                _ => None,
            };
            this.status = match reply {
                Ok(r) if r.code == 0 => first_line(&r.out).unwrap_or("Done").to_owned(),
                Ok(r) => first_line(&r.err)
                    .or_else(|| first_line(&r.out))
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("Failed (exit {})", r.code)),
                Err(e) => format!("Request failed: {e}"),
            };
            if paired.is_some() {
                this.paired = paired;
            }
            cx.notify()
        });
    })
    .detach();
}

/// One qsh.py invocation per action.
fn run(a: Action, bundle: &std::path::Path) -> std::io::Result<headset::Reply> {
    match a {
        Action::Pair => headset::pair(bundle),
        Action::Connection => headset::connection(bundle),
        Action::Discovery => headset::discovery(bundle),
        Action::Unpair => headset::unpair(bundle),
        Action::Recover(i) => headset::recover(bundle, UNITS[i]),
        Action::Reports => headset::reports(bundle),
        Action::Check => headset::update_check(bundle),
        Action::Update => headset::update_run(bundle, false),
        Action::Rollback => headset::update_run(bundle, true),
    }
}

fn first_line(text: &str) -> Option<&str> {
    text.lines().find(|l| !l.trim().is_empty()).map(str::trim)
}

/// Small muted caption above a group of controls.
fn label(s: &str) -> impl IntoElement {
    div()
        .text_color(rgb(0x89aaba))
        .text_size(px(13.))
        .child(s.to_owned())
}

/// Horizontal row of controls.
fn line() -> Div {
    div().flex().items_center().gap_2().w_full()
}

/// A metric tile: caption on top, value below (an em dash while unavailable). The row wraps
/// (`flex_wrap`) and this tile keeps a minimum width, so tiles stay readable on narrow windows.
fn metric(name: &str, value: &str) -> Div {
    div()
        .flex_1()
        .min_w(px(100.))
        .flex()
        .flex_col()
        .p_3()
        .gap_1()
        .rounded_lg()
        .bg(rgb(0x112936))
        .child(label(name))
        .child(div().text_size(px(19.)).child(value.to_owned()))
}

/// One action button; while awaiting confirmation it turns red and reads "Confirm". The row
/// wraps and this button keeps a minimum width, so labels stay readable on narrow windows.
fn button(
    id: usize,
    title: impl Into<String>,
    a: Action,
    confirm: bool,
    cx: &mut Context<Controller>,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .flex_1()
        .min_w(px(130.))
        .items_center()
        .justify_center()
        .h(px(42.))
        .rounded_lg()
        .bg(rgb(if confirm { 0x9c453b } else { 0x1a3745 }))
        .hover(|s| s.bg(rgb(if confirm { 0xc95641 } else { 0x24536b })))
        .cursor_pointer()
        .text_color(rgb(0xf1fafa))
        .text_size(px(15.))
        .child(if confirm { "Confirm".into() } else { title.into() })
        .on_click(cx.listener(move |this, _, _, cx| act(this, a, cx)))
}

/// One tracked unit's health row: name, state, restarts and memory, with a restart button for
/// the two interface units.
fn unit_row(unit: &Unit, restartable: bool, cx: &mut Context<Controller>) -> impl IntoElement {
    let mut row = line()
        .child(div().flex_1().child(unit.name.clone()))
        .child(
            div()
                .text_color(rgb(if unit.state == "active" { 0x7be7d0 } else { 0xf7be70 }))
                .child(unit.state.clone()),
        )
        .child(label(&format!("{} restarts", unit.restarts)))
        .child(label(&format!(
            "{} MiB",
            unit.mib.map_or_else(|| "—".to_owned(), |m| m.to_string())
        )));
    if restartable {
        if let Some(index) = UNITS.iter().position(|u| *u == unit.name) {
            let a = Action::Recover(index);
            row = row.child(
                div()
                    .id(200 + index)
                    .px_3()
                    .py_1()
                    .rounded_lg()
                    .bg(rgb(0x1a3745))
                    .hover(|s| s.bg(rgb(0x24536b)))
                    .cursor_pointer()
                    .text_color(rgb(0xf1fafa))
                    .child("Restart")
                    .on_click(cx.listener(move |this, _, _, cx| act(this, a, cx))),
            );
        }
    }
    row
}

impl Render for Controller {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.stats;
        let confirm = self.confirm;
        // The metric row: the headset's current status. It wraps on narrow windows.
        let metrics = line()
            .flex_wrap()
            .child(metric(
                "BATTERY",
                &match s.battery {
                    Some(b) => format!("{}%{}", b, if s.charging { "  ·  charging" } else { "" }),
                    None => "—".into(),
                },
            ))
            .child(metric(
                "MEMORY",
                &match (s.ram_used, s.ram_total) {
                    (Some(u), Some(t)) => format!("{} / {} MiB", u, t),
                    _ => "—".into(),
                },
            ))
            .child(metric(
                "GPU",
                &s.gpu.map_or_else(|| "—".into(), |v| format!("{v:.0} %")),
            ))
            .child(metric(
                "SoC",
                &s.soc_c.map_or_else(|| "—".into(), |v| format!("{v:.0} °C")),
            ))
            .child(metric(
                "DISPLAY",
                &if s.panels_off {
                    "panels off".to_owned()
                } else {
                    s.fps.map_or_else(|| "—".to_owned(), |v| format!("{v:.0} Hz"))
                },
            ))
            .child(metric(
                "CPU",
                &s.cpu.map_or_else(|| "—".into(), |v| format!("{v:.0} %")),
            ));
        // Wireless management: pair once over USB, then keep the Quest and the PC on one network.
        let wireless = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(label("WIRELESS"))
            .child(
                line()
                    .flex_wrap()
                    .child(button(1, "Pair over USB", Action::Pair, false, cx))
                    .child(button(2, "Check connection", Action::Connection, false, cx))
                    .child(button(3, "Enable discovery", Action::Discovery, false, cx))
                    .child(button(4, "Unpair", Action::Unpair, confirm == Some(Confirm::Unpair), cx)),
            );
        // Actions: the tracked services and the crash reports.
        let mut units = div().flex().flex_col().gap_1();
        if self.units.is_empty() {
            units = units.child(label("No service information yet"));
        }
        for (i, unit) in self.units.iter().enumerate() {
            units = units.child(unit_row(unit, i < RESTARTABLE, cx));
        }
        let headset_actions = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(label("HEADSET"))
            .child(units)
            .child(line().child(button(10, "Enable crash reports", Action::Reports, false, cx)));
        // Updates: the updater's state, then check, install and roll back. The install and the
        // rollback need a full install, a clear updater job and (for the rollback) a backup.
        let free = !self.update.pending && self.update.job == "inactive";
        let updates = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(label("UPDATES"))
            .child(div().text_size(px(13.)).child(if self.update.status.is_empty() {
                "Updater state unknown".into()
            } else {
                self.update.status.clone()
            }))
            .child(
                line()
                    .flex_wrap()
                    .child(button(11, "Check for updates", Action::Check, false, cx))
                    .child(update_button(
                        12,
                        "Install update",
                        0x1a3745,
                        0xf1fafa,
                        self.update.full && free,
                        Action::Update,
                        cx,
                    ))
                    .child(update_button(
                        13,
                        "Roll back",
                        0x39232a,
                        0xffb6bb,
                        self.update.full && self.update.backup && free,
                        Action::Rollback,
                        cx,
                    )),
            );
        // Status line, plus a Cancel link while an action waits for confirmation.
        let mut footer = line().child(label(&self.status));
        if self.confirm.is_some() {
            footer = footer.child(
                div()
                    .id("cancel")
                    .cursor_pointer()
                    .p_2()
                    .child("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.confirm = None;
                        this.status.clear();
                        cx.notify()
                    })),
            );
        }
        // Pinned title bar, scrollable panels, pinned status footer: the status line is always
        // visible and the panels fit any window height.
        div()
            .size_full()
            .bg(rgb(0x081923))
            .text_color(rgb(0xf3fafb))
            .flex()
            .flex_col()
            .child(
                div()
                    .px_6()
                    .pt_5()
                    .pb_3()
                    .child(
                        line()
                            .justify_between()
                            .child(div().text_size(px(26.)).child("Quest 1"))
                            .child(match self.paired {
                                Some(true) => div().text_color(rgb(0x7be7d0)).child("Paired over Wi-Fi"),
                                Some(false) => div().text_color(rgb(0xf7be70)).child("Not paired"),
                                None => div().text_color(rgb(0x89aaba)).child("Checking…"),
                            })
                            .child(
                                div()
                                    .id("exit")
                                    .cursor_pointer()
                                    .rounded_lg()
                                    .px_4()
                                    .py_2()
                                    .bg(rgb(0x1a3745))
                                    .child("Close")
                                    .on_click(cx.listener(|_, _, _, cx| cx.quit())),
                            ),
                    ),
            )
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .overflow_y_scroll()
                    .px_6()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(metrics)
                    .child(wireless)
                    .child(headset_actions)
                    .child(updates),
            )
            .child(
                div().px_6().pt_3().pb_5().child(footer),
            )
    }
}

/// The install and roll back buttons: dimmed while their gate is closed, confirmation on click.
/// They keep a minimum width and the row wraps, so labels stay readable on narrow windows.
fn update_button(
    id: usize,
    title: impl Into<String>,
    bg: u32,
    fg: u32,
    enabled: bool,
    a: Action,
    cx: &mut Context<Controller>,
) -> impl IntoElement {
    div()
        .id(id)
        .flex()
        .flex_1()
        .min_w(px(130.))
        .items_center()
        .justify_center()
        .h(px(42.))
        .rounded_lg()
        .bg(rgb(if enabled { bg } else { 0x14202a }))
        .cursor_pointer()
        .text_color(rgb(fg))
        .text_size(px(15.))
        .child(title.into())
        .on_click(cx.listener(move |this, _, _, cx| {
            if enabled {
                act(this, a, cx)
            }
        }))
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(920.), px(700.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Quest 1 Controller");
                cx.new(Controller::new)
            },
        )
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        cx.activate(true);
    });
}