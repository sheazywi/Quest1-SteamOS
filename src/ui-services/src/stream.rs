use super::{targets, Page, Result, Value};
use std::io::{self, Write};

const SELECT: &str = r#"
const hosts = a => (a?.remote_per_client_data ?? []).filter(d => d.installed &&
    typeof d.clientid === 'string' && /^[1-9][0-9]{0,19}$/.test(d.clientid));
const active = hosts(appStore.GetAppOverviewByAppID(250820)).filter(d => d.streaming_to_local_client);
const pick = a => {
    const list = hosts(a);
    if (active.length === 1) return list.find(d => d.clientid === active[0].clientid);
    return list.length === 1 ? list[0] : undefined;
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
    if (!pc || pc.streaming_to_local_client) return false;
    return (await SteamClient.Apps.StreamGame({id},pc.clientid,-1)) !== false;
    "#
    )
}

pub fn start(id: u32) -> Result<()> {
    if id == 0 || call(&request(id))? != true {
        return Err("PC game unavailable".into());
    }
    Ok(())
}

#[test]
fn selection() {
    assert!(request(42).contains("StreamGame(42,pc.clientid,-1)"));
    assert!(!LIST.contains("StreamGame"));
    assert!(start(0).is_err());
}
