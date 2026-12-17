//! SteamVR's whole settings tree, for the "VR Settings" page: every section and key SteamVR knows (its defaults file,
//! read on the headset at run time, never copied into this repository) with the keys the user file added. The
//! page shows SteamVR's own sections, and with "Valve internals" on, the drivers' and the ones Valve keeps for itself.
//! Values are read and written live through IVRSettings (options.rs); a key here only says its name, type and default.
//! 2026-12-15: written after the headset's SteamVR 2.19.3 files (22 sections in the defaults, `steamvr` the largest).
use crate::options::Type;
use serde_json::Value;
use std::{fs, path::PathBuf};

const DEFAULTS: &str = "/opt/steamvr/resources/settings/default.vrsettings";

pub struct Key {
    pub name: String,
    /// None for a text: shown, not changed
    pub kind: Option<Type>,
    pub default: Option<f32>,
    pub text: String,
}
pub struct Section {
    pub name: String,
    pub keys: Vec<Key>,
    /// the drivers' and Valve's own: shown only with "Valve internals"
    pub internal: bool,
}

/// What SteamOS owns: `device/holo-frame-mode.sh` writes the dashboard's keys at every SteamVR start, and the render
/// resolution, the motion smoothing and the last pass of vrcompositor are never changed from here (AGENTS.md section 2:
/// they broke the picture or froze the headset). Shown, held.
pub fn held(section: &str, key: &str) -> bool {
    section == "dashboard"
        || (section == "steamvr"
            && matches!(
                key,
                "motionSmoothing"
                    | "supersampleScale"
                    | "supersampleManualOverride"
                    | "renderTargetMultiplier"
                    | "renderSystemLayerInDistortPass"
            ))
}

fn user_file() -> PathBuf {
    let home = std::env::var_os("HOME").map_or_else(|| "/home/steamos".into(), PathBuf::from);
    home.join(".local/share/Steam/config/steamvr.vrsettings")
}
fn read(path: &std::path::Path) -> Value {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null)
}
fn key(name: &str, v: &Value) -> Option<Key> {
    let (kind, number, text) = match v {
        Value::Bool(b) => (Some(Type::Bool), Some(*b as u8 as f32), String::new()),
        Value::Number(n) if n.is_i64() || n.is_u64() => {
            (Some(Type::Int), n.as_f64().map(|f| f as f32), String::new())
        }
        Value::Number(n) => (
            Some(Type::Float),
            n.as_f64().map(|f| f as f32),
            String::new(),
        ),
        Value::String(s) => (None, None, s.clone()),
        _ => return None,
    };
    Some(Key {
        name: name.into(),
        kind,
        default: number,
        text,
    })
}

pub fn parse(defaults: &Value, user: &Value) -> Vec<Section> {
    let known: Vec<&str> = defaults
        .as_object()
        .map_or(vec![], |o| o.keys().map(String::as_str).collect());
    let mut sections: Vec<Section> = vec![];
    for (name, body) in defaults.as_object().into_iter().flatten() {
        if matches!(name.as_str(), "version" | "jsonid") {
            continue;
        }
        let keys = body
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| key(k, v))
            .collect();
        let internal = name.starts_with("driver_")
            || matches!(name.as_str(), "modelskins" | "XRStationaryReferenceCache");
        sections.push(Section {
            name: name.clone(),
            keys,
            internal,
        });
    }
    // what the user file added: a key of a known section, or a whole section SteamVR wrote on its own
    for (name, body) in user.as_object().into_iter().flatten() {
        if matches!(name.as_str(), "version" | "jsonid") {
            continue;
        }
        let at = match sections.iter().position(|s| &s.name == name) {
            Some(at) => at,
            None => {
                sections.push(Section {
                    name: name.clone(),
                    keys: vec![],
                    internal: !known.contains(&name.as_str()),
                });
                sections.len() - 1
            }
        };
        for (k, v) in body.as_object().into_iter().flatten() {
            let Some(mut new) = key(k, v) else { continue };
            match sections[at].keys.iter_mut().find(|e| e.name == *k) {
                // the default stays; a text shows what the user has
                Some(old) => old.text = new.text,
                None => {
                    new.default = None;
                    sections[at].keys.push(new)
                }
            }
        }
    }
    for s in &mut sections {
        s.keys.sort_by_key(|k| k.name.to_lowercase());
    }
    sections.sort_by_key(|s| (s.internal, s.name != "steamvr", s.name.to_lowercase()));
    sections
}
pub fn load() -> Vec<Section> {
    parse(&read(std::path::Path::new(DEFAULTS)), &read(&user_file()))
}

/// A number as the page shows it: whole, or up to three decimals.
pub fn show(kind: Type, v: f32) -> String {
    match kind {
        Type::Bool => if v > 0.5 { "On" } else { "Off" }.into(),
        Type::Int => format!("{}", v.round() as i64),
        Type::Float => {
            let t = format!("{v:.3}");
            t.trim_end_matches('0').trim_end_matches('.').into()
        }
    }
}
/// The next value of a number one step up or down: 1 for a whole number, a tenth of the default (at least 0.01) for a
/// decimal one.
pub fn step(kind: Type, default: Option<f32>, v: f32, dir: i8) -> f32 {
    let d = f32::from(dir);
    match kind {
        Type::Bool => (v < 0.5) as u8 as f32,
        Type::Int => v.round() + d,
        Type::Float => {
            let s = default.map_or(0.05, |x| (x.abs() / 10.).max(0.01));
            ((v + d * s) * 1000.).round() / 1000.
        }
    }
}

#[test]
fn the_tree_merges_the_defaults_and_the_user_file() {
    let defaults: Value = serde_json::json!({
        "steamvr": {"b": true, "n": 3, "f": 0.5, "s": "x", "list": [1]},
        "driver_oculus": {"k": 1}, "version": {"v": 1}
    });
    let user: Value =
        serde_json::json!({"steamvr": {"n": 4, "extra": 2.5, "s": "y"}, "mine": {"a": false}});
    let s = parse(&defaults, &user);
    let names: Vec<_> = s.iter().map(|s| (s.name.as_str(), s.internal)).collect();
    assert_eq!(
        names,
        [("steamvr", false), ("driver_oculus", true), ("mine", true)]
    );
    let keys: Vec<_> = s[0].keys.iter().map(|k| k.name.as_str()).collect();
    assert_eq!(keys, ["b", "extra", "f", "n", "s"]);
    assert_eq!(s[0].keys[3].default, Some(3.0));
    assert_eq!(s[0].keys[4].text, "y");
    assert_eq!(s[0].keys[1].default, None);
    assert!(
        held("dashboard", "x")
            && held("steamvr", "motionSmoothing")
            && !held("steamvr", "nightmode")
    );
    assert_eq!(show(Type::Float, 0.25), "0.25");
    assert_eq!(step(Type::Int, Some(3.), 3., 1), 4.);
    assert_eq!(step(Type::Float, Some(1.), 1., -1), 0.9);
}
