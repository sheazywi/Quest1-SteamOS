//! My PC: connect to it, the screen it is shown on, and its games.
use super::*;
use crate::{art::Art, device::Action};
use kit::Look;

/// The three screens: name, width, distance (metres), curve.
pub const SCREENS: [(&str, f32, f32, f32); 3] = [
    ("Standard", 3.0, 2.6, 0.28),
    ("Desk", 2.4, 2.2, 0.16),
    ("Cinema", 4.2, 3.0, 0.42),
];

impl Panel {
    /// The VR & My PC heading: the CONNECT / PC GAMES picker and the Performance button.
    fn pc_tabs(&mut self, p: &Pen, now: usize) {
        p.fade(
            Rect(MAIN_X, TOPBAR_H, MAIN_W, SURFACE - TOPBAR_H),
            0x20334a,
            0.62,
            0,
        );
        p.title(Rect(LEFT, 41, 186, 30), 17, LIGHT, "VR & My PC");
        let games = format!("PC GAMES  {}", self.catalog.iter().filter(|g| g.pc).count());
        let width = p.width(13, true, &games) + p.width(13, true, "CONNECT") + 52;
        self.choices(
            p,
            (LEFT + RIGHT - width) / 2,
            42,
            28,
            &[("CONNECT", Go(View::Link)), (&games, Go(View::Pc))],
            now,
        );
        let r = Rect(RIGHT - 134, 40, 134, 32);
        let hover = self.zone(r, Go(View::Performance));
        if hover {
            p.round(r, FOCUS, 3);
        }
        let ink = if hover { INK } else { BODY };
        p.icon_sized(r.0 + 20, 56, 17, Icon::Chart, ink, PANEL);
        p.medium(Rect(r.0 + 38, r.1, 96, r.3), 13, ink, "Performance");
    }
    /// The PC GAMES tab: the PC's games in the standard grid.
    pub(super) fn pc_page(&mut self, p: &Pen) {
        self.pc_tabs(p, 1);
        let games = self.pc_games();
        let area = Rect(LEFT, 82, RIGHT - LEFT, SURFACE - 82);
        if games.is_empty() {
            return self.empty(
                p,
                area,
                Icon::Screen,
                "Connect to your PC once to see its games here",
            );
        }
        self.grid(p, area, &games, |id| Go(View::Game(id)))
    }
    pub(super) fn link_page(&mut self, p: &Pen) {
        if self.picking {
            p.title(
                Rect(LEFT, 46, 460, 26),
                15,
                SUB,
                "Choose a game to start and to keep here",
            );
            self.actions(p, &[(Icon::Close, "Cancel", PickApp(false))]);
            let (games, area) = (self.pc_games(), Rect(LEFT, 82, RIGHT - LEFT, SURFACE - 82));
            if games.is_empty() {
                return self.empty(
                    p,
                    area,
                    Icon::Screen,
                    "Connect to your PC once to see its games here",
                );
            }
            let only: Vec<u32> = self
                .catalog
                .iter()
                .filter(|g| g.vr_only)
                .map(|g| g.id)
                .collect();
            return self.grid(p, area, &games, |id| {
                Run(if only.contains(&id) {
                    Action::StreamVr(id)
                } else {
                    Action::Stream(id)
                })
            });
        }
        self.pc_tabs(p, 0);
        self.set_scroll_max(0.0);
        self.connection(p);
        self.screen(p);
        self.layouts(p);
        self.quick(p);
    }
    fn connection(&mut self, p: &Pen) {
        let r = Rect(LEFT, 82, RIGHT - LEFT, 108);
        let vr = self.vr_stream_active || (!self.stream_active && self.stats.link);
        let connected = vr || self.stream_active;
        let (title, hint) = if vr {
            (
                "Steam Link VR".into(),
                if self.steam_here {
                    "Press STEAM to open Orbit."
                } else {
                    "Press STEAM to open the PC dashboard."
                },
            )
        } else if self.stream_active {
            (
                self.stream_name(),
                if self.mouse {
                    "Point at the screen and pull the trigger to click."
                } else {
                    "Hold Menu to use the right stick as a D-pad."
                },
            )
        } else {
            (
                "Connect to your PC".into(),
                "Stream your desktop or play PC VR games.",
            )
        };
        p.hgrad(r, if connected { 0x1e5866 } else { 0x204f7a }, 0x1a2639, 3);
        p.fade(r, 0x53bdff, 0.12, 3);
        let accent = if connected { 0x91efbb } else { 0x9bd8ff };
        // Draw the device pair directly into the surface. No background image or animation.
        let cy = r.1 + r.3 / 2;
        p.icon_sized(LEFT + 46, cy, 40, Icon::Screen, 0xe1f4ff, PANEL);
        for x in [76, 84, 92] {
            p.circle(LEFT + x, cy, 2, accent);
        }
        p.icon_sized(LEFT + 122, cy, 40, Icon::Headset, 0xe1f4ff, PANEL);
        let x = LEFT + 166;
        p.circle(x + 4, cy - 28, 4, accent);
        let state = if connected {
            "CONNECTED"
        } else {
            "NOT CONNECTED"
        };
        p.spaced(
            Rect(x + 16, cy - 38, 220, 20),
            10,
            accent,
            0.7,
            Align::Left,
            state,
        );
        p.title(Rect(x, cy - 16, 330, 30), 20, LIGHT, &title);
        p.label(Rect(x, cy + 14, 332, 24), 12, 0xc4d8ea, hint);
        let a = Rect(r.right() - 376, cy - 22, 184, 44);
        let b = Rect(r.right() - 184, cy - 22, 164, 44);
        if vr {
            self.button(
                p,
                a,
                Look::Primary,
                Some(Icon::Steam),
                "PC dashboard",
                PcDashboard,
            );
            self.button(
                p,
                b,
                Look::Danger,
                Some(Icon::Close),
                "Disconnect",
                Run(Action::StopVrStream),
            );
        } else if self.stream_active {
            self.button(
                p,
                a,
                Look::Primary,
                Some(Icon::Screen),
                "Show screen",
                TheaterFocus,
            );
            self.button(
                p,
                b,
                Look::Danger,
                Some(Icon::Close),
                "Disconnect",
                Run(Action::StopStream),
            );
        } else {
            self.button(
                p,
                a,
                Look::Primary,
                Some(Icon::Screen),
                "PC Desktop",
                Run(Action::Desktop),
            );
            self.button(
                p,
                b,
                Look::Plain,
                Some(Icon::Headset),
                "PC VR",
                Run(Action::VrStream),
            );
        }
        let d = &self.stats.detail;
        let wifi = match (d.wifi_dbm, d.wifi_mbps) {
            (Some(dbm), Some(mbps)) => format!("Wi-Fi    {dbm} dBm    ·    {mbps} Mbit/s"),
            (Some(dbm), None) => format!("Wi-Fi    {dbm} dBm"),
            _ if self.stats.wifi == "up" => "Wi-Fi connected".into(),
            _ => "Wi-Fi off".into(),
        };
        p.icon_sized(LEFT + 12, 210, 16, Icon::Wifi, SUB, PANEL);
        p.medium(Rect(LEFT + 30, 196, 254, 28), 12, SUB, &wifi);
        if self.perf.wifi.len() > 1 && d.wifi_dbm.is_some() {
            p.graph(Rect(LEFT + 272, 201, 94, 18), &self.perf.wifi, 60., BLUE);
        }
        if let Some(hz) = d.hz {
            let power = d
                .watts
                .map_or(String::new(), |v| format!("    ·    {:.1} W", v.abs()));
            let info = format!("Headset    {hz:.0} Hz{power}");
            p.put(
                Rect(RIGHT - 366, 196, 252, 28),
                12,
                SUB,
                false,
                Align::Right,
                &info,
            );
            if self.perf.fps.len() > 1 {
                p.graph(
                    Rect(RIGHT - 94, 201, 94, 18),
                    &self.perf.fps,
                    hz * 1.15,
                    0x75d997,
                );
            }
        }
    }

