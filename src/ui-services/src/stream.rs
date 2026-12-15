use super::{targets, Page, Result, Value};
use std::io::{self, Write};

const SELECT: &str = r#"
const hosts = a => (a?.remote_per_client_data ?? []).filter(d => d.installed &&
    typeof d.clientid === 'string' && /^[1-9][0-9]{0,19}$/.test(d.clientid));
const active = hosts(appStore.GetAppOverviewByAppID(250820)).filter(d => d.streaming_to_local_client);
const pick = a => {
    const list = hosts(a);
    if (active.length === 1) {
        const m = list.find(d => d.clientid === active[0].clientid);
        if (m) return m;
    }
    return list[0];
};
const pickHost = () => {
    if (active.length >= 1) return active[0];
    const sv = hosts(appStore.GetAppOverviewByAppID(250820));
    if (sv.length >= 1) return sv[0];
    for (const a of appStore.allApps) {
        const list = hosts(a);
        if (list.length >= 1) return list[0];
    }
    return undefined;
};
"#;
const LIST: &str = r#"
const games = appStore.allApps.filter(a => a.app_type === 1 && a.appid > 0 && a.display_name)
    .sort((a,b) => b.rt_last_time_played - a.rt_last_time_played)
    .slice(0,4096).map(a => [a.appid, a.display_name.slice(0,128), a.rt_last_time_played || 0,
    a.minutes_playtime_forever || 0, a.minutes_playtime_last_two_weeks || 0,
    !!pick(a), !!(a.vr_supported || a.vr_only), !!a.vr_only]);
const known = new Set(games.map(g => g[0]));
const collections = collectionStore.userCollections.slice(0, 64)
    .map(c => [String(c.displayName ?? c.m_strName ?? '').slice(0, 60),
        [...(c.allApps ?? [])].map(a => a.appid).filter(id => known.has(id))])
    .filter(c => c[0] && c[1].length);
return {games, collections};
"#;

pub fn call(body: &str) -> Result<Value> {
    let pages = targets()?;
    let shared = pages
        .iter()
        .find(|p| p["title"] == "SharedJSContext")
        .ok_or("Steam unavailable")?;
    Page::new(shared)?.evaluate(&format!("(async()=>{{{SELECT}{body}}})()"), true)
}

