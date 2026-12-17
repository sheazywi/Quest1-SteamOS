//! q1-dashboard: the flat (non-VR) Quest 1 control panel, a small gpui window that polls the
//! headset's status (`device::sample`) and sends actions (`device::perform`). The VR dashboard
//! lives in `dashboard/vr` and shares `device.rs`.
mod device;
use device::{Action, Stats};
use gpui::{div, prelude::*, px, rgb, *};
use std::time::Duration;

/// Interval between status samples.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(2);
/// Samples between refreshes of the installed-games list.
const GAMES_REFRESH_EVERY: u64 = 30;
/// Installed games listed per page.
const GAMES_PER_PAGE: usize = 4;

/// Window state: latest headset sample, the paged game list, and the pending confirmation.
struct Dashboard {
    stats: Stats,
    games: Vec<(u32, String)>,
    page: usize,
    status: String,
    confirm: Option<Action>,
    busy: bool,
}

impl Dashboard {
    fn new(cx: &mut Context<Self>) -> Self {
        // Background loop: status every `SAMPLE_INTERVAL`, the game list every
        // `GAMES_REFRESH_EVERY` ticks.
        cx.spawn(async move |this, cx| {
            let mut previous = None;
            let mut submit = 0;
            let mut ticks = 0;
            loop {
                let (sample, prev, count, list) = cx
                    .background_spawn(async move {
                        let stats = device::sample(&mut previous, &mut submit);
                        (
                            stats,
                            previous,
                            submit,
                            (ticks % GAMES_REFRESH_EVERY == 0).then(device::games),
                        )
                    })
                    .await;
                previous = prev;
                submit = count;
                if this
                    .update(cx, |this, cx| {
                        let changed = this.stats != sample;
                        this.stats = sample;
                        if let Some(list) = list {
                            this.games = list;
                            this.page = this
                                .page
                                .min(this.games.len().saturating_sub(1) / GAMES_PER_PAGE);
                        }
                        if changed || ticks % GAMES_REFRESH_EVERY == 0 {
                            cx.notify()
                        }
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
        Self {
            stats: Stats::default(),
            games: vec![],
            page: 0,
            status: if cfg!(target_os = "linux") {
                String::new()
            } else {
                "PC preview   /   Headset controls unavailable".into()
            },
            confirm: None,
            busy: false,
        }
    }

    /// Runs an action, asking for a second click first for destructive Sleep/Power actions;
    /// only one request is in flight at a time.
    fn act(&mut self, a: Action, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if matches!(a, Action::Sleep | Action::Power) && self.confirm != Some(a) {
            self.confirm = Some(a);
            self.status = "Press again to confirm or select Cancel".into();
            cx.notify();
            return;
        }
        self.confirm = None;
        self.busy = true;
        self.status = "Requesting…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let ok = cx.background_spawn(async move { device::perform(a) }).await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.status = if ok {
                    "Request sent"
                } else {
                    "Unavailable   /   Check headset permissions and settings"
                }
                .into();
                cx.notify()
            });
        })
        .detach();
    }

    /// One action button; while awaiting confirmation it turns red and reads "Confirm".
    fn button(
        &self,
        id: usize,
        title: impl Into<String>,
        a: Action,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let confirm = self.confirm == Some(a);
        div()
            .id(id)
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_center()
            .h(px(50.))
            .rounded_lg()
            .bg(rgb(if confirm { 0x9c453b } else { 0x1a3745 }))
            .hover(|s| s.bg(rgb(if confirm { 0xc95641 } else { 0x24536b })))
            .cursor_pointer()
            .text_color(rgb(0xf1fafa))
            .text_size(px(17.))
            .child(if confirm {
                "Confirm".into()
            } else {
                title.into()
            })
            .on_click(cx.listener(move |this, _, _, cx| this.act(a, cx)))
    }
}

/// Small muted caption above a group of controls.
fn label(s: &str) -> impl IntoElement {
    div()
        .text_color(rgb(0x89aaba))
        .text_size(px(14.))
        .child(s.to_owned())
}

/// Horizontal row of controls.
fn line() -> Div {
    div().flex().items_center().gap_2().w_full()
}

