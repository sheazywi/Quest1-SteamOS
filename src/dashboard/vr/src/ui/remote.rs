//! My PC: connect to it, the screen it is shown on, and its games.
use super::*;
use crate::{art::Art, device::Action};
use kit::Look;

/// The three screens: name, width, distance (metres), curve.
pub const SCREENS: [(&str, f32, f32, f32); 3] =
    [("Standard", 3.0, 2.6, 0.28), ("Desk", 2.4, 2.2, 0.16), ("Cinema", 4.2, 3.0, 0.42)];

impl Panel {
    fn pc_tabs(&mut self, p: &Pen, now: usize) {
        let games = format!("Games  {}", self.catalog.iter().filter(|g| g.pc).count());
        self.choices(p, 250, 12, 34, &[("Connect", Go(View::Link)), (&games, Go(View::Pc))], now);
    }
    pub(super) fn pc_page(&mut self, p: &Pen) {
        self.pc_tabs(p, 1);
        let games = self.pc_games();
        let area = Rect(LEFT, 66, RIGHT - LEFT, SURFACE - 66);
        if games.is_empty() {
            return self.empty(p, area, Icon::Screen, "Connect to your PC once to see its games here");
        }
        self.grid(p, area, &games, |id| Go(View::Game(id)))
    }
    pub(super) fn link_page(&mut self, p: &Pen) {
        if self.picking {
            p.title(Rect(250, 11, 400, 36), 16, SUB, "Choose a game to start and to keep here");
            self.actions(p, &[(Icon::Close, "Cancel", PickApp(false))]);
            let (games, area) = (self.pc_games(), Rect(LEFT, 66, RIGHT - LEFT, SURFACE - 66));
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
    fn connection(&mut self, p: &Pen) {
        let r = Rect(LEFT, 62, RIGHT - LEFT, 108);
        p.round(r, PANEL, 12);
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
        p.circle(r.0 + 26, r.1 + 25, 5, if on { GREEN } else { DIM });
        p.title(Rect(r.0 + 40, r.1 + 15, 300, 20), 12, if on { GREEN } else { SUB }, state);
        p.title(Rect(r.0 + 20, r.1 + 37, 460, 34), 23, LIGHT, &title);
        p.label(Rect(r.0 + 20, r.1 + 73, 460, 22), 14, SUB, text);
        let y = r.1 + 28;
        let (a, b) = (Rect(RIGHT - 424, y, 196, 52), Rect(RIGHT - 216, y, 196, 52));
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
    }
    fn screen(&mut self, p: &Pen) {
        let r = Rect(LEFT, 182, 454, 184);
        p.round(r, PANEL, 12);
        p.title(Rect(r.0 + 20, r.1 + 12, 120, 30), 16, LIGHT, "Screen");
        let rooms = [("Cinema", Cinema(true)), ("My room", Cinema(false))];
        self.choices(p, r.0 + 20 + 84, r.1 + 10, 32, &rooms, usize::from(!self.cinema_on()));
        self.button(p, Rect(r.right() - 130, r.1 + 10, 112, 32), Look::Plain, None, "Recenter", TheaterRecenter);
        for (i, (name, value, less, more)) in [
            ("Size", format!("{:.2} m", self.theater_w()), TheaterSize(-1), TheaterSize(1)),
            ("Distance", format!("{:.1} m", self.theater_d()), TheaterDist(-1), TheaterDist(1)),
            ("Curve", format!("{:.0}%", self.theater_c() * 100.), TheaterCurve(-1), TheaterCurve(1)),
        ]
        .into_iter()
        .enumerate()
        {
            let y = r.1 + 54 + i as i32 * 42;
            p.label(Rect(r.0 + 20, y, 160, 36), 15, SUB, name);
            self.knob(p, Rect(r.right() - 206, y, 52, 36), Icon::Minus, less);
            p.put(Rect(r.right() - 150, y, 76, 36), 15, LIGHT, true, Align::Center, &value);
            self.knob(p, Rect(r.right() - 70, y, 52, 36), Icon::Plus, more);
        }
    }
    fn layouts(&mut self, p: &Pen) {
        let r = Rect(554, 182, 454, 184);
        p.round(r, PANEL, 12);
        p.title(Rect(r.0 + 20, r.1 + 12, 120, 30), 16, LIGHT, "Presets");
        self.button(p, Rect(r.right() - 152, r.1 + 10, 134, 32), Look::Plain, None, "Reset panel", ResetPanel);
        for (i, (name, width, dist, _)) in SCREENS.into_iter().enumerate() {
            let y = r.1 + 54 + i as i32 * 42;
            // Not connected, "Connect" starts the PC's desktop on that screen. Connected, choosing a line moves the
            // stream to it; in a Steam Link VR session, where the PC draws the scene, it is kept for the next time.
            let row = Rect(r.0 + 12, y, if self.live() { 430 } else { 296 }, 36);
            let on = self.zone(row, SelectScreen(i));
            let here = self.active_screen == i;
            let (ink, sub) = if on { (INK, 0x46525f) } else { (LIGHT, SUB) };
            if on || here {
                p.round(row, if on { FOCUS } else { RAISED }, 8);
            }
            if here {
                p.circle(row.0 + 16, y + 18, 4, BLUE);
            }
            p.title(Rect(row.0 + 32, y, 110, 36), 15, ink, name);
            p.label(Rect(row.0 + 140, y, 152, 36), 13, sub, &format!("{width:.1} m, {dist:.1} m away"));
            if !self.live() {
                self.button(p, Rect(r.right() - 130, y, 112, 36), Look::Plain, None, "Connect", ScreenConnect(i));
            }
        }
    }
    fn quick(&mut self, p: &Pen) {
        p.title(Rect(LEFT, 378, 400, 24), 15, LIGHT, "Start on the PC");
        let pads = [("Gamepad", Pad(true)), ("Mouse", Pad(false))];
        let width: i32 = pads.iter().map(|v| p.width(14, true, v.0) + 28).sum();
        self.choices(p, RIGHT - width, 373, 30, &pads, usize::from(self.mouse));
        p.put(Rect(RIGHT - width - 212, 373, 200, 30), 14, SUB, false, Align::Right, "Controllers on the screen");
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
        let spot = |i: usize| Rect(LEFT + i as i32 * 186, 410, 176, 82);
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
