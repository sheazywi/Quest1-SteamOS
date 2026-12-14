//! Steam Remote Play's client settings (Steam's Settings > Remote Play), for the dashboard's settings page:
//!   q1-ui quality                 prints {"quality":3,"height":0,...}
//!   q1-ui quality <name> <value>  changes one, leaves the others as they are
//! Steam keeps them in one CStreamingClientConfig message and takes it back whole, so the message is edited field by
//! field here: what this file does not know stays in it. They count from the next stream on.
use super::{Result, Value};

/// name, field number, allowed values. Height and frame rate are two fields each, written together.
const FIELDS: [(&str, u32, &[i64]); 6] = [
    ("quality", 1, &[1, 2, 3]), // fast, balanced, beautiful
    ("height", 3, &[0, 720, 1080, 1440, 2160]), // 0: automatic, 1280x720 on this headset
    ("rate", 4, &[0, 3000, 6000, 7200, 9000, 12000]), // in 1/100 Hz
    ("bitrate", 6, &[-1, 5000, 10000, 20000, 30000, 50000, 75000, 100000, 0]), // kbit/s; -1 automatic, 0 no limit
    ("stats", 8, &[0, 1]), // the stream's own performance overlay
    ("microphone", 15, &[0, 1]),
];

const MESSAGE: &str = r#"
const state = await new Promise((done, fail) => {
    const h = SteamClient.RemotePlay.RegisterForSettingsChanges(s => { setTimeout(() => h?.unregister?.(), 0); done(s); });
    setTimeout(() => fail('no Remote Play settings'), 3000);
});
// the message as [field, wire type, bytes] with the varints read
const split = bytes => {
    const out = []; let at = 0;
    const varint = () => { let v = 0n, s = 0n, b; do { b = bytes[at++]; v |= BigInt(b & 127) << s; s += 7n; } while (b & 128); return v; };
    while (at < bytes.length) {
        const from = at, tag = Number(varint()), wire = tag & 7; let value;
        if (wire === 0) value = Number(BigInt.asIntN(64, varint()));
        else if (wire === 1) at += 8;
        else if (wire === 2) { const n = Number(varint()); at += n; }
        else if (wire === 5) at += 4;
        else throw 'unknown Remote Play settings';
        out.push({field: tag >> 3, value, bytes: bytes.slice(from, at)});
    }
    return out;
};
const pack = (field, value) => {
    const out = []; for (let v of [BigInt(field << 3), BigInt.asUintN(64, BigInt(value))]) {
        do { let b = Number(v & 127n); v >>= 7n; out.push(v ? b | 128 : b); } while (v);
    }
    return {field, value, bytes: out};
};
const list = split(new Uint8Array(state.RemotePlayClientConfig));
const now = field => list.findLast(f => f.field === field)?.value ?? 0;
"#;

fn write(name: &str, value: i64) -> Option<String> {
    let (_, field, allowed) = FIELDS.iter().find(|f| f.0 == name)?;
    if !allowed.contains(&value) {
        return None;
    }
    let set = match name {
        "height" => vec![(2, if value == 0 { 0 } else { value * 16 / 9 }), (3, value)],
        "rate" => vec![(4, value), (5, if value == 0 { 0 } else { 100 })],
        _ => vec![(*field, value)],
    };
    let set: Vec<String> = set.iter().map(|(f, v)| format!("[{f},{v}]")).collect();
    Some(format!(
        "{MESSAGE}
        const set = [{}];
        const next = list.filter(f => !set.some(s => s[0] === f.field)).concat(set.map(s => pack(...s)));
        const id = state.unStreamingSessionID;
        if (!state.bRemotePlayClientConfigEnabled) SteamClient.RemotePlay.SetStreamingClientConfigEnabled(true, id);
        SteamClient.RemotePlay.SetStreamingClientConfig(btoa(String.fromCharCode(...next.flatMap(f => [...f.bytes]))), id);
        return true;",
        set.join(",")
    ))
}
fn read() -> String {
    let all: Vec<String> = FIELDS.iter().map(|(name, field, _)| format!("{name}:now({field})")).collect();
    format!("{MESSAGE} return {{{}}};", all.join(","))
}

pub fn run(name: Option<String>, value: Option<String>) -> Result<()> {
    let Some(name) = name else {
        let all: Value = super::stream::call(&read())?;
        println!("{all}");
        return Ok(());
    };
    let value = value.ok_or("missing value")?.parse()?;
    super::stream::call(&write(&name, value).ok_or("no such setting")?)?;
    Ok(())
}

#[test]
fn only_known_values_are_written() {
    assert!(write("height", 1440).unwrap().contains("[[2,2560],[3,1440]]"));
    assert!(write("rate", 7200).unwrap().contains("[[4,7200],[5,100]]"));
    assert!(write("bitrate", -1).unwrap().contains("[[6,-1]]"));
    assert!(write("height", 1).is_none());
    assert!(write("other", 1).is_none());
}
