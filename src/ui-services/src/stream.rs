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
return appStore.allApps.filter(a => a.app_type === 1 && a.appid > 0 && a.display_name)
    .sort((a,b) => b.rt_last_time_played - a.rt_last_time_played)
    .slice(0,4096).map(a => [a.appid, a.display_name.slice(0,128), a.rt_last_time_played || 0,
    a.minutes_playtime_forever || 0, a.minutes_playtime_last_two_weeks || 0,
    !!pick(a), !!(a.vr_supported || a.vr_only)]);
"#;

fn call(body: &str) -> Result<Value> {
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
        "downloads" => {
            r#"return [...downloadsStore.QueuedTransfers,...downloadsStore.UnqueuedTransfers].slice(0,256).map(d=>{
          const a=appStore.GetAppOverviewByAppID(d.appid);
          const state=a?.per_client_data?.[0];
          return [String(a?.display_name||'Transfer').slice(0,100),state?.status_percentage==null?'Queued':Math.round(state.status_percentage)+'%'];
        });"#
        }
        "catalog" => LIST,
        _ => return Err("unknown page".into()),
    };
    let value = call(query)?;
    if !value.is_array() {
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

fn request(id: u32) -> String {
    format!(
        r#"
    const a=appStore.GetAppOverviewByAppID({id});
    if (!a || a.appid !== {id} || a.app_type !== 1) return false;
    const pc=pick(a);
    if (!pc) return false;
    if (pc.streaming_to_local_client) return true;
    const r = await SteamClient.Apps.StreamGame({id},pc.clientid,-1);
    return r !== false;
    "#
    )
}

pub fn start(id: u32) -> Result<()> {
    if id == 0 || call(&request(id))? != true {
        return Err("PC game unavailable".into());
    }
    Ok(())
}

pub fn desktop() -> Result<()> {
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

pub fn stop() -> Result<()> {
    let body = r#"
    if (SteamClient?.RemotePlay?.StopRemoteClientStream) {
        await SteamClient.RemotePlay.StopRemoteClientStream();
    }
    if (SteamClient?.RemotePlay?.StopStreamingSession) {
        await SteamClient.RemotePlay.StopStreamingSession();
    }
    return true;
    "#;
    let _ = call(body);
    // Also terminate streaming_client directly by PID if Steam's JS call left it running.
    if let Ok(entries) = std::fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(pid) = name.to_str() else { continue };
            if !pid.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let comm = std::fs::read_to_string(entry.path().join("comm")).unwrap_or_default();
            if comm.trim() == "streaming_client" {
                let _ = std::process::Command::new("/usr/bin/kill")
                    .args(["-TERM", pid])
                    .status();
            }
        }
    }
    Ok(())
}

#[test]
fn selection() {
    assert!(request(42).contains("StreamGame(42,pc.clientid,-1)"));
    assert!(!LIST.contains("StreamGame"));
    assert!(start(0).is_err());
}
