//! Bridge to the `q1-led` CLI for the dashboard's LED controls: state, colour readout, effects
//! list and validated set requests.
use super::*;
use std::{collections::HashMap, fs, process::Command, sync::OnceLock};

const LED: &str = "/usr/local/sbin/q1-led";
/// The default brightness of the stock Quest 1 LED (matches `q1-led`'s STOCK_BRIGHTNESS).
const DEFAULT_BRIGHTNESS: f64 = 0.2745;
/// `q1-led set` accepts at most this many colours.
const MAX_COLORS: usize = 8;

/// Runs `q1-led <op>` under a 5 s timeout, returning stdout on success.
fn command(op: &str) -> Option<String> {
    let out = Command::new("/usr/bin/timeout")
        .args(["-k", "1", "5", LED, op])
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Parses the output of `q1-led list` into the effects array exposed to the panel, cached after
/// the first successful call.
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
            .filter(|line| !line.trim().is_empty())
            .map(parse_effect_line)
            .collect()
    })
}

/// Turns one `name   description` line into the panel's effect object.
fn parse_effect_line(line: &str) -> Value {
    let trimmed = line.trim();
    let (name, desc) = trimmed
        .split_once(char::is_whitespace)
        .unwrap_or((trimmed, ""));
    let color_count = match name {
        "twinkle" | "police" => 2,
        "gradient" | "jump" | "swap" | "breathing" => 3,
        _ => usize::from(desc.contains("(color")),
    };
    let has_source = desc.contains("source=");
    let has_speed = !matches!(
        name,
        "battery" | "off" | "static" | "battery_gauge" | "load" | "temperature"
    );
    let has_floor = matches!(
        name,
        "breathing" | "breathing_spectrum" | "blink" | "heartbeat"
    );
    json!({
        "name": name,
        "desc": desc.trim(),
        "colors": color_count,
        "source": has_source,
        "speed": has_speed,
        "floor": has_floor,
    })
}

/// Current LED configuration plus the parsed effects list, as the panel expects it.
pub fn state() -> Value {
    let Some(out) = command("get") else {
        return json!({"err":true});
    };
    let kv: HashMap<_, _> = out
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    let number = |key: &str, default: f64| {
        kv.get(key)
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(default)
    };
    let colors: Vec<&str> = kv
        .get("colors")
        .unwrap_or(&"")
        .split(',')
        .filter(|s| !s.is_empty())
        .collect();
    json!({
        "override": kv.get("override") == Some(&"1"),
        "effect": kv.get("effect").unwrap_or(&"battery"),
        "speed": number("speed", 1.0),
        "brightness": number("brightness", DEFAULT_BRIGHTNESS),
        "floor": number("floor", 0.0),
        "source": kv.get("source").unwrap_or(&"gpu"),
        "colors": colors,
        "effects": effects(),
    })
}

/// Formats the raw sysfs channel values as a display hex colour, compensating the panel's green
/// balance and applying a gamma of 2.2.
fn display([r, g, b]: [f64; 3]) -> String {
    // The green channel is scaled up to match the perceived brightness of the hardware LED.
    let rgb = [r, g * 2.5, b];
    let max = rgb.into_iter().fold(0., f64::max);
    if max <= 0. {
        return "000000".into();
    }
    rgb.into_iter()
        .map(|channel| {
            let gamma = (channel / max).powf(1. / 2.2);
            format!("{:02x}", (255. * gamma).round() as u8)
        })
        .collect()
}

/// Reads the three LED brightness values from sysfs and returns `{"color":"rrggbb"}`.
pub fn color() -> Value {
    let mut rgb = [0.; 3];
    for (i, channel) in ["red", "green", "blue"].iter().enumerate() {
        let Some(value) = fs::read_to_string(format!("/sys/class/leds/{channel}/brightness"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
        else {
            return json!({"color":"000000"});
        };
        rgb[i] = value;
    }
    json!({"color": display(rgb)})
}

/// Validates the panel's JSON body and turns it into `key=value` arguments for `q1-led set`.
fn args(body: &Value) -> Option<Vec<String>> {
    let mut args = vec![];
    for (key, value) in body.as_object()? {
        let text = match key.as_str() {
            "override" if value == true || value == 1 => "1".into(),
            "override" if value == false || value == 0 => "0".into(),
            "effect" if effects().iter().any(|e| e["name"] == *value) => value.as_str()?.to_owned(),
            "source" if value == "gpu" || value == "cpu" => value.as_str()?.to_owned(),
            "speed" => value.as_f64()?.clamp(0.05, 20.).to_string(),
            "brightness" | "floor" => value.as_f64()?.clamp(0., 1.).to_string(),
            "colors" => {
                let list = value.as_array()?;
                if !(1..=MAX_COLORS).contains(&list.len()) {
                    return None;
                }
                list.iter()
                    .map(|entry| {
                        entry
                            .as_str()
                            .filter(|s| s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                            .map(str::to_ascii_lowercase)
                    })
                    .collect::<Option<Vec<_>>>()?
                    .join(",")
            }
            _ => return None,
        };
        args.push(format!("{key}={text}"));
    }
    (!args.is_empty()).then_some(args)
}

/// Applies a validated settings body via `sudo -n q1-led set`; returns whether it succeeded.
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
        assert!(args(&bad).is_none());
    }
    assert_eq!(
        args(&json!({"colors":["123ABC"],"speed":50})).unwrap(),
        ["colors=123abc", "speed=20"]
    );
}
