//! Menu-driven bootloader selection, shared by the host tests and the bare-metal loader.
//!
//! Boot policy (the one we agreed on):
//!   * cold start, charge start, or a restart issued from SteamOS  -> the fast path:
//!     hand straight to the kernel, no menu.
//!   * a volume button is held at power-on                          -> load the full
//!     bootloader menu instead. Navigate with the volume keys, confirm with the
//!     power key, or let the highlighted choice start by itself after a
//!     ten-second wait.
//!
//! Everything here is pure: no hardware, no unsafe, no allocation. The bare-metal
//! side (boot.rs) feeds it real button/display reads; the host tests feed it the
//! same shapes. One definition of the policy, exercised from both sides.
#![forbid(unsafe_code)]

pub const MENU_TIMEOUT_TICKS: u32 = 10; // 10 s auto-start, matching the notice's wait
pub const MENU_ITEMS: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    /// Boot the highlighted/default target straight away (SteamOS, or charger when
    /// that is the mode the firmware handed us).
    Start,
    /// Drop into the recovery shell (the initramfs shell, MODE=shell).
    Shell,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Buttons {
    pub vol_up: bool,
    pub vol_down: bool,
    pub power: bool,
}

impl Buttons {
    pub const NONE: Self = Self { vol_up: false, vol_down: false, power: false };
    /// Any volume key down opens the menu; this is the "press the volume buttons" gate.
    pub fn any_volume(&self) -> bool {
        self.vol_up || self.vol_down
    }
}

/// Decide whether the menu opens. Volume buttons held -> menu. Otherwise fast path.
pub fn opens_menu(buttons: &Buttons) -> bool {
    buttons.any_volume()
}

/// Move the highlight one step. Wraps around the two-item menu.
pub fn move_selection(current: usize, down: bool) -> usize {
    if down {
        (current + 1) % MENU_ITEMS
    } else {
        (current + MENU_ITEMS - 1) % MENU_ITEMS
    }
}

/// Resolve a frame's buttons into the next selection, or a commit.
/// Returns (selection, commit) where commit==Some means "act now".
pub fn step(
    selection: usize,
    buttons: &Buttons,
    tick: u32,
) -> (usize, Option<Choice>) {
    let mut sel = selection;
    // Volume keys navigate. (Up = move up, down = move down.)
    if buttons.vol_up {
        sel = move_selection(sel, false);
    }
    if buttons.vol_down {
        sel = move_selection(sel, true);
    }
    // Power key commits the highlighted choice.
    if buttons.power {
        let choice = match sel {
            1 => Choice::Shell,
            _ => Choice::Start,
        };
        return (sel, Some(choice));
    }
    // Ten-second wait auto-starts the highlighted choice.
    if tick >= MENU_TIMEOUT_TICKS {
        let choice = match sel {
            1 => Choice::Shell,
            _ => Choice::Start,
        };
        return (sel, Some(choice));
    }
    (sel, None)
}

pub const MENU_LABEL_START: &str = "Boot SteamOS";
pub const MENU_LABEL_SHELL: &str = "Recovery shell";

pub fn label(choice_index: usize) -> &'static str {
    match choice_index {
        1 => MENU_LABEL_SHELL,
        _ => MENU_LABEL_START,
    }
}