pub fn page(kind: &str) -> Result<()> {
    let query = match kind {
        "friends" => {
            r#"return friendStore.allFriends.slice(0,1024).map(f=>{
          const h=String(f.m_persona?.m_strAvatarHash||'');
          return [
            String(f.display_name||'Friend').slice(0,80),
            String(f.current_game_name||(['Offline','Online','Busy','Away','Snooze','Looking to trade','Looking to play'][f.m_persona?.m_ePersonaState]||'Offline')).slice(0,80),
            /^[0-9a-f]{40}$/i.test(h)&&!/^0+$/.test(h)?h.toLowerCase():''
          ];
        }).sort((a,b)=>Number(a[1]==='Offline')-Number(b[1]==='Offline'));"#
        }
        // Steam's account page: who, the friend code (the 32-bit account id), the account and Do Not Disturb.
        "profile" => {
            r#"const me = friendStore.GetFriendState(friendStore.currentUserSteamID);
        const h = String(me.persona?.m_strAvatarHash || '');
        return [String(me.display_name || '').slice(0, 80),
          /^[0-9a-f]{40}$/i.test(h) && !/^0+$/.test(h) ? h.toLowerCase() : '',
          String(me.current_game_name || me.localized_online_status || '').slice(0, 80),
          Number(me.accountid) || 0,
          String(App.m_CurrentUser?.strAccountName || '').slice(0, 64),
          !!settingsStore.m_FriendSettings?.bDoNotDisturbMode];"#
        }
        // Steam's settings as its own pages show them; the panel only reads them.
        "settings" => {
            r#"const c = settingsStore.m_ClientSettings ?? {}, f = settingsStore.m_FriendSettings ?? {};
        const mine = ['voice_mic_device_name','voice_mic_input_gain','voice_speaker_output_gain','voice_push_to_talk_setting',
          ...[0,1,2,3,4,5,6,7].map(i => 'controller_chat_radial_menu_option_' + i), 'accessibility_desktop_ui_scale',
          'disable_all_toasts','disable_toasts_in_game','play_sound_on_toast','achievement_notification_toast',
          'controllerconnect_notification_toast','controller_low_battery_notification_toast','logged_in_as_user_notification_toast',
          'download_rate_bits_per_s','download_throttle_rate','download_while_app_running','download_throttle_while_streaming',
          'show_screenshot_manager','enable_overlay','overlay_toolbar_list_view','overlay_restore_browser_tabs',
          'always_use_gamepadui_overlay','overlay_scale_interface','web_browser_home','overlay_fps_counter_corner',
          'enable_screenshot_notification','enable_screenshot_sound','save_uncompressed_screenshots','default_ping_rate',
          'steam_networking_share_ip','gamerecording_background_mode','library_home_big_art','show_store_content_on_home',
          'library_whats_new_show_only_product_updates','enable_dpi_scaling','run_at_startup','start_in_big_picture_mode',
          'always_show_user_chooser','enable_marketing_messages','smooth_scroll_webviews','enable_gpu_accelerated_webviews',
          'enable_hardware_video_decoding'];
        const friends = ['bNotifications_ShowIngame','bNotifications_ShowOnline','bNotifications_ShowMessage',
          'bNotifications_ShowChatRoomNotification','nChatFlashMode','nChatFontSize','bCategorizeInGameFriendsByGame',
          'bHideOfflineFriendsInTagGroups','bHideCategorizedFriends','bSignIntoFriends','bAnimatedAvatars','bCompactFriendsList',
          'bCompactQuickAccess','bAlwaysNewChatWindow','bDisableEmbedInlining','bRememberOpenChats','bDisableSpellcheck',
          'bDisableRoomEffects'];
        return [...mine.map(k => [k, c[k]]), ...friends.map(k => [k, f[k]])]
          .filter(v => ['boolean','number','string'].includes(typeof v[1]))
          .map(([k, v]) => [k, String(typeof v === 'boolean' ? +v : v).slice(0, 120)]);"#
        }
        "downloads" => {
            r#"const now = downloadsStore.LocalDownloadOverview ?? {};
        const row = (d, state) => {
          const a = appStore.GetAppOverviewByAppID(d.appid);
          const at = Math.max(...(d.update_type_info ?? []).filter(t => t.has_update).map(t => t.overall_percent_complete ?? 0), 0);
          const live = d.appid === now.update_appid && d.active;
          // the biggest step of each kind of update (its download), in bytes: done and total
          const steps = (d.update_type_info ?? []).map(t => (t.progress ?? [])
            .reduce((a, b) => (b.bytes_total || 0) > (a.bytes_total || 0) ? b : a, {}));
          const sum = k => steps.reduce((n, p) => n + (p[k] || 0), 0);
          return [d.appid, String(a?.display_name || 'Steam update').slice(0, 100),
            Math.round(live ? now.overall_percent_complete ?? at : at), d.paused ? 'paused' : live ? 'active' : state,
            sum('bytes_in_progress'), sum('bytes_total'), d.completed_time || 0];
        };
        const rows = [...downloadsStore.QueuedTransfers.map(d => row(d, 'queued')),
          ...downloadsStore.UnqueuedTransfers.map(d => row(d, 'stopped')),
          ...downloadsStore.ScheduledTransfers.map(d => row(d, 'later')),
          ...downloadsStore.RecentlyCompleted.map(d => row(d, 'done'))];
        const seen = new Set();
        return {paused: !!now.paused, speed: now.update_network_bytes_per_second || 0,
          peak: now.update_peak_network_bytes_per_second || 0, disk: now.update_disc_bytes_per_second || 0,
          left: now.overall_estimated_time_remaining_sec ?? -1,
          rows: rows.filter(r => !seen.has(r[0]) && seen.add(r[0])).slice(0, 64)};"#
        }
        "catalog" => LIST,
        _ => return Err("unknown page".into()),
    };
    let value = call(query)?;
    if !value.is_array() && !value.is_object() {
        return Err("library unavailable".into());
    }
    io::stdout()
        .lock()
        .write_all(&serde_json::to_vec(&value)?)?;
    Ok(())
}
pub fn catalog() -> Result<()> {
    page("catalog")
}

