//! Unmap/map Steam's Big Picture Xvfb window (replaces device/q1-steamui-throttle.py).
//!
//! Dynamically loads `libX11.so.6` via `dlopen` so the rest of `q1-small` stays free of X11
//! link dependencies.

use std::{
    env,
    ffi::{c_char, c_int, c_long, c_ulong, c_void, CString},
    io,
    process::Command,
};

#[repr(C)]
#[derive(Default)]
struct XWindowAttributes {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
    border_width: c_int,
    depth: c_int,
    visual: *mut c_void,
    root: c_ulong,
    class: c_int,
    bit_gravity: c_int,
    win_gravity: c_int,
    backing_store: c_int,
    backing_planes: c_ulong,
    backing_pixel: c_ulong,
    save_under: c_int,
    colormap: c_ulong,
    map_installed: c_int,
    map_state: c_int,
    all_event_masks: c_long,
    your_event_mask: c_long,
    do_not_propagate_mask: c_long,
    override_redirect: c_int,
    screen: *mut c_void,
}

/// Extract window IDs for screen-sized `("steamwebhelper" "steam")` top-level windows from
/// `xwininfo -root -children` output.
fn find_steam_windows(xwininfo: &str, size: &str) -> Vec<u64> {
    let mut out = Vec::new();
    let tag = "(\"steamwebhelper\" \"steam\")";
    for line in xwininfo.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("0x") {
            continue;
        }
        let Some(hex_end) = trimmed.find(' ') else {
            continue;
        };
        let Some(tag_pos) = trimmed.find(tag) else {
            continue;
        };
        let after_tag = trimmed[tag_pos + tag.len()..].trim_start();
        if !after_tag.starts_with(size) {
            continue;
        }
        if let Ok(win) = u64::from_str_radix(&trimmed[2..hex_end], 16) {
            out.push(win);
        }
    }
    out
}

unsafe fn sym<T>(lib: *mut c_void, name: &[u8]) -> io::Result<T> {
    let p = libc::dlsym(lib, name.as_ptr().cast::<c_char>());
    if p.is_null() {
        return Err(io::Error::other(format!(
            "missing X11 symbol {}",
            String::from_utf8_lossy(name)
        )));
    }
    Ok(std::mem::transmute_copy(&p))
}

/// Maps (`show`) or unmaps (`hide`) Steam's Big Picture Xvfb window(s), or reports them (`status`).
pub fn run(action: Option<&str>) -> io::Result<()> {
    let cmd = action.unwrap_or("status");
    if !matches!(cmd, "hide" | "show" | "status") {
        return Err(io::Error::other(
            "usage: q1-small throttle [hide|show|status]",
        ));
    }

    let display = env::var("DISPLAY").unwrap_or_else(|_| ":1".into());
    let disp_c = CString::new(display.as_str()).map_err(io::Error::other)?;

    unsafe {
        let lib = libc::dlopen(b"libX11.so.6\0".as_ptr().cast(), libc::RTLD_NOW);
        if lib.is_null() {
            return Err(io::Error::other("cannot load libX11.so.6"));
        }

        let x_open: extern "C" fn(*const c_char) -> *mut c_void = sym(lib, b"XOpenDisplay\0")?;
        let x_close: extern "C" fn(*mut c_void) -> c_int = sym(lib, b"XCloseDisplay\0")?;
        let x_screen: extern "C" fn(*mut c_void) -> c_int = sym(lib, b"XDefaultScreen\0")?;
        let x_width: extern "C" fn(*mut c_void, c_int) -> c_int = sym(lib, b"XDisplayWidth\0")?;
        let x_height: extern "C" fn(*mut c_void, c_int) -> c_int = sym(lib, b"XDisplayHeight\0")?;
        let x_attrs: extern "C" fn(*mut c_void, c_ulong, *mut XWindowAttributes) -> c_int =
            sym(lib, b"XGetWindowAttributes\0")?;
        let x_map: extern "C" fn(*mut c_void, c_ulong) -> c_int = sym(lib, b"XMapWindow\0")?;
        let x_unmap: extern "C" fn(*mut c_void, c_ulong) -> c_int = sym(lib, b"XUnmapWindow\0")?;
        let x_sync: extern "C" fn(*mut c_void, c_int) -> c_int = sym(lib, b"XSync\0")?;

        let dpy = x_open(disp_c.as_ptr());
        if dpy.is_null() {
            libc::dlclose(lib);
            return Err(io::Error::other("cannot open display"));
        }
        let scr = x_screen(dpy);
        let size = format!("{}x{}", x_width(dpy, scr), x_height(dpy, scr));

        let out = Command::new("xwininfo")
            .env("DISPLAY", &display)
            .args(["-root", "-children"])
            .output()?;
        let text = String::from_utf8_lossy(&out.stdout);

        for win in find_steam_windows(&text, &size) {
            let mut attr = XWindowAttributes::default();
            x_attrs(dpy, win as c_ulong, &mut attr);
            let was = if attr.map_state != 0 {
                "mapped"
            } else {
                "unmapped"
            };
            match cmd {
                "hide" => {
                    x_unmap(dpy, win as c_ulong);
                }
                "show" => {
                    x_map(dpy, win as c_ulong);
                }
                _ => {}
            }
            x_sync(dpy, 0);
            println!("window 0x{win:x} was {was} -> {cmd}");
        }

        x_close(dpy);
        libc::dlclose(lib);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_xwininfo_steamwebhelper_windows() {
        let sample = r#"
xwininfo: Window id: 0x3b6 (the root window) (has no name)
  3 children:
     0x1200004 "Steam Big Picture Mode": ("steamwebhelper" "steam")  1280x720+0+0  +0+0
     0x1200009 "Steam": ("steamwebhelper" "steam")  300x200+0+0  +0+0
     0x1400001 "Other": ("foo" "bar")  1280x720+0+0  +0+0
"#;
        assert_eq!(find_steam_windows(sample, "1280x720"), vec![0x1200004]);
    }
}
