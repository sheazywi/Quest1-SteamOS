use super::*;
use std::{collections::HashMap, fs, process::Command, sync::OnceLock};
const LED: &str = "/usr/local/sbin/q1-led";
fn command(op: &str) -> Option<String> {
    let out = Command::new("/usr/bin/timeout")
        .args(["-k", "1", "5", LED, op])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}
fn effects() -> &'static [Value] {
    static CACHE: OnceLock<Vec<Value>> = OnceLock::new();
    if let Some(list) = CACHE.get() {
        return list;
    }
    let Some(out) = command("list") else {
        return &[];
    };
    CACHE.get_or_init(|| {
        out.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|line| {
                let (n, d) = line
                    .trim()
                    .split_once(char::is_whitespace)
                    .unwrap_or((line.trim(), ""));
                let colors = match n {
                    "twinkle" | "police" => 2,
                    "gradient" | "jump" | "swap" | "breathing" => 3,
                    _ => usize::from(d.contains("(color")),
                };
                json!({"name":n,"desc":d.trim(),"colors":colors,"source":d.contains("source="),
 "speed":!matches!(n,"battery"|"off"|"static"|"battery_gauge"|"load"|"temperature"),
 "floor":matches!(n,"breathing"|"breathing_spectrum"|"blink"|"heartbeat")})
            })
            .collect()
    })
}
pub fn state() -> Value {
    let Some(out) = command("get") else {
        return json!({"err":true});
    };
    let kv: HashMap<_, _> = out.lines().filter_map(|l| l.split_once('=')).collect();
    let number = |k: &str, default: f64| {
        kv.get(k)
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(default)
    };
    json!({"override":kv.get("override")==Some(&"1"),"effect":kv.get("effect").unwrap_or(&"battery"),"speed":number("speed",1.0),"brightness":number("brightness",0.2745),"floor":number("floor",0.0),"source":kv.get("source").unwrap_or(&"gpu"),"colors":kv.get("colors").unwrap_or(&"").split(',').filter(|s|!s.is_empty()).collect::<Vec<_>>(),"effects":effects()})
}
fn display([r, g, b]: [f64; 3]) -> String {
    let rgb = [r, g * 2.5, b];
    let max = rgb.into_iter().fold(0., f64::max);
    if max <= 0. {
        return "000000".into();
    }
    rgb.into_iter()
        .map(|v| format!("{:02x}", (255. * (v / max).powf(1. / 2.2)).round() as u8))
        .collect()
}
pub fn color() -> Value {
    let mut rgb = [0.; 3];
    for (i, c) in ["red", "green", "blue"].iter().enumerate() {
        let Some(n) = fs::read_to_string(format!("/sys/class/leds/{c}/brightness"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
        else {
            return json!({"color":"000000"});
        };
        rgb[i] = n;
    }
    json!({"color":display(rgb)})
}
fn args(body: &Value) -> Option<Vec<String>> {
    let mut args = vec![];
    for (k, v) in body.as_object()? {
        let text = match k.as_str() {
            "override" if v == true || v == 1 => "1".into(),
            "override" if v == false || v == 0 => "0".into(),
            "effect" if effects().iter().any(|e| e["name"] == *v) => v.as_str()?.to_owned(),
            "source" if v == "gpu" || v == "cpu" => v.as_str()?.to_owned(),
            "speed" => v.as_f64()?.clamp(0.05, 20.).to_string(),
            "brightness" | "floor" => v.as_f64()?.clamp(0., 1.).to_string(),
            "colors" => {
                let list = v.as_array()?;
                if !(1..=8).contains(&list.len()) {
                    return None;
                }
                list.iter()
                    .map(|v| {
                        v.as_str()
                            .filter(|s| s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                            .map(str::to_ascii_lowercase)
                    })
                    .collect::<Option<Vec<_>>>()?
                    .join(",")
            }
            _ => return None,
        };
        args.push(format!("{k}={text}"));
    }
    (!args.is_empty()).then_some(args)
}
pub fn set(body: &Value) -> bool {
    args(body).is_some_and(|args| {
        Command::new("/usr/bin/timeout")
            .args(["-k", "1", "5", "sudo", "-n", LED, "set"])
            .args(args)
            .output()
            .is_ok_and(|r| r.status.success())
    })
}
#[test]
fn validation() {
    assert_eq!(display([70., 19., 0.]), "ffd600");
    for bad in [
        json!({}),
        json!({"colors":["abc"]}),
        json!({"source":"other"}),
        json!({"brightness":true}),
        json!({"floor":1,"other":0}),
    ] {
        assert!(args(&bad).is_none())
    }
    assert_eq!(
        args(&json!({"colors":["123ABC"],"speed":50})).unwrap(),
        ["colors=123abc", "speed=20"]
    );
}