/// A metric tile: caption on top, value below (an em dash while unavailable).
fn metric(name: &str, s: &str) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .p_3()
        .gap_1()
        .rounded_lg()
        .bg(rgb(0x112936))
        .child(label(name))
        .child(
            div()
                .text_size(px(21.))
                .child(if s.is_empty() { "—" } else { s }.to_owned()),
        )
}

impl Render for Dashboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use Action::*;
        let s = &self.stats;
        // Left column: the Steam library button and one page of installed games.
        let mut library = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_2()
            .min_w_0()
            .child(label("INSTALLED"))
            .child(line().child(self.button(1, "Steam library", Library, cx)));
        if self.games.is_empty() {
            library = library.child(div().py_4().child(label("No local games found")))
        }
        for (i, (id, title)) in self
            .games
            .iter()
            .skip(self.page * GAMES_PER_PAGE)
            .take(GAMES_PER_PAGE)
            .enumerate()
        {
            library = library.child(div().flex().child(self.button(
                i + 20,
                title.chars().take(30).collect::<String>(),
                Start(*id),
                cx,
            )));
        }
        if self.games.len() > GAMES_PER_PAGE {
            let mut nav = line();
            for (name, next) in [("Previous", false), ("Next", true)] {
                nav = nav.child(
                    div()
                        .id(name)
                        .flex_1()
                        .p_3()
                        .cursor_pointer()
                        .text_color(rgb(0x7be7d0))
                        .child(name)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let pages = this.games.len().div_ceil(GAMES_PER_PAGE).max(1);
                            this.page = (this.page + if next { 1 } else { pages - 1 }) % pages;
                            cx.notify();
                        })),
                );
            }
            library = library.child(nav)
        }
        // Right column: headset controls.
        let controls = div()
            .flex_1()
            .flex()
            .flex_col()
            .gap_2()
            .child(label("HEADSET"))
            .child(
                line()
                    .child(self.button(2, "Volume -", Volume(false), cx))
                    .child(self.button(3, "Mute", Mute, cx))
                    .child(self.button(4, "Volume +", Volume(true), cx)),
            )
            .child(
                line()
                    .child(self.button(
                        5,
                        if s.hands == "hands" {
                            "Use controllers"
                        } else {
                            "Use hands"
                        },
                        Hands(s.hands != "hands"),
                        cx,
                    ))
                    .child(self.button(
                        6,
                        if s.room { "Hide room" } else { "Show room" },
                        Room(!s.room),
                        cx,
                    )),
            )
            .child(
                line()
                    .child(self.button(7, "Wi-Fi", Wifi, cx))
                    .child(self.button(8, "Bluetooth", Blue, cx)),
            )
            .child(
                line()
                    .child(self.button(12, "Performance", Performance, cx))
                    .child(self.button(
                        9,
                        if s.link {
                            "Steam Link  ·  Active"
                        } else {
                            "Steam Link settings"
                        },
                        Link,
                        cx,
                    )),
            )
            .child(
                line()
                    .child(self.button(10, "Sleep", Sleep, cx))
                    .child(self.button(11, "Power menu", Power, cx)),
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
            )
        }
        div()
            .size_full()
            .bg(rgb(0x081923))
            .text_color(rgb(0xf3fafb))
            .p_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                line()
                    .justify_between()
                    .child(div().text_size(px(28.)).child("Quest 1"))
                    .child(div().text_color(rgb(0x7be7d0)).child(format!(
                        "Wi-Fi {}    {}    {}",
                        s.wifi, s.charging, s.battery
                    )))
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
            )
            .child(
                line()
                    .child(metric("COMPOSITOR", &s.fps))
                    .child(metric("CPU", &s.cpu))
                    .child(metric("GPU", &s.gpu))
                    .child(metric("MEMORY", &s.ram))
                    .child(metric("TRACKING", &s.tracking)),
            )
            .child(div().flex().gap_6().child(library).child(controls))
            .child(footer)
    }
}

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1000.), px(630.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Quest Dashboard");
                cx.new(Dashboard::new)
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