    fn screen(&mut self, p: &Pen) {
        let r = Rect(LEFT, 230, 441, 162);
        p.round(r, PANEL, 3);
        p.title(Rect(r.0 + 14, r.1 + 8, 80, 30), 14, LIGHT, "Screen");
        let rooms = [("Cinema", Cinema(true)), ("My room", Cinema(false))];
        self.choices(
            p,
            r.0 + 102,
            r.1 + 9,
            28,
            &rooms,
            usize::from(!self.cinema_on()),
        );
        self.button(
            p,
            Rect(r.right() - 129, r.1 + 8, 117, 30),
            Look::Plain,
            Some(Icon::Recenter),
            "Recenter",
            TheaterRecenter,
        );
        for (i, (name, value, less, more)) in [
            (
                "Width",
                format!("{:.2} m", self.theater_w()),
                TheaterSize(-1),
                TheaterSize(1),
            ),
            (
                "Distance",
                format!("{:.1} m", self.theater_d()),
                TheaterDist(-1),
                TheaterDist(1),
            ),
            (
                "Curvature",
                format!("{:.0}%", self.theater_c() * 100.),
                TheaterCurve(-1),
                TheaterCurve(1),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = r.1 + 46 + i as i32 * 37;
            p.medium(Rect(r.0 + 14, y, 160, 32), 13, BODY, name);
            self.knob(p, Rect(r.right() - 210, y, 52, 32), Icon::Minus, less);
            p.put(
                Rect(r.right() - 158, y, 94, 32),
                13,
                LIGHT,
                true,
                Align::Center,
                &value,
            );
            self.knob(p, Rect(r.right() - 64, y, 52, 32), Icon::Plus, more);
        }
    }

    fn layouts(&mut self, p: &Pen) {
        let r = Rect(LEFT + 453, 230, 441, 162);
        p.round(r, PANEL, 3);
        p.title(
            Rect(r.0 + 14, r.1 + 8, 230, 30),
            14,
            LIGHT,
            "Screen presets",
        );
        self.button(
            p,
            Rect(r.right() - 129, r.1 + 8, 117, 30),
            Look::Plain,
            None,
            "Reset panel",
            ResetPanel,
        );
        let live = self.live() || self.vr_stream_active;
        for (i, (name, width, dist, curve)) in SCREENS.into_iter().enumerate() {
            let x = r.0 + 12 + i as i32 * 141;
            let cell = Rect(x, r.1 + 46, 135, if live { 106 } else { 72 });
            let hover = self.zone(cell, SelectScreen(i));
            let selected = (self.theater_w() - width).abs() < 0.001
                && (self.theater_d() - dist).abs() < 0.001
                && (self.theater_c() - curve).abs() < 0.001;
            let (ink, sub) = if hover {
                (INK, 0x46525f)
            } else {
                (LIGHT, if selected { 0xc7e6fb } else { SUB })
            };
            if hover {
                p.round(cell, FOCUS, 3);
            } else if selected {
                p.hgrad(cell, 0x235681, 0x254565, 3);
                p.block(Rect(x, cell.bottom() - 2, cell.2, 2), BLUE);
            } else {
                p.round(cell, RAISED, 3);
            }
            let cy = cell.1 + (cell.3 - 68) / 2;
            p.screen_shape(
                x + 67,
                cy + 14,
                width,
                curve,
                if hover {
                    INK
                } else if selected {
                    0x90dbff
                } else {
                    MUTED
                },
            );
            p.put(
                Rect(x, cy + 26, cell.2, 20),
                13,
                ink,
                true,
                Align::Center,
                name,
            );
            p.put(
                Rect(x, cy + 45, cell.2, 18),
                11,
                sub,
                false,
                Align::Center,
                &format!("{width:.1} m · {dist:.1} m away"),
            );
            if !live {
                self.button(
                    p,
                    Rect(x, cell.bottom() + 4, cell.2, 30),
                    Look::Plain,
                    None,
                    "Connect",
                    ScreenConnect(i),
                );
            }
        }
    }
    fn quick(&mut self, p: &Pen) {
        p.title(Rect(LEFT, 402, 400, 26), 15, LIGHT, "Quick launch");
        let pads = [("Gamepad", Pad(true)), ("Mouse", Pad(false))];
        let width: i32 = pads.iter().map(|v| p.width(13, true, v.0) + 26).sum();
        self.choices(p, RIGHT - width, 400, 28, &pads, usize::from(self.mouse));
        p.put(
            Rect(RIGHT - width - 220, 400, 208, 28),
            13,
            SUB,
            false,
            Align::Right,
            "Controller mode",
        );
        let mut list: Vec<_> = self.remote_recent.iter().take(3).cloned().collect();
        for g in self.catalog.iter().filter(|g| g.pc) {
            if list.len() >= 3 {
                break;
            }
            if !list.iter().any(|v| v.0 == g.id) {
                list.push((g.id, g.title.clone()));
            }
        }
        // five tiles fill the card's width exactly (was 5 x 186 from LEFT: the last one ran off the page)
        let w = (RIGHT - LEFT - 4 * 10) / 5;
        let start = LEFT + (RIGHT - LEFT - (5 * w + 4 * 10)) / 2;
        let spot = |i: usize| Rect(start + i as i32 * (w + 10), 436, w, 72);
        let playing = if self.stream_active && !self.vr_stream_active {
            self.stream_name()
        } else {
            String::new()
        };
        let tile = |this: &mut Self, i: usize, name: &str, cmd: Command, art: Result<u32, Icon>| {
            let r = spot(i);
            let on = this.zone(Rect(r.0, r.1, r.2, r.3 + 28), cmd);
            let icon = match art {
                Ok(id) => {
                    let cover = this.covers.game(id, r.2, r.3);
                    if matches!(cover, Art::Missing) {
                        Some(Icon::Pad)
                    } else {
                        this.picture(p, r, &cover);
                        None
                    }
                }
                Err(icon) => Some(icon),
            };
            if let Some(icon) = icon {
                let start = match icon {
                    Icon::Screen => 0x235482,
                    Icon::Pad => 0x2b3a51,
                    _ => 0x242d38,
                };
                p.hgrad(r, start, PANEL, 3);
                p.icon_sized(r.0 + r.2 / 2, r.1 + r.3 / 2, 28, icon, BODY, PANEL);
            }
            if on {
                this.ring(p, r);
            }
            let ink = if !playing.is_empty() && playing == name {
                GREEN
            } else {
                SUB
            };
            p.put(
                Rect(r.0, r.bottom() + 3, r.2, 20),
                12,
                ink,
                false,
                Align::Center,
                name,
            );
        };
        if self.vr_stream_active {
            tile(self, 0, "PC games", Go(View::Pc), Err(Icon::Library));
        } else {
            tile(
                self,
                0,
                "PC Desktop",
                Run(Action::Desktop),
                Err(Icon::Screen),
            );
        }
        for (i, (id, name)) in list.iter().enumerate() {
            let play = self.play(*id);
            tile(self, i + 1, name, play, Ok(*id));
        }
        tile(
            self,
            list.len() + 1,
            "Add a game",
            PickApp(true),
            Err(Icon::Plus),
        );
    }
}
