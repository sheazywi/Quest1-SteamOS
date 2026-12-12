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

pub fn catalog() -> Result<()> {
    let value = call(LIST)?;
    if !value.is_array() {
        return Err("library unavailable".into());
    }
    io::stdout()
        .lock()
        .write_all(&serde_json::to_vec(&value)?)?;
    Ok(())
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
