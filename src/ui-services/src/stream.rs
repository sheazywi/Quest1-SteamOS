//! `q1-ui` pages and streaming controls: library/catalog, friends, profile, settings, downloads,
//! launching a game on the PC (flat Remote Play or Steam Link VR), and stopping streams.
use super::{targets, Page, Result, Value};
use std::{
    io::{self, Write},
    thread::sleep,
    time::{Duration, Instant},
};

/// JavaScript shared by the game requests: finds installed Remote Play hosts for an app, and
/// picks the host to stream from (active session first, then SteamVR, then the first app with one).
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
/// JavaScript for the catalog page: apps, collections, favorites and soundtracks.
const LIST: &str = r#"
// Games, music albums and non-Steam shortcuts. Avoid expanding app details.
const games = appStore.allApps.filter(a => [1, 8192, 1073741824].includes(a.app_type) && a.appid > 0 && a.display_name)
    .sort((a,b) => b.rt_last_time_played - a.rt_last_time_played)
    .slice(0,4096).map(a => [a.appid, a.display_name.slice(0,128), a.rt_last_time_played || 0,
    a.minutes_playtime_forever || 0, a.minutes_playtime_last_two_weeks || 0,
    !!pick(a), !!(a.vr_supported || a.vr_only), !!a.vr_only]);
const known = new Set(games.map(g => g[0]));
const collections = collectionStore.userCollections.slice(0, 64)
    .map(c => [String(c.displayName ?? c.m_strName ?? '').slice(0, 60),
        [...(c.allApps ?? [])].map(a => a.appid).filter(id => known.has(id))])
    .filter(c => c[0] && c[1].length);
const favorites = games.filter(g => collectionStore.BIsFavorite?.(g[0])).map(g => g[0]);
const soundtracks = appStore.allApps.filter(a => a.app_type === 8192 && known.has(a.appid)).map(a => a.appid);
return {games, collections, favorites, soundtracks};
"#;

/// Evaluates `body` (JavaScript) in Steam's shared JS context with [`SELECT`] helpers available,
/// awaiting the result.
pub fn call(body: &str) -> Result<Value> {
    let pages = targets()?;
    let shared = pages
        .iter()
        .find(|p| p["title"] == "SharedJSContext")
        .ok_or("Steam unavailable")?;
    Page::new(shared)?.evaluate(&format!("(async()=>{{{SELECT}{body}}})()"), true)
}

