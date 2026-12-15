//! VR Settings: SteamVR's settings tree as the page of the settings, the way SteamVR's own "Show advanced settings"
//! lists it. Sections first; "Valve internals" adds the drivers' and the ones Valve keeps for itself. A key is a card:
//! a switch for a bool, a minus and a plus around a number, a text shown as it is. What SteamOS owns is held
//! (vrsettings.rs `held`). The tree comes from vrsettings.rs, the values live from IVRSettings (options.rs).
use super::*;
use crate::{options::{self, Type}, vrsettings};
use kit::Look;
use settings::{TOP, WIDE, X};

const HEAD: i32 = 38;
const PITCH: i32 = 70;
const ROW: i32 = 64;

impl Panel {
    /// The tree is read once, when the page is first opened.
    fn vr_tree(&mut self) {
        if !self.vr_loaded {
            self.vr_loaded = true;
            if self.vr.is_empty() {
                self.vr = vrsettings::load();
            }
        }
    }
    /// The sections shown now, by their place in the tree.
    fn vr_shown(&self) -> Vec<usize> {
        (0..self.vr.len()).filter(|&i| self.vr_internals || !self.vr[i].internal).collect()
    }
    /// A key's value now: SteamVR's own, or its default while SteamVR has none of it.
    fn vr_value(&self, section: usize, key: usize) -> Option<f32> {
        let k = &self.vr[section].keys[key];
        match (self.vr_live.get(key).copied().flatten(), self.vr_live_of == Some(section)) {
            (Some(v), true) => Some(v),
            _ => k.default,
        }
    }
    /// Reads a section's keys from SteamVR when it is opened.
    fn vr_read(&mut self, section: usize) {
        if self.vr_live_of == Some(section) {
            return;
        }
        let s = &self.vr[section];
        self.vr_live = s.keys.iter().map(|k| k.kind.and_then(|t| options::vr_get(&s.name, &k.name, t))).collect();
        self.vr_live_of = Some(section);
    }
    /// Writes a key; the card shows what SteamVR kept.
    pub fn vr_apply(&mut self, key: usize, v: f32) {
        let View::VrSection(section) = self.view else { return };
        let section = section as usize;
        let Some(s) = self.vr.get(section) else { return };
        let Some(k) = s.keys.get(key) else { return };
        let Some(kind) = k.kind else { return };
        if vrsettings::held(&s.name, &k.name) || !options::vr_set(&s.name, &k.name, kind, v) {
            self.status = "That setting could not be changed";
            return;
        }
        let back = options::vr_get(&s.name, &k.name, kind).unwrap_or(v);
        if let Some(slot) = self.vr_live.get_mut(key) {
            *slot = Some(back);
        }
    }