/// What Steam asks while a game starts on the PC (2026-12-14). It asks through callbacks whose dialogs are drawn in
/// Steam's own window, which nobody sees here: a game with a choice to make (Subnautica: flat or VR) waited there for
/// ever. The way to play is chosen by our button, so the questions about it are answered here. A licence to accept
/// and two versions of a save are the user's to settle: the start ends with Steam's code for it, and the panel says so.
const ANSWERS: &str = r#"
const S = SteamClient.Streaming;
const q = window.__q1launch ??= {};
const mine = id => q.state === 0 && Date.now() < q.until && (!id || id === q.id);
if (!q.ready) {
    q.ready = true;
    S.RegisterForStreamingPrelaunchCheck(id => {
        // Steam answers this one by itself when it has nothing to show
        if (mine(id)) setTimeout(() => { if (mine(id) && !q.started) S.StreamingContinueStreamGame(); }, 1000);
    });
    S.RegisterForStreamingShowLaunchOptions((id, list) => {
        if (mine(id)) S.StreamingSetLaunchOption(choose(list ?? [], q.vr) ?? q.option);
    });
    const end = code => id => { if (mine(id)) { q.state = code; S.CancelStreamGame(); } };
    S.RegisterForStreamingShowEula(end(5));
    S.RegisterForStreamingShowCloudConflict(end(31));
    S.RegisterForStreamingStillDownloading(end(10));
    S.RegisterForStreamingLaunchComplete(code => { if (mine()) q.state = code; });
    S.RegisterForStreamingClientStarted(() => { if (mine()) { q.started = true; q.state = 1; } });
}
"#;
/// The index of the launch option to play with: k_ELaunchOptionType 5 OpenVR, 16 OpenXR, 13 OculusVR, 1 default,
/// 0 none. Undefined when the game cannot be played that way.
const CHOOSE: &str = r#"
const choose = (list, vr) => {
    const is = o => !!o.bIsVRLaunchOption || [5, 13, 15, 16].includes(o.eType);
    const rank = vr ? [5, 16, 13, 15] : [1, 0];
    const fit = list.filter(o => is(o) === vr && o.eType !== 14);
    const at = o => { const i = rank.indexOf(o.eType); return i < 0 ? rank.length : i; };
    return fit.sort((a, b) => at(a) - at(b) || a.nIndex - b.nIndex)[0]?.nIndex;
};
"#;

fn request(id: u32, vr: bool) -> String {
    format!(
        r#"
    const a=appStore.GetAppOverviewByAppID({id});
    if (!a || a.appid !== {id} || a.app_type !== 1) return false;
    const pc=pick(a);
    if (!pc) return false;
    if (pc.streaming_to_local_client) return true;
    {CHOOSE}{ANSWERS}
    const list = await SteamClient.Apps.GetLaunchOptionsForApp({id}) ?? [];
    const option = choose(list, {vr});
    if ({vr} && option === undefined && list.length) return false;
    Object.assign(q, {{id:{id}, vr:{vr}, option: option ?? -1, state: 0, started: false, until: Date.now() + 60000}});
    const r = await SteamClient.Apps.StreamGame({id},pc.clientid,q.option);
    return r !== false;
    "#
    )
}