/// Prints one of Steam's panel pages (`friends`, `profile`, `system-info`, `settings`,
/// `downloads`, `catalog`) as JSON.
pub fn page(kind: &str) -> Result<()> {
    let query = match kind {
        "friends" => {
            r#"const favorites = new Set((friendStore.favoriteFriends ?? []).map(f => f?.accountid).filter(Boolean));
        return friendStore.allFriends.slice(0,1024).map(f=>{
          const h=String(f.m_persona?.m_strAvatarHash||'');
          return [
            String(f.display_name||'Friend').slice(0,80),
            String(f.current_game_name||(['Offline','Online','Busy','Away','Snooze','Looking to trade','Looking to play'][f.m_persona?.m_ePersonaState]||'Offline')).slice(0,80),
            /^[0-9a-f]{40}$/i.test(h)&&!/^0+$/.test(h)?h.toLowerCase():'',
            favorites.has(f.accountid) ? 'favorite' : '',
            String(Number(f.m_persona?.m_rtLastSeenOnline) || 0)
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
        // Steam's settings as its own pages show them, plus what its web stores hold for the pages the panel draws.
        "system-info" => {
            r#"const rows = [];
            const client = window.SteamClient;
            const settings = window.settingsStore?.settings;
            if (typeof client?.Updates?.CheckForUpdates === 'function') rows.push(['@check', '1']);
            if (settings?.bIsInClientBeta === false) rows.push(['@channel', 'No beta chosen']);
            else if (settings?.bIsInClientBeta === true) {
                const beta = settings.vecAvailableClientBetas?.find(b => b.nBetaID === settings.nSelectedBetaID);
                rows.push(['@channel', String(beta?.strName || settings.strCurrentBetaName || 'Steam Beta').slice(0,80)]);
            }
            try {
                const lang = await client.Settings.GetCurrentLanguage();
                const languages = await client.Settings.GetAvailableLanguages();
                const choices = languages.filter(l => l.strShortName).map(l => {
                    const data = l.strShortName;
                    const label = l.strEnglishName || data[0].toUpperCase()+data.slice(1);
                    return {data, label};
                });
                const current = languages.find(l => l.language === lang || l.strShortName === lang);
                if (current) {
                    rows.push(['_language', current.strShortName]);
                    rows.push(['@languages', JSON.stringify(choices)]);
                }
            } catch {}
            return rows;"#
        }
        "settings" => {
            r#"const c = settingsStore.m_ClientSettings ?? {}, f = settingsStore.m_FriendSettings ?? {};
        const p = settingsStore.communityPreferences ?? {};
        const mine = ['enable_ui_sounds','voice_mic_device_name','voice_mic_input_gain','voice_speaker_output_gain','voice_push_to_talk_setting',
          ...[0,1,2,3,4,5,6,7].map(i => 'controller_chat_radial_menu_option_' + i),
          'accessibility_desktop_ui_scale','accessibility_minimum_font_size','accessibility_high_contrast_mode',
          'accessibility_reduce_motion','accessibility_mono_audio','accessibility_screen_reader_enabled',
          'disable_all_toasts','disable_toasts_in_game','play_sound_on_toast','achievement_notification_toast',
          'achievement_notification_sound','controllerconnect_notification_toast','controllerconnect_notification_sound',
          'controller_low_battery_notification_toast','controller_low_battery_notification_sound',
          'logged_in_as_user_notification_toast','logged_in_as_user_notification_sound',
          'download_region','download_throttle_rate','download_rate_bits_per_s','default_app_update_behavior',
          'restrict_auto_updates','restrict_auto_updates_start','restrict_auto_updates_end','download_while_app_running',
          'download_throttle_while_streaming','download_peer_content','enable_shader_precache',
          'enable_shader_background_processing','shader_precached_size','cloud_enabled','show_screenshot_manager',
          'enable_overlay','overlay_toolbar_list_view','overlay_restore_browser_tabs','always_use_gamepadui_overlay',
          'overlay_scale_interface','overlay_key','web_browser_home','overlay_fps_counter_corner',
          'overlay_fps_counter_detail_level','overlay_fps_counter_fps_graph','overlay_fps_counter_cpu_graph',
          'overlay_fps_counter_allow_km_driver','overlay_fps_counter_scale_factor','overlay_fps_counter_saturation_factor',
          'overlay_fps_counter_bgopacity','overlay_fps_counter_high_contrast','default_ping_rate','server_ping_rate',
          'steam_networking_share_ip','enable_screenshot_notification','enable_screenshot_sound',
          'save_uncompressed_screenshots','enable_avif_screenshots','screenshots_path',
          'gamescope_include_steamui_in_screenshots','gamerecording_background_mode','library_home_big_art',
          'show_store_content_on_home','library_whats_new_show_only_product_updates','show_copy_count_in_library',
          'library_display_size','library_low_bandwidth_mode','library_low_perf_mode',
          'library_disable_community_content','library_display_icon_in_game_list',
          'ready_to_play_includes_streaming','show_steam_deck_info','start_page','enable_dpi_scaling',
          'run_at_startup','start_in_big_picture_mode','always_show_user_chooser','enable_marketing_messages',
          'smooth_scroll_webviews','enable_gpu_accelerated_webviews','enable_hardware_video_decoding',
          'broadcast_permissions','broadcast_output_width','broadcast_output_height','broadcast_bitrate',
          'broadcast_encoding_option','broadcast_record_all_video','broadcast_record_all_audio',
          'broadcast_record_microphone','broadcast_show_upload_stats','broadcast_show_live_reminder',
          'broadcast_chat_corner'];
        const friends = ['bNotifications_ShowIngame','bSounds_PlayIngame','bNotifications_ShowOnline','bSounds_PlayOnline',
          'bNotifications_ShowMessage','bSounds_PlayMessage','bNotifications_ShowChatRoomNotification',
          'bSounds_PlayChatRoomNotification','bNotifications_EventsAndAnnouncements','bSounds_EventsAndAnnouncements',
          'nChatFlashMode','nChatFontSize','bCategorizeInGameFriendsByGame','bHideOfflineFriendsInTagGroups',
          'bHideCategorizedFriends','bForceAlphabeticFriendSorting','bSignIntoFriends','bAnimatedAvatars',
          'bCompactFriendsList','bCompactQuickAccess','bAlwaysNewChatWindow','bDisableEmbedInlining','bRememberOpenChats',
          'bDisableSpellcheck','bDisableRoomEffects','bSingleWindowMode'];
        const community = ['bParenthesizeNicknames','eTextFilterSetting','bTextFilterIgnoreFriends'];
        const out = [...mine.map(k => [k, c[k]]), ...friends.map(k => [k, f[k]]), ...community.map(k => [k, p[k]])];
        const V = window.g_FriendsUIApp?.GetVoiceInterface?.() ?? window.g_FriendsUIApp?.m_VoiceChatStore;
        if (V) {
          const b = v => v ? 1 : 0;
          const ptt = !!V.GetPushToTalkEnabled?.(), ptm = !!V.GetPushToMuteEnabled?.();
          const voice = {
            voice_input_gain: V.GetVoiceInputGain?.(),
            voice_output_gain: V.GetVoiceOutputGain?.(),
            voice_selected_mic: V.GetSelectedMic?.(),
            voice_selected_output: V.GetSelectedOutputDevice?.(),
            voice_transmission_type: ptm ? 2 : ptt ? 1 : 0,
            voice_noise_gate: V.GetUseNoiseGateLevel?.(),
            voice_ptt_sounds: b(V.GetPushToTalkOrMuteSoundsEnabled?.()),
            voice_echo_cancellation: b(V.GetUseEchoCancellation?.()),
            voice_noise_cancellation: b(V.GetUseNoiseCancellation?.()),
            voice_agc: b(V.GetUseAutoGainControl?.())
          };
          for (const k in voice) out.push([k, voice[k]]);
        }
        const rp = window.RemotePlayStore_SteamUI?.settings?.bRemotePlayEnabled;
        if (typeof rp === 'boolean') out.push(['enable_remote_play', rp]);
        const st = settingsStore.settings ?? {};
        if (Array.isArray(st.vecValidDownloadRegions)) {
          out.push(['@regions', JSON.stringify(st.vecValidDownloadRegions.map(r => ({id: r.nRegionID, label: String(r.strRegionName ?? '')})))]);
        }
        if (Array.isArray(st.vecValidAutoUpdateRestrictHours)) {
          out.push(['@hours', JSON.stringify(st.vecValidAutoUpdateRestrictHours.map(h => ({id: h.nHour, label: String(h.strDisplay ?? '')})))]);
        }
        try {
          const devs = await navigator.mediaDevices.enumerateDevices();
          const mic = [{label: 'Default', data: 'default'}], outs = [{label: 'Default', data: 'default'}];
          for (const d of devs) {
            const name = d.deviceId === 'communications' ? 'Communications' : (d.label || (d.kind === 'audioinput' ? 'Microphone' : 'Output'));
            if (d.kind === 'audioinput' && d.deviceId !== 'default') mic.push({label: name, data: d.deviceId});
            if (d.kind === 'audiooutput' && d.deviceId !== 'default') outs.push({label: name, data: d.deviceId});
          }
          out.push(['@mics', JSON.stringify(mic)], ['@outputs', JSON.stringify(outs)]);
        } catch {}
        out.push(['_toasts', (c.disable_all_toasts ? '1' : '0') + (c.disable_toasts_in_game ? '1' : '0')]);
        return out.filter(v => ['boolean','number','string'].includes(typeof v[1]))
          .map(([k, v]) => [k, String(typeof v === 'boolean' ? +v : v).slice(0, 8000)]);"#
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

/// Prints the library catalog (see [`LIST`]).
pub fn catalog() -> Result<()> {
    page("catalog")
}

/// Checks a setting's key (the panel only passes its own names) and writes the JS string.
fn js_str(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
}

/// Writes one of Steam's settings. `kind` is the protobuf field's kind: b bool, i int, f float, s/u string.
/// Voice and Friends settings go through the stores Steam's own pages use; a client setting through the setter
/// its own hook hands out (`GetClientSetting`), which builds the typed message the client expects.
pub fn set(key: &str, value: &str, kind: &str) -> Result<()> {
    // Keys are restricted to ASCII alphanumerics, underscore and `@` (pseudo-settings such as `@check`).
    if key.is_empty()
        || key.len() > 96
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'@')
    {
        return Err("bad setting".into());
    }
    if !matches!(kind, "" | "b" | "i" | "f" | "s" | "u") {
        return Err("bad setting kind".into());
    }
    let body = format!(
        r#"const key = {}, raw = {}, kind = {};
        const S = window.settingsStore;
        const truth = raw === '1' || raw === 'true';
        const num = Number(raw);
        const val = k => k === 'b' ? truth : (k === 'i' ? Math.trunc(num) : (k === 'f' ? num : raw));
        if (key === '_language') {{
          const choices = await SteamClient.Settings.GetAvailableLanguages();
          if (!choices.some(l => l.strShortName === raw)) throw new Error('unknown language');
          return (await SteamClient.Settings.SetCurrentLanguage(raw)) !== false;
        }}
        if (key === '_check_updates') {{
          return (await SteamClient.Updates.CheckForUpdates()) !== false;
        }}
        if (key === '_toasts') {{
          if (!S) throw new Error('unavailable');
          const a = S.GetClientSetting('disable_all_toasts'), g = S.GetClientSetting('disable_toasts_in_game');
          if (!a || !g) throw new Error('unknown');
          a[1](raw[0] === '1');
          g[1](raw[1] === '1');
          return true;
        }}
        if (key === '_clear_download_cache') {{
          await SteamClient.Settings.ClearDownloadCache();
          return true;
        }}
        if (key === 'enable_remote_play') {{
          await SteamClient.RemotePlay.SetRemotePlayEnabled(truth);
          return true;
        }}
        if (key === 'bSingleWindowMode') {{
          await SteamClient.Messaging.PostMessage('LibraryCommands', 'ToggleDockedMode', JSON.stringify({{checked: truth}}));
          return true;
        }}
        if (key.startsWith('voice_')) {{
          const V = window.g_FriendsUIApp?.GetVoiceInterface?.() ?? window.g_FriendsUIApp?.m_VoiceChatStore;
          if (!V) throw new Error('voice unavailable');
          switch (key) {{
            case 'voice_input_gain': V.SetVoiceInputGain(num); break;
            case 'voice_output_gain': V.SetVoiceOutputGain(num); break;
            case 'voice_selected_mic': V.SetSelectedMic(raw); break;
            case 'voice_selected_output': V.SetSelectedOutput(raw); break;
            case 'voice_transmission_type': {{
              const t = Math.trunc(num);
              if (t === 2) {{
                SteamClient.WebChat?.SetPushToMuteEnabled?.(true);
                V.SetPushToMuteEnabled(true);
              }} else {{
                const ptt = t === 1;
                SteamClient.WebChat?.SetPushToTalkEnabled?.(ptt);
                V.SetPushToTalkEnabled(ptt);
              }}
              break;
            }}
            case 'voice_noise_gate': V.SetUseNoiseGateLevel(Math.trunc(num)); break;
            case 'voice_ptt_sounds': V.SetPushToTalkOrMuteSoundsEnabled(truth); break;
            case 'voice_echo_cancellation': V.SetUseEchoCancellation(truth); break;
            case 'voice_noise_cancellation': V.SetUseNoiseCancellation(truth); break;
            case 'voice_agc': V.SetUseAutoGainControl(truth); break;
            default: throw new Error('unknown voice setting');
          }}
          return true;
        }}
        if (!S) throw new Error('unavailable');
        const community = ['bParenthesizeNicknames', 'eTextFilterSetting', 'bTextFilterIgnoreFriends'];
        if (community.includes(key)) {{
          S.UpdateCommunityPreference(key, val(kind));
          return true;
        }}
        const friends = ['bNotifications_ShowIngame','bSounds_PlayIngame','bNotifications_ShowOnline','bSounds_PlayOnline',
          'bNotifications_ShowMessage','bSounds_PlayMessage','bNotifications_ShowChatRoomNotification',
          'bSounds_PlayChatRoomNotification','bNotifications_EventsAndAnnouncements','bSounds_EventsAndAnnouncements',
          'nChatFlashMode','nChatFontSize','bCategorizeInGameFriendsByGame','bHideOfflineFriendsInTagGroups',
          'bHideCategorizedFriends','bForceAlphabeticFriendSorting','bSignIntoFriends','bAnimatedAvatars',
          'bCompactFriendsList','bCompactQuickAccess','bAlwaysNewChatWindow','bDisableEmbedInlining','bRememberOpenChats',
          'bDisableSpellcheck','bDisableRoomEffects'];
        if (friends.includes(key)) {{
          S.UpdateFriendSetting(key, val(kind));
          return true;
        }}
        const g = S.GetClientSetting(key);
        if (!g || typeof g[1] !== 'function') throw new Error('unknown setting');
        let v = raw;
        if (kind === 'b') v = truth;
        else if (kind === 'i') v = Math.trunc(num);
        else if (kind === 'f') v = num;
        else if (kind === 's' || kind === 'u') v = raw;
        else if (typeof g[0] === 'boolean') v = truth;
        else if (typeof g[0] === 'number' && Number.isInteger(g[0])) v = Math.trunc(num);
        else if (typeof g[0] === 'number') v = num;
        await g[1](v);
        return true;"#,
        js_str(key),
        js_str(value),
        js_str(kind),
    );
    if call(&body)? != true {
        return Err("the setting was not changed".into());
    }
    Ok(())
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

/// Builds the JavaScript request that starts app `id`, choosing a VR launch option when `vr`.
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

/// How long to wait for a flat stream's client process or a VR link process to appear.
const FLAT_START_TIMEOUT_SECS: u64 = 30;
const VR_START_TIMEOUT_SECS: u64 = 50;
/// Poll interval while waiting for the launch state or process.
const LAUNCH_POLL_INTERVAL: Duration = Duration::from_millis(400);
/// Steam's launch-state code stored when the wait times out and the stream is cancelled.
const LAUNCH_TIMEOUT_CODE: u8 = 6;
/// Steam's code for "a Remote Play stream conflicted with a Steam Link VR session".
const STREAM_CONFLICT_CODE: u8 = 23;

/// Starts a game of the PC and waits until its picture is on the way. Flat games come through Steam Remote Play
/// (streaming_client, the Theater screen); with `vr`, Steam starts SteamVR on the PC, its link (vrlink) and the game.
/// On failure, Err holds Steam's k_ERemoteClientLaunch code when there is one.
pub fn start(id: u32, vr: bool) -> std::result::Result<(), u8> {
    let already_streaming_vr = pid_by_comm(VRLINK).is_some();
    if id == 0 || !call(&request(id, vr)).is_ok_and(|v| v == true) {
        return Err(0);
    }
    let expected_process = if vr { VRLINK } else { STREAM };
    // in a session already, the game joins it: Steam's own word tells when
    let joins_existing_vr = vr && already_streaming_vr;
    let timeout_secs = if vr {
        VR_START_TIMEOUT_SECS
    } else {
        FLAT_START_TIMEOUT_SECS
    };
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    while Instant::now() < deadline {
        // Remote Play beside a Steam Link VR session breaks it: the session wins
        if already_streaming_vr && pid_by_comm(STREAM).is_some() {
            stop_by_comm(&[STREAM], 3);
            return Err(STREAM_CONFLICT_CODE);
        }
        if !joins_existing_vr && pid_by_comm(expected_process).is_some() {
            return Ok(());
        }
        let state = call("return window.__q1launch?.state ?? 0;")
            .ok()
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        if state > 1 {
            return Err(state.min(99) as u8);
        }
        if state == 1 && joins_existing_vr {
            return Ok(());
        }
        sleep(LAUNCH_POLL_INTERVAL);
    }
    let _ =
        call("window.__q1launch.state = 6; SteamClient.Streaming.CancelStreamGame(); return true;");
    Err(LAUNCH_TIMEOUT_CODE)
}

/// Starts the PC's desktop stream (Theater) unless a flat stream client is already running.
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

/// Flat Remote Play client process name.
const STREAM: &str = "streaming_client";
/// Steam Link VR client process name.
const VRLINK: &str = "vrlinkrunthread";
/// How often to poll while waiting for processes to exit.
const GONE_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The kernel keeps 15 bytes of a process name: "streaming_client" reads "streaming_clien" (2026-12-14, the
/// Disconnect button never matched it, and streams piled up).
fn is_comm(comm: &str, name: &str) -> bool {
    comm.trim() == &name[..name.len().min(15)]
}

/// Lists `(pid, comm)` for every numeric `/proc/<pid>` entry, in directory order.
fn process_comms() -> Vec<(String, String)> {
    let mut processes = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return processes;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str() else { continue };
        if !pid.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let comm = std::fs::read_to_string(entry.path().join("comm")).unwrap_or_default();
        processes.push((pid.to_owned(), comm));
    }
    processes
}

/// PID of the first process named `comm`.
fn pid_by_comm(comm: &str) -> Option<String> {
    process_comms()
        .into_iter()
        .find(|(_, name)| is_comm(name, comm))
        .map(|(pid, _)| pid)
}

/// Sends `signal` to every process named one of `comms`, by PID.
fn signal_by_comm(comms: &[&str], signal: &str) {
    for (pid, comm) in process_comms() {
        if comms.iter().any(|c| is_comm(&comm, c)) {
            let _ = std::process::Command::new("/usr/bin/kill")
                .args([signal, &pid])
                .status();
        }
    }
}

/// Waits until none of the named processes exist, up to `seconds`.
fn gone(comms: &[&str], seconds: u64) -> bool {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    loop {
        if comms.iter().all(|c| pid_by_comm(c).is_none()) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        sleep(GONE_POLL_INTERVAL);
    }
}

/// Sends SIGTERM to `comms` and waits up to `seconds` for them to exit.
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
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if pid_by_comm(VRLINK).is_some() {
            return Ok(());
        }
        sleep(Duration::from_millis(500));
    }
    Err("Steam Link VR did not start (no vrlink process)".into())
}

/// Stops a Steam Link VR session by sending SIGTERM to the vrlink process.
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
fn setting_keys_are_plain_and_values_are_escaped() {
    assert_eq!(js_str("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    assert!(set("bad key", "1", "b").is_err());
    assert!(set("enable_overlay", "1", "x").is_err());
    assert!(set("", "1", "b").is_err());
}
#[test]
fn selection() {
    assert!(request(42, true).contains("StreamGame(42,pc.clientid,q.option)"));
    assert!(request(42, true).contains("choose(list, true)"));
    assert!(!LIST.contains("StreamGame"));
    assert_eq!(start(0, false), Err(0));
}