    pub(super) fn vr_page(&mut self, p: &Pen) {
        self.vr_tree();
        match self.view {
            View::VrSection(i) if (i as usize) < self.vr.len() => self.vr_section(p, i as usize),
            _ => self.vr_sections(p),
        }
    }
    fn vr_sections(&mut self, p: &Pen) {
        let shown = self.vr_shown();
        let area = Rect(X, TOP, WIDE, SURFACE - TOP);
        let height = HEAD + 36 + PITCH + 36 + 36 + shown.len() as i32 * PITCH + 10;
        let scroll = self.set_scroll_max((height - area.3).max(0) as f32);
        let y0 = TOP - scroll;
        let internals = self.vr_internals;
        self.with_clip(p, Rect(X - 4, TOP - 4, WIDE + 8, area.3 + 4), |this| {
            p.title(Rect(X, y0, WIDE, 28), 22, 0xffffff, "VR Settings");
            let y = y0 + HEAD + 36;
            p.medium(Rect(X, y - 36, WIDE, 36), 15, 0xdcdedf, "Advanced");
            this.setting(p, y, "Valve internals", "The drivers' settings and the ones Valve keeps for itself");
            this.toggle(p, Rect(RIGHT - 12 - 38, y + 22, 38, 20), Command::VrInternals, internals);
            let mut at = y + PITCH + 36;
            p.medium(Rect(X, at - 36, WIDE, 36), 15, 0xdcdedf, "SteamVR's settings, section by section");
            let mut valve = false;
            for &i in &shown {
                if this.vr[i].internal && !valve {
                    valve = true;
                    at += 36;
                    p.medium(Rect(X, at - 36, WIDE, 36), 15, 0xdcdedf, "Valve internals");
                }
                if at >= TOP - PITCH && at < SURFACE {
                    let (name, n) = (this.vr[i].name.clone(), this.vr[i].keys.len());
                    let r = Rect(X, at, WIDE, ROW);
                    let on = this.zone(r, Command::Go(View::VrSection(i as u8)));
                    p.round(r, if on { FOCUS } else { RAISED }, 2);
                    let ink = if on { INK } else { 0xffffff };
                    p.label(Rect(X + 12, at + 12, 340, 20), 15, ink, &name);
                    let what = if n == 1 { "1 setting".to_owned() } else { format!("{n} settings") };
                    p.label(Rect(X + 12, at + 36, 340, 16), 11, if on { INK } else { 0xb8bcbf }, &what);
                    p.icon(r.right() - 24, at + ROW / 2, Icon::Next, ink, if on { FOCUS } else { RAISED });
                }
                at += PITCH;
            }
        });
        p.scrollbar(Rect(RIGHT + 5, TOP, 4, area.3 - 12), self.scroll, self.scroll_max);
    }
    fn vr_section(&mut self, p: &Pen, section: usize) {
        self.vr_read(section);
        let (name, count) = (self.vr[section].name.clone(), self.vr[section].keys.len());
        p.title(Rect(X, TOP, WIDE, 28), 22, 0xffffff, "VR Settings");
        p.label(Rect(X, TOP + HEAD - 4, WIDE, 22), 13, 0xb8bcbf, &format!("{name}  ·  {count} settings"));
        let area = Rect(X, TOP + HEAD + 24, WIDE, SURFACE - TOP - HEAD - 24);
        if count == 0 {
            return self.empty(p, area, Icon::Settings, "Nothing in this section");
        }
        self.list(p, area, PITCH, count, |this, k, y| {
            let key = &this.vr[section].keys[k];
            let (kname, kind, default, text) = (key.name.clone(), key.kind, key.default, key.text.clone());
            let held = vrsettings::held(&name, &kname);
            let now = this.vr_value(section, k);
            let what = match (kind, now) {
                (None, _) => text,
                (Some(t), Some(v)) if default.is_some_and(|d| (d - v).abs() > 1e-4) => {
                    format!("Default {}", vrsettings::show(t, default.unwrap_or(0.)))
                }
                (Some(_), _) if held => "Held by SteamOS".into(),
                (Some(t), _) => default.map_or("Added by you".into(), |d| format!("Default {}", vrsettings::show(t, d))),
            };
            let what = if held && kind.is_some() && !what.starts_with("Held") { format!("{what}  ·  held by SteamOS") } else { what };
            p.round(Rect(X, y, WIDE, ROW), RAISED, 2);
            p.label(Rect(X + 12, y + 12, 400, 20), 15, 0xffffff, &kname);
            p.label(Rect(X + 12, y + 36, 400, 16), 11, 0xb8bcbf, &what);
            let right = RIGHT - 12;
            let (Some(kind), Some(v)) = (kind, now) else {
                if kind.is_none() {
                    p.put(Rect(right - 300, y, 300, ROW), 13, DIM, false, Align::Right, "Text");
                }
                return;
            };
            if held {
                p.put(Rect(right - 200, y, 200, ROW), 13, DIM, false, Align::Right, &vrsettings::show(kind, v));
                return;
            }
            let reset = default.is_some_and(|d| (d - v).abs() > 1e-4);
            let mut x = right;
            if reset {
                x -= 92;
                this.button(p, Rect(x, y + 12, 92, 40), Look::Plain, None, "Default", Command::VrSet(k as u16, default.unwrap_or(0.)));
                x -= 14;
            }
            if kind == Type::Bool {
                this.toggle(p, Rect(x - 38, y + 22, 38, 20), Command::VrSet(k as u16, (v < 0.5) as u8 as f32), v > 0.5);
            } else {
                let plus = Rect(x - 40, y + 12, 40, 40);
                let minus = Rect(x - 40 - 96 - 8 - 40, y + 12, 40, 40);
                let up = vrsettings::step(kind, default, v, 1);
                let down = vrsettings::step(kind, default, v, -1);
                this.button(p, plus, Look::Plain, Some(Icon::Plus), "", Command::VrSet(k as u16, up));
                this.button(p, minus, Look::Plain, Some(Icon::Minus), "", Command::VrSet(k as u16, down));
                p.put(Rect(minus.right() + 4, y + 12, 88, 40), 15, 0xffffff, true, Align::Center, &vrsettings::show(kind, v));
            }
        });
    }
}
