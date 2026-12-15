//! Games on the headset itself: install, uninstall, and the downloads under way.
//!   q1-ui install-check <game>   {"need":bytes,"free":bytes}; exit 100 + reason when it cannot be installed
//!   q1-ui install <game>, uninstall <game>
//!   q1-ui download pause|resume | remove <game> | now <game>
//! Steam's own install dialog is a state machine in its client (SteamClient.Installs); its window is never seen here,
//! so the states are followed from this side. The client's own id is "0" in every call.
use super::{stream::call, Result};
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

// k_EInstallMgrState*
const NONE: u64 = 0;
const SHOW_CONFIG: u64 = 7;
const SHOW_EULAS: u64 = 8;
const COMPLETE: u64 = 14;
const FAILED: u64 = 15;
const CANCELED: u64 = 16;

/// What stops an install, as the exit code over 100 (the panel words it).
const NO_ROOM: u8 = 60;
const LICENCE: u8 = 61;
const REFUSED: u8 = 62;

struct Wizard {
    state: u64,
    need: u64,
    free: u64,
}
fn wizard() -> Option<Wizard> {
    let v = call(
        "const i = await SteamClient.Installs.GetInstallManagerInfo();
         return [i.eInstallState, i.nDiskSpaceRequired, i.nDiskSpaceAvailable, i.eAppError];",
    )
    .ok()?;
    let n = |i: usize| v[i].as_f64().map_or(0, |v| v as u64);
    Some(Wizard { state: if n(3) > 0 { FAILED } else { n(0) }, need: n(1), free: n(2) })
}
fn cancel() {
    let _ = call("await SteamClient.Installs.CancelInstall(); return true;");
}
/// Waits until Steam's dialog is in a state `done` knows.
fn until(seconds: u64, done: impl Fn(u64) -> bool) -> Option<Wizard> {
    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end {
        if let Some(w) = wizard().filter(|w| done(w.state)) {
            return Some(w);
        }
        sleep(Duration::from_millis(250));
    }
    None
}
/// Opens the dialog for a game and brings it to the page with the folder and the size.
fn open(id: u32) -> std::result::Result<Wizard, u8> {
    let owned = call(&format!(
        "const a = appStore.GetAppOverviewByAppID({id});
         if (!a || a.app_type !== 1 || a.local_per_client_data?.installed) return false;
         await SteamClient.Installs.CancelInstall();
         SteamClient.Installs.OpenInstallWizard([{id}], '0');
         return true;"
    ));
    if !owned.is_ok_and(|v| v == true) {
        return Err(REFUSED);
    }
    let ends = |s| matches!(s, SHOW_CONFIG | SHOW_EULAS | 4 | 6 | 11 | 13 | COMPLETE | FAILED | CANCELED);
    match until(20, ends) {
        Some(w) if w.state == SHOW_CONFIG => Ok(w),
        Some(w) if w.state == SHOW_EULAS => {
            cancel();
            Err(LICENCE)
        }
        _ => {
            cancel();
            Err(REFUSED)
        }
    }
}
pub fn check(id: u32) -> std::result::Result<(), u8> {
    let w = open(id)?;
    cancel();
    println!("{{\"need\":{},\"free\":{}}}", w.need, w.free);
    Ok(())
}
pub fn install(id: u32) -> std::result::Result<(), u8> {
    let w = open(id)?;
    if w.need > w.free {
        cancel();
        return Err(NO_ROOM);
    }
    // no shortcuts: there is no desktop to put them on
    let go = "SteamClient.Installs.SetCreateShortcuts?.(false, false); SteamClient.Installs.ContinueInstall(); return true;";
    if call(go).is_err() {
        cancel();
        return Err(REFUSED);
    }
    match until(20, |s| s == NONE || s >= COMPLETE || s == SHOW_EULAS || s == 4 || s == 6) {
        Some(w) if matches!(w.state, NONE | COMPLETE) => Ok(()),
        Some(w) if w.state == SHOW_EULAS => {
            cancel();
            Err(LICENCE)
        }
        _ => {
            cancel();
            Err(REFUSED)
        }
    }
}
pub fn uninstall(id: u32) -> std::result::Result<(), u8> {
    let here = format!("appStore.GetAppOverviewByAppID({id})?.local_per_client_data?.installed");
    // the last argument: already confirmed, by the panel
    let ask = format!("if (!{here}) return false; SteamClient.Installs.OpenUninstallWizard([{id}], '0', true); return true;");
    if !call(&ask).is_ok_and(|v| v == true) {
        return Err(REFUSED);
    }
    let end = Instant::now() + Duration::from_secs(25);
    while Instant::now() < end {
        if call(&format!("return !!{here};")).is_ok_and(|v| v == false) {
            return Ok(());
        }
        sleep(Duration::from_millis(500));
    }
    Err(REFUSED)
}
fn verb(what: &str, id: u32) -> Option<String> {
    let d = "SteamClient.Downloads.";
    Some(match what {
        "pause" => format!("{d}EnableAllDownloads(false, '0'); return true;"),
        "resume" => format!("{d}EnableAllDownloads(true, '0'); return true;"),
        "now" if id > 0 => format!("{d}ResumeAppUpdate({id}, '0'); return true;"),
        "remove" if id > 0 => format!("{d}RemoveFromDownloadList({id}, '0'); return true;"),
        // the Completed list's "Clear All": each finished game off the list, as its own X does
        "clear" => format!(
            "for (const x of downloadsStore.RecentlyCompleted ?? []) {d}RemoveFromDownloadList(x.appid, '0'); return true;"
        ),
        _ => return None,
    })
}
pub fn download(what: &str, id: u32) -> Result<()> {
    if call(&verb(what, id).ok_or("expected pause, resume, clear, now <game> or remove <game>")?)? != true {
        return Err("Steam did not take it".into());
    }
    Ok(())
}

#[test]
fn only_known_verbs() {
    assert!(verb("pause", 0).unwrap().contains("EnableAllDownloads(false, '0')"));
    assert!(verb("remove", 42).unwrap().contains("RemoveFromDownloadList(42, '0')"));
    assert!(verb("remove", 0).is_none());
    assert!(verb("other", 42).is_none());
}
