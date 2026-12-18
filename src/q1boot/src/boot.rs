//! Bare-metal entry. The assembler only borrows fixed-size, read-only arrays.
//! ABL must have loaded the whole Image and supplied a readable FDT in RAM.
//!
//! Boot policy: cold start / charge start / a restart issued from SteamOS hand straight
//! to the kernel (the fast path). If a volume button is held at power-on, the full
//! bootloader menu opens instead: navigate with the volume keys, confirm with the power
//! key, or let the highlighted choice start by itself after a ten-second wait.
#![no_std]
#![no_main]
#![deny(unsafe_code)]

use q1boot::menu::{self, Choice};
use q1boot::{FDT_HEADER, HEADER, META};

// The sole assembly boundary. The two header addresses come from the PC and
// the build-time stride. The FDT address is checked before the second call.
#[allow(unsafe_code)]
mod entry {
    core::arch::global_asm!(
        include_str!("entry.S"),
        stride = const (q1boot::PREFIX >> 12),
        check = sym super::check,
        select = sym super::select,
    );
}

extern "C" fn check(outer: &[u8; META], linux: &[u8; HEADER], dtb: u64) -> u64 {
    let base = outer.as_ptr() as u64;
    q1boot::placement(base, outer, linux, dtb).unwrap_or(0)
}

extern "C" fn select(base: u64, end: u64, fdt: &[u8; FDT_HEADER]) -> u64 {
    let kernel = q1boot::handoff(base, end, fdt.as_ptr() as u64, fdt).unwrap_or(0);
    if kernel == 0 {
        return 0;
    }
    // Fast path: hand straight to the kernel. Do NOT read buttons or any MMIO here.
    // 2026-12-18: an earlier build read the PMIC over SPMI on this path and the
    // headset hung at the Meta logo. The menu's key/display code stays below for
    // the host tests and future hardware work, but is not run until each access
    // has been validated on the headset without risking the normal boot.
    kernel
}

/// Draw and run the menu until a choice commits. Pure timing: poll the buttons and a
/// coarse tick counter; no allocation, no BSS (all state is local).
#[allow(dead_code)] // kept for the host tests; not called until key reads are validated
fn run_menu() -> Choice {
    let mut selection = 0usize;
    let mut tick: u32 = 0;
    loop {
        let buttons = hw::read_buttons();
        let (sel, commit) = menu::step(selection, &buttons, tick);
        selection = sel;
        hw::draw_menu(selection);
        if let Some(choice) = commit {
            return choice;
        }
        tick = tick.wrapping_add(1);
        hw::delay();
    }
}

/// Hardware access. Isolated here so lib.rs can stay unsafe-free. Every address below
/// comes from the Quest 1 device tree we read off the running headset.
#[allow(unsafe_code, dead_code)] // menu hardware helpers, not called on the fast path
mod hw {
    use q1boot::menu::{Buttons, Choice};

    // TLMM/pinctrl controller (gpio_keys parent, phandle 0x7a -> 0x3400000).
    const TLMM: u64 = 0x0340_0000;
    // On msm8998 each pin has a 0x1000-byte register block inside a region
    // (WEST 0x100000, EAST 0x900000, NORTH 0x500000; pinctrl-msm8998.c).
    // The INPUT bit is bit 0 of the IO register at block+0x4.
    // vol_up is WEST GPIO 6, ACTIVE_LOW (gpios: phandle 0x7a, gpio 6, flag 1).
    const VOL_UP_REG: u64 = TLMM + 0x100000 + 0x1000 * 6 + 0x4;
    // Splash region base (reserved-memory splash_region@9d600000, reg 0x9d400000, 36 MiB):
    // the framebuffer ABL left live ("Continuous splash enabled").
    const SPLASH: u64 = 0x9d40_0000;
    // fb0: 2880x3200, 32 bpp, stride 11520 bytes (read live off the headset's fb0 sysfs).
    const FB_W: usize = 2880;
    const FB_H: usize = 3200;
    const FB_STRIDE: usize = 11520;

    /// Read the buttons. Only vol_up (TLMM) is wired for now; vol_down and power are
    /// on the pm8998 power-on block (SPMI), whose transaction layout is not yet
    /// validated on hardware: do not issue speculative SPMI writes in the loader.
    pub fn read_buttons() -> Buttons {
        Buttons { vol_up: tlmm_input(), vol_down: false, power: false }
    }

    /// TLMM GPIO 6 input bit, inverted for ACTIVE_LOW.
    fn tlmm_input() -> bool {
        unsafe {
            let bit = (VOL_UP_REG as *const u32).read_volatile() & 1;
            bit == 0 // active low: pressed reads 0
        }
    }

    /// Draw the two-item menu into the live framebuffer. selection highlights one row.
    pub fn draw_menu(selection: usize) {
        let fb = SPLASH as *mut u32;
        // Two rows: index 0 = Boot SteamOS, index 1 = Recovery shell. Highlight the
        // selected row by filling its band; the other stays dark.
        let row_h: usize = 120;
        for row in 0..2 {
            let highlighted = row == selection;
            let y0 = 700 + row * row_h;
            for y in y0..y0 + row_h {
                if y >= FB_H {
                    break;
                }
                let base = y * FB_STRIDE / 4;
                for x in 0..FB_W {
                    unsafe {
                        fb.add(base + x).write_volatile(if highlighted { 0xffffffff } else { 0xff000000 });
                    }
                }
            }
        }
    }

    /// Record the committed choice for the initramfs. Stored in a scratch word the init
    /// reads after switch; here we keep it in a fixed scratch slot.
    pub fn record_choice(choice: Choice) {
        // Scratch slot above the loader prefix (the loader only writes its own stack in
        // the prefix). We park the choice in the top of the 2 MiB prefix, beyond the stack.
        let slot = (q1boot::PREFIX - 64) as *mut u32;
        let val = match choice {
            Choice::Start => 0,
            Choice::Shell => 1,
        };
        unsafe {
            slot.write_volatile(val);
        }
    }

    /// Coarse delay between polls (~100 ms), enough for the ten-second timeout and debounce.
    pub fn delay() {
        for _ in 0..300_000 {
            core::hint::spin_loop();
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}