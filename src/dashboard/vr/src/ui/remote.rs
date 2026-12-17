//! My PC: connect to it, the screen it is shown on, and its games.
use super::*;
use crate::{art::Art, device::Action};
use kit::Look;

/// The three screens: name, width, distance (metres), curve.
pub const SCREENS: [(&str, f32, f32, f32); 3] =
    [("Standard", 3.0, 2.6, 0.28), ("Desk", 2.4, 2.2, 0.16), ("Cinema", 4.2, 3.0, 0.42)];

impl Panel {
    fn pc_tabs(&mut self, p: &Pen, now: usize) {
        p.title(Rect(LEFT, 46, 180, 26), 16, LIGHT, "VR & My PC");
        let games = format!("PC GAMES  {}", self.catalog.iter().filter(|g| g.pc).count());
        self.choices(p, LEFT + 124, 45, 28, &[("CONNECT", Go(View::Link)), (&games, Go(View::Pc))], now);
    }
    pub(super) fn pc_page(&mut self, p: &Pen) {
        self.pc_tabs(p, 1);
        let games = self.pc_games();
        let area = Rect(LEFT, 82, RIGHT - LEFT, SURFACE - 82);
        if games.is_empty() {
            return self.empty(p, area, Icon::Screen, "Connect to your PC once to see its games here");
        }
        self.grid(p, area, &games, |id| Go(View::Game(id)))
    }
    pub(super) fn link_page(&mut self, p: &Pen) {
        if self.picking {
            p.title(Rect(LEFT, 46, 460, 26), 15, SUB, "Choose a game to start and to keep here");
            self.actions(p, &[(Icon::Close, "Cancel", PickApp(false))]);
            let (games, area) = (self.pc_games(), Rect(LEFT, 82, RIGHT - LEFT, SURFACE - 82));
            if games.is_empty() {
                return self.empty(p, area, Icon::Screen, "Connect to your PC once to see its games here");
            }
            let only: Vec<u32> = self.catalog.iter().filter(|g| g.vr_only).map(|g| g.id).collect();
            return self.grid(p, area, &games, |id| {
                Run(if only.contains(&id) { Action::StreamVr(id) } else { Action::Stream(id) })
            });
        }
        self.pc_tabs(p, 0);
        self.set_scroll_max(0.0);
        self.connection(p);
        self.screen(p);
        self.layouts(p);
        self.quick(p);
    }
    /// Revamped 2026-12-17: Steam-style card with the connection state, its two buttons, and a strip of four facts
    /// under a divider (stream, screen, Wi-Fi link with a two-minute signal sparkline, headset refresh and power with
    /// a frame-rate sparkline). The readings come from `stats.detail` and `perf`, filled by `record_stats` every 2 s.
    fn connection(&mut self, p: &Pen) {
        let r = Rect(LEFT, 80, RIGHT - LEFT, 136);
        p.round(r, PANEL, 3);
        p.outline(r, BORDER, 3, 1);
        let vr = self.vr_stream_active || (!self.stream_active && self.stats.link);
        let (state, title, text) = if vr {
            ("CONNECTED", "Steam Link VR".into(), if self.steam_here {
                "Your PC draws everything. Tap STEAM for this panel."
            } else {
                "Your PC draws everything. Tap STEAM for its dashboard."
            })
        } else if self.stream_active {
            let text = if self.mouse {
                "Point and click on the screen. Tap STEAM to show or hide this panel."
            } else {
                "Hold Menu: right stick is the D-pad, B Back, A Steam."
            };
            ("CONNECTED", self.stream_name(), text)
        } else {
            ("NOT CONNECTED", "Your PC".into(), "See its desktop on a big screen, or play its VR games.")
        };
        let on = vr || self.stream_active;
        p.circle(r.0 + 22, r.1 + 20, 4, if on { GREEN } else { DIM });
        p.spaced(Rect(r.0 + 34, r.1 + 12, 200, 16), 10, if on { GREEN } else { SUB }, 0.8, Align::Left, state);
        p.title(Rect(r.0 + 16, r.1 + 28, r.2 - 470, 28), 21, LIGHT, &title);
        p.label(Rect(r.0 + 16, r.1 + 58, r.2 - 470, 20), 13, SUB, text);
        let y = r.1 + 20;
        let (a, b) = (Rect(r.right() - 404, y, 192, 44), Rect(r.right() - 204, y, 192, 44));
        if vr {
            self.button(p, a, Look::Primary, Some(Icon::Steam), "PC's dashboard", PcDashboard);
            self.button(p, b, Look::Danger, Some(Icon::Close), "Disconnect", Run(Action::StopVrStream));
        } else if self.stream_active {
            self.button(p, a, Look::Primary, Some(Icon::Screen), "Show screen", TheaterFocus);
            self.button(p, b, Look::Danger, Some(Icon::Close), "Disconnect", Run(Action::StopStream));
        } else {
            self.button(p, a, Look::Primary, Some(Icon::Screen), "PC desktop", Run(Action::Desktop));
            self.button(p, b, Look::Plain, Some(Icon::Headset), "PC VR", Run(Action::VrStream));
        }
        // Four facts across the bottom of the card.
        p.block(Rect(r.0 + 16, r.1 + 86, r.2 - 32, 1), BORDER);
        let d = &self.stats.detail;
        let preset = SCREENS[self.active_screen.min(SCREENS.len() - 1)];
        let stream = if vr {
            "Steam Link VR".to_string()
        } else if self.stream_active {
            self.stream_name()
        } else {
            "—".into()
        };
        let mode = if vr { "VR" } else if self.stream_active { "Flat" } else { "" };
        let screen = format!("{} · {:.1} m", preset.0, self.theater_w());
        let screen_sub = format!("{:.1} m away", self.theater_d());
        let (wifi, wifi_sub) = match (d.wifi_dbm, d.wifi_mbps) {
            (Some(dbm), Some(mbps)) => (
                format!("{dbm} dBm"),
                match d.wifi_ghz {
                    Some(g) => format!("{mbps} Mbit/s · {g:.0} GHz"),
                    None => format!("{mbps} Mbit/s"),
                },
            ),
            (Some(dbm), None) => (format!("{dbm} dBm"), String::new()),
            _ if self.stats.wifi == "up" => ("Connected".into(), String::new()),
            _ => ("Off".into(), String::new()),
        };
        let headset = d.hz.map_or_else(|| "—".into(), |hz| format!("{hz:.0} Hz"));
        let power = d.watts.map_or(String::new(), |w| format!("{:.1} W", w.abs()));
        let cells: [(&str, String, String); 4] = [
            ("STREAM", stream, mode.into()),
            ("SCREEN", screen, screen_sub),
            ("WI-FI", wifi, wifi_sub),
            ("HEADSET", headset, power),
        ];
        let col = (r.2 - 32) / 4;
        for (i, (name, value, extra)) in cells.iter().enumerate() {
            let i = i as i32;
            let cx = r.0 + 16 + i * col;
            if i > 0 {
                p.block(Rect(cx - 8, r.1 + 94, 1, 32), BORDER);
            }
            p.spaced(Rect(cx, r.1 + 92, col - 16, 14), 9, MUTED, 0.8, Align::Left, name);
            if !extra.is_empty() {
                p.put(Rect(cx, r.1 + 92, col - 16, 14), 10, MUTED, false, Align::Right, extra);
            }
            let graph = match *name {
                "WI-FI" => Some((&self.perf.wifi[..], 60., BLUE)),
                "HEADSET" => Some((&self.perf.fps[..], 80., GREEN)),
                _ => None,
            };
            match graph {
                Some((values, top, colour)) => {
                    p.put(Rect(cx, r.1 + 107, col - 16 - 84, 20), 14, LIGHT, true, Align::Left, value);
                    p.graph(Rect(cx + col - 16 - 76, r.1 + 108, 76, 22), values, top, colour);
                }
                None => {
                    p.put(Rect(cx, r.1 + 107, col - 16, 20), 14, LIGHT, true, Align::Left, value);
                }
            }
        }
    }
    fn screen(&mut self, p: &Pen) {
        let r = Rect(LEFT, 224, 444, 174);
        p.round(r, PANEL, 3);
        p.outline(r, BORDER, 3, 1);
        p.spaced(Rect(r.0 + 16, r.1 + 14, 70, 16), 9, MUTED, 0.8, Align::Left, "SCREEN");
        let rooms = [("Cinema", Cinema(true)), ("My room", Cinema(false))];
        self.choices(p, r.0 + 86, r.1 + 9, 28, &rooms, usize::from(!self.cinema_on()));
        self.button(p, Rect(r.right() - 120, r.1 + 9, 108, 28), Look::Plain, None, "Recenter", TheaterRecenter);
        for (i, (name, value, less, more)) in [
            ("Size", format!("{:.2} m", self.theater_w()), TheaterSize(-1), TheaterSize(1)),
            ("Distance", format!("{:.1} m", self.theater_d()), TheaterDist(-1), TheaterDist(1)),
            ("Curve", format!("{:.0}%", self.theater_c() * 100.), TheaterCurve(-1), TheaterCurve(1)),
        ]
        .into_iter()
        .enumerate()
        {
            let y = r.1 + 48 + i as i32 * 38;
            p.label(Rect(r.0 + 16, y, 160, 34), 14, SUB, name);
            self.knob(p, Rect(r.right() - 196, y, 50, 34), Icon::Minus, less);
            p.put(Rect(r.right() - 142, y, 74, 34), 14, LIGHT, true, Align::Center, &value);
            self.knob(p, Rect(r.right() - 66, y, 50, 34), Icon::Plus, more);
        }
    }
    fn layouts(&mut self, p: &Pen) {
        let r = Rect(LEFT + 456, 224, RIGHT - (LEFT + 456), 174);
        p.round(r, PANEL, 3);
        p.outline(r, BORDER, 3, 1);
        p.spaced(Rect(r.0 + 16, r.1 + 14, 100, 16), 9, MUTED, 0.8, Align::Left, "PRESETS");
        self.button(p, Rect(r.right() - 136, r.1 + 9, 120, 28), Look::Plain, None, "Reset panel", ResetPanel);
        for (i, (name, width, dist, _)) in SCREENS.into_iter().enumerate() {
            let y = r.1 + 46 + i as i32 * 38;
            // Not connected, "Connect" starts the PC's desktop on that screen. Connected, choosing a line moves the
            // stream to it; in a Steam Link VR session, where the PC draws the scene, it is kept for the next time.
            let row = Rect(r.0 + 10, y, if self.live() { r.2 - 20 } else { r.2 - 126 }, 34);
            let on = self.zone(row, SelectScreen(i));
            let here = self.active_screen == i;
            let (ink, sub) = if on { (INK, 0x46525f) } else { (LIGHT, SUB) };
            if on || here {
                p.round(row, if on { FOCUS } else { RAISED }, 3);
            }
            if here {
                p.circle(row.0 + 14, y + 17, 4, BLUE);
            }
            p.title(Rect(row.0 + 28, y, 96, 34), 14, ink, name);
            p.label(Rect(row.0 + 122, y, row.2 - 130, 34), 12, sub, &format!("{width:.1} m, {dist:.1} m away"));
            if !self.live() {
                self.button(p, Rect(r.right() - 112, y, 98, 34), Look::Plain, None, "Connect", ScreenConnect(i));
            }
        }
    }
    fn quick(&mut self, p: &Pen) {
        p.title(Rect(LEFT, 404, 400, 24), 15, LIGHT, "Start on the PC");
        let pads = [("Gamepad", Pad(true)), ("Mouse", Pad(false))];
        let width: i32 = pads.iter().map(|v| p.width(13, true, v.0) + 26).sum();
        self.choices(p, RIGHT - width, 400, 28, &pads, usize::from(self.mouse));
        p.put(Rect(RIGHT - width - 220, 400, 208, 28), 13, SUB, false, Align::Right, "Controllers on the screen");
        let mut list = self.remote_recent.clone();
        for g in self.catalog.iter().filter(|g| g.pc) {
            if list.len() >= 3 {
                break;
            }
            if !list.iter().any(|v| v.0 == g.id) {
                list.push((g.id, g.title.clone()));
            }
        }
        list.truncate(3);
        // five tiles fill the card's width exactly (was 5 x 186 from LEFT: the last one ran off the page)
        let w = (RIGHT - LEFT - 4 * 10) / 5;
        let start = LEFT + (RIGHT - LEFT - (5 * w + 4 * 10)) / 2;
        let spot = |i: usize| Rect(start + i as i32 * (w + 10), 434, w, 80);
        let playing = if self.stream_active && !self.vr_stream_active { self.stream_name() } else { String::new() };
        let tile = |this: &mut Self, i: usize, name: &str, cmd: Command, art: Result<u32, Icon>| {
            let r = spot(i);
            let on = this.zone(Rect(r.0, r.1, r.2, r.3 + 28), cmd);
            match art {
                Ok(id) => {
                    this.game_art(p, r, id, name);
                }
                Err(icon) => {
                    this.picture(p, r, &Art::Loading);
                    p.icon(r.0 + r.2 / 2, r.1 + r.3 / 2, icon, LIGHT, CARD);
                }
            }
            if on {
                this.ring(p, r);
            }
            let ink = if !playing.is_empty() && playing == name { GREEN } else { SUB };
            p.put(Rect(r.0, r.bottom() + 7, r.2, 20), 13, ink, false, Align::Center, name);
        };
        tile(self, 0, "PC Desktop", Run(Action::Desktop), Err(Icon::Screen));
        for (i, (id, name)) in list.iter().enumerate() {
            let play = self.play(*id);
            tile(self, i + 1, name, play, Ok(*id));
        }
        tile(self, list.len() + 1, "Add a game", PickApp(true), Err(Icon::Plus));
    }
}
