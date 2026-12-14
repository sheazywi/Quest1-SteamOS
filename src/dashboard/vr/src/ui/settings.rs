//! The settings: one list of sections on the left, the section on the right.
use super::*;
use crate::device::Action;
use kit::Look;

const X: i32 = 300;
const WIDE: i32 = RIGHT - X;

impl Panel {
    fn sections(&mut self, p: &Pen) {
        for (i, (name, view, icon)) in [
            ("General", View::Controls, Icon::Settings),
            ("Internet", View::Wifi, Icon::Wifi),
            ("Bluetooth", View::Blue, Icon::Bluetooth),
            ("Performance", View::Performance, Icon::Chart),
            ("Power", View::Power, Icon::Power),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect(LEFT, 66 + i as i32 * 50, 190, 46);
            let on = self.zone(r, Go(view));
            let here = self.view == view;
            let (back, ink) = match (on, here) {
                (true, _) => (FOCUS, INK),
                (_, true) => (RAISED, LIGHT),
                _ => (BG, SUB),
            };
            if on || here {
                p.round(r, back, 8);
            }
            p.icon(r.0 + 24, r.1 + 23, icon, ink, back);
            p.title(Rect(r.0 + 48, r.1, 136, r.3), 15, ink, name);
        }
    }
    pub(super) fn settings_page(&mut self, p: &Pen) {
        self.sections(p);
        match self.view {
            View::Wifi | View::Blue => self.networks(p),
            View::Performance => self.performance(p),
            View::Power => self.power(p),
            _ => self.general(p),
        }
    }
    /// A setting's card: its name, what it does, and room on the right for its control.
    fn setting(&self, p: &Pen, y: i32, name: &str, what: &str) {
        p.round(Rect(X, y, WIDE, 68), PANEL, 10);
        p.title(Rect(X + 20, y + 11, 380, 24), 16, LIGHT, name);
        p.label(Rect(X + 20, y + 36, 380, 20), 13, SUB, what);
    }
    fn pair(&mut self, p: &Pen, y: i32, list: &[(&str, Command)], now: usize) {
        let w: i32 = list.iter().map(|v| p.width(14, true, v.0) + 28).sum();
        let x = RIGHT - 20 - w;
        p.round(Rect(x - 3, y + 13, w + 6, 42), BG, 21);
        self.choices(p, x, y + 16, 36, list, now);
    }
    fn general(&mut self, p: &Pen) {
        use Action::{Hands, Mute, Room, Volume};
        let (room, hands) = (self.stats.room, self.stats.hands == "hands");
        self.setting(p, 66, "Room view", "See the room around you through the cameras");
        self.pair(p, 66, &[("Off", Run(Room(false))), ("On", Run(Room(true)))], room as usize);
        self.setting(p, 142, "Input", "What points at this panel and at games");
        self.pair(p, 142, &[("Controllers", Run(Hands(false))), ("Hands", Run(Hands(true)))], hands as usize);
        self.setting(p, 218, "Sound", "The headset's volume");
        for (i, (icon, cmd)) in
            [(Icon::Minus, Volume(false)), (Icon::Sound, Mute), (Icon::Plus, Volume(true))].into_iter().enumerate()
        {
            self.knob(p, Rect(RIGHT - 20 - 148 + i as i32 * 52, 230, 44, 44), icon, Run(cmd));
        }
        self.setting(p, 294, "Display", "The panels' refresh rate and the time of one frame");
        let rate = self.stats.refresh.clone();
        p.put(Rect(RIGHT - 260, 294, 240, 68), 15, LIGHT, true, Align::Right, &rate);
        if !self.steam {
            return;
        }
        self.setting(p, 370, "Steam's dashboard", "Steam's own pages. They use more memory");
        self.button(p, Rect(RIGHT - 20 - 150, 384, 150, 40), Look::Plain, Some(Icon::Steam), "Open", Steam);
    }
    fn networks(&mut self, p: &Pen) {
        let wifi = self.view == View::Wifi;
        let icon = if wifi { Icon::Wifi } else { Icon::Bluetooth };
        self.actions(p, &[(Icon::Refresh, if wifi { "Scan again" } else { "Refresh" }, RefreshPage)]);
        let area = Rect(X, 66, WIDE, SURFACE - 66);
        if self.rows.is_empty() {
            let text = if wifi { "No Wi-Fi network found" } else { "No paired device" };
            return self.empty(p, area, icon, text);
        }
        let rows = self.rows.clone();
        self.list(p, area, 64, rows.len(), |this, i, y| {
            let row = &rows[i];
            let r = Rect(X, y, WIDE, 56);
            let on = this.zone(r, RowAction(i));
            let (back, ink, sub) = if on { (FOCUS, INK, 0x46525f) } else { (PANEL, LIGHT, SUB) };
            p.round(r, back, 10);
            let mark = if row.active { GREEN } else { sub };
            p.icon(r.0 + 32, r.1 + 28, icon, mark, back);
            p.title(Rect(r.0 + 62, r.1, 350, r.3), 16, ink, &row.title);
            let text = match (on, row.active, wifi) {
                (true, true, false) => "Disconnect".into(),
                (true, true, true) => "Connected".into(),
                (true, ..) => "Connect".into(),
                (_, true, true) => format!("Connected  ·  {}", row.detail),
                _ => row.detail.clone(),
            };
            p.put(Rect(r.right() - 290, r.1, 270, r.3), 14, if on { ink } else { mark }, on, Align::Right, &text);
        });
    }
    fn performance(&mut self, p: &Pen) {
        let s = self.stats.clone();
        let hands = if s.hands == "hands" { "Hands" } else { "Controllers" };
        let cards = [
            ("Processor", s.cpu, true),
            ("Graphics", s.gpu, true),
            ("Memory", s.ram, false),
            ("SteamVR draws", s.fps, false),
            ("Display", s.refresh, false),
            ("Tracking", s.tracking, false),
            ("Battery", s.battery, true),
            ("Input", hands.into(), false),
            ("Room view", if s.room { "On" } else { "Off" }.into(), false),
            ("Steam Link VR", if s.link { "Streaming" } else { "Not connected" }.into(), false),
        ];
        for (i, (name, value, bar)) in cards.iter().enumerate() {
            let i = i as i32;
            let r = Rect(X + i % 2 * 360, 66 + i / 2 * 90, 348, 80);
            p.round(r, PANEL, 10);
            p.label(Rect(r.0 + 18, r.1 + 12, 312, 20), 13, SUB, name);
            let value = if value.is_empty() { "—" } else { value };
            p.title(Rect(r.0 + 18, r.1 + 34, 312, 28), 19, LIGHT, value);
            if *bar && let Ok(v) = value.trim_end_matches('%').parse::<i32>() {
                let (x, w) = (r.0 + 110, 220);
                p.round(Rect(x, r.1 + 45, w, 8), 0x2f3b48, 4);
                let high = if *name == "Battery" { v <= 20 } else { v >= 90 };
                p.round(Rect(x, r.1 + 45, (w * v.clamp(0, 100) / 100).max(8), 8), if high { RED } else { BLUE }, 4);
            }
        }
    }
    fn power(&mut self, p: &Pen) {
        let own = self.stats.battery.trim_end_matches('%').parse::<i32>().ok();
        p.round(Rect(X, 66, WIDE, 132), PANEL, 10);
        for (i, (name, level)) in [
            ("Headset", own),
            ("Left controller", self.ctrl_bat[0].map(i32::from)),
            ("Right controller", self.ctrl_bat[1].map(i32::from)),
        ]
        .into_iter()
        .enumerate()
        {
            let x = X + 20 + i as i32 * 228;
            p.label(Rect(x, 82, 200, 20), 14, SUB, name);
            let text = level.map_or("Off".into(), |v| format!("{v}%"));
            p.title(Rect(x, 106, 200, 34), 24, if level.is_some() { LIGHT } else { DIM }, &text);
            p.round(Rect(x, 150, 204, 8), 0x2f3b48, 4);
            if let Some(v) = level {
                p.round(Rect(x, 150, (204 * v.clamp(0, 100) / 100).max(8), 8), if v <= 20 { RED } else { GREEN }, 4);
            }
        }
        p.label(Rect(X + 20, 166, 400, 22), 13, SUB, &self.stats.charging.clone());
        for (i, (action, name, again, what)) in [
            (Action::Sleep, "Sleep", "Press again to sleep", "Until you press the power button"),
            (Action::Restart, "Restart", "Press again to restart", "Turns the headset off and on again"),
            (Action::Shutdown, "Shut down", "Press again to shut down", "Turns the headset off"),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 210 + i as i32 * 76;
            self.setting(p, y, name, what);
            let sure = self.confirm == Some(action);
            let (look, text) = if sure { (Look::Danger, again) } else { (Look::Plain, name) };
            let w = if sure { 230 } else { 150 };
            self.button(p, Rect(RIGHT - 20 - w, y + 14, w, 40), look, None, text, Run(action));
        }
    }
}