/// Starts a game of the PC and waits until its picture is on the way. Flat games come through Steam Remote Play
/// (streaming_client, the Theater screen); with `vr`, Steam starts SteamVR on the PC, its link (vrlink) and the game.
/// On failure, Err holds Steam's k_ERemoteClientLaunch code when there is one.
pub fn start(id: u32, vr: bool) -> std::result::Result<(), u8> {
    let joined = pid_by_comm(VRLINK).is_some();
    if id == 0 || !call(&request(id, vr)).is_ok_and(|v| v == true) {
        return Err(0);
    }
    let want = if vr { VRLINK } else { STREAM };
    // in a session already, the game joins it: Steam's own word tells when
    let joins = vr && joined;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(if vr { 50 } else { 30 });
    while std::time::Instant::now() < deadline {
        // Remote Play beside a Steam Link VR session breaks it: the session wins
        if joined && pid_by_comm(STREAM).is_some() {
            stop_by_comm(&[STREAM], 3);
            return Err(23);
        }
        if !joins && pid_by_comm(want).is_some() {
            return Ok(());
        }
        let state = call("return window.__q1launch?.state ?? 0;").ok().and_then(|v| v.as_u64()).unwrap_or(0);
        if state > 1 {
            return Err(state.min(99) as u8);
        }
        if state == 1 && joins {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    let _ = call("window.__q1launch.state = 6; SteamClient.Streaming.CancelStreamGame(); return true;");
    Err(6)
}

pub fn desktop() -> Result<()> {
    // a second request would start a second streaming_client beside the first
    if pid_by_comm(STREAM).is_some() {
        return Ok(());
    }
    let body = r#"
    const pc = pickHost();
    if (!pc) return false;
    if (SteamClient?.RemotePlay?.StartDesktopStream) {
        await SteamClient.RemotePlay.StartDesktopStream(pc.clientid);
        return true;
    }
    return false;
    "#;
    if call(body)? != true {
        return Err("PC desktop stream unavailable".into());
    }
    Ok(())
}

/// Ends every flat stream. There is no SteamClient call for it (StopStreamingSession is the host's and throws):
/// streaming_client is asked to stop, then ended if it has not after 3 s.
pub fn stop() -> Result<()> {
    if stop_by_comm(&[STREAM], 3) {
        return Ok(());
    }
    signal_by_comm(&[STREAM], "-KILL");
    if gone(&[STREAM], 1) {
        return Ok(());
    }
    Err("the stream did not stop".into())
}

const STREAM: &str = "streaming_client";
const VRLINK: &str = "vrlinkrunthread";

/// The kernel keeps 15 bytes of a process name: "streaming_client" reads "streaming_clien" (2026-12-14, the
/// Disconnect button never matched it, and streams piled up).
fn is_comm(comm: &str, name: &str) -> bool {
    comm.trim() == &name[..name.len().min(15)]
}

/// PID of the first process named `comm`.
fn pid_by_comm(comm: &str) -> Option<String> {
    let entries = std::fs::read_dir("/proc").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str() else { continue };
        if !pid.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let c = std::fs::read_to_string(entry.path().join("comm")).unwrap_or_default();
        if is_comm(&c, comm) {
            return Some(pid.to_owned());
        }
    }
    None
}

/// Sends `signal` to every process named one of `comms`, by PID.
fn signal_by_comm(comms: &[&str], signal: &str) {
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid) = name.to_str() else { continue };
            if !pid.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let comm = std::fs::read_to_string(entry.path().join("comm")).unwrap_or_default();
            if comms.iter().any(|c| is_comm(&comm, c)) {
                let _ = std::process::Command::new("/usr/bin/kill")
                    .args([signal, pid])
                    .status();
            }
        }
    }
}

fn gone(comms: &[&str], seconds: u64) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    loop {
        if comms.iter().all(|c| pid_by_comm(c).is_none()) {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn stop_by_comm(comms: &[&str], seconds: u64) -> bool {
    signal_by_comm(comms, "-TERM");
    gone(comms, seconds)
}

/// Steam Link VR = SteamVR on the PC (app 250820). Starting uses the same
/// StreamGame call as a PC game, but Steam then spawns run_vrlink.sh instead
/// of streaming_client, and the session is a full VR scene (vrlink), not the
/// flat Theater overlay. Stopping such a session has no SteamClient call:
/// SIGTERM to the vrlink process (comm vrlinkrunthread) ends it cleanly.
pub fn vr_start() -> Result<()> {
    // Already running? Then this is a no-op success.
    if pid_by_comm(VRLINK).is_some() {
        return Ok(());
    }
    // SteamVR (250820) is not a regular game app_type in the catalog sense, so
    // reuse the generic request path but accept the VR app overview: pick the
    // host SteamVR is installed on and StreamGame it.
    let body = r#"
    const pc = pickHost();
    if (!pc) return false;
    if (pc.streaming_to_local_client) return true;
    const r = await SteamClient.Apps.StreamGame(250820, pc.clientid, -1);
    return r !== false;
    "#;
    if call(body)? != true {
        return Err("SteamVR on PC unavailable".into());
    }
    // Wait (bounded) for vrlink to appear, like vrstream.sh does.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < deadline {
        if pid_by_comm(VRLINK).is_some() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err("Steam Link VR did not start (no vrlink process)".into())
}

pub fn vr_stop() -> Result<()> {
    // No SteamClient call ends a client-side VR session (StopStreamingSession
    // is the host's API and throws without a session id). SIGTERM to the
    // vrlinkrunthread PID is the documented clean stop: gone in ~1 s, Steam
    // and SteamVR stay up, and a new session can start immediately.
    if stop_by_comm(&[VRLINK, "vrlink"], 10) {
        return Ok(());
    }
    Err("Steam Link VR did not stop".into())
}

#[test]
fn names_as_the_kernel_keeps_them() {
    assert!(is_comm("streaming_clien\n", STREAM));
    assert!(is_comm("vrlinkrunthread\n", VRLINK));
    assert!(!is_comm("streaming\n", STREAM));
}
#[test]
fn selection() {
    assert!(request(42, true).contains("StreamGame(42,pc.clientid,q.option)"));
    assert!(request(42, true).contains("choose(list, true)"));
    assert!(!LIST.contains("StreamGame"));
    assert_eq!(start(0, false), Err(0));
}
