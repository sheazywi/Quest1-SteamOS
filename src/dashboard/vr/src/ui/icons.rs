//! Resolve the installed client's named vector icons once, off the draw thread.
//! No JS execution, bundle-sized allocation, disk cache or bundled Steam artwork.
//! If a client update changes the format, each missing glyph falls back independently.
use super::pen::{Icon, Op};
use std::{
    collections::HashMap,
    fs::File,
    io::{BufRead, BufReader, Read},
    sync::OnceLock,
};
use svgtypes::{SimplePathSegment as Segment, SimplifyingPathParser};

pub(super) struct Glyph {
    pub size: (f64, f64),
    pub paths: Vec<(bool, Vec<Op>)>,
}

use Icon::*;
const NAMES: &[(Icon, &str)] = &[
    (Home, "Home"),
    (Library, "Library"),
    (Store, "Store"),
    (Friends, "Friends"),
    (Media, "MediaGallery"),
    (Downloads, "Download"),
    (Settings, "Settings"),
    (Screen, "Display"),
    (Power, "Power"),
    (Headset, "VR"),
    (Back, "Arrow"),
    (Search, "Search"),
    (Prev, "Chevron"),
    (Next, "Chevron"),
    (Down, "KaratDown"),
    (Menu, "Filter"),
    (Filter, "Filter"),
    (Sound, "Volume"),
    (Steam, "SteamLogo"),
    (Bell, "Notifications"),
    (Wifi, "WiFi"),
    (Close, "Close"),
    (Plus, "Add"),
    (Minus, "Minus"),
    (Refresh, "Refresh"),
    (Sort, "SortByGeneric"),
    (Play, "Play"),
    (Bluetooth, "Bluetooth"),
    (Chart, "BarGraph"),
    (News, "SteamNews"),
    (Sun, "Brightness"),
    (Pointer, "Mouse"),
    (Help, "Help"),
    (Globe, "Globe"),
    (Card, "Wallet"),
    (Hidden, "FeatureHidden"),
    (Pencil, "Edit"),
    (Leave, "Exit"),
    (Pad, "GenericStoreGamepad"),
    (Cart, "ShoppingCart"),
    (Keyboard, "Keyboard"),
    (Share, "Popout"),
    (Project, "Display"),
    (Dots, "Dots"),
    (Person, "Profile"),
    (Recenter, "Recenter"),
    (LeftHand, "VRControllerSide"),
    (RightHand, "VRControllerSide"),
    (Cloud, "CloudDownload"),
    (Mic, "Microphone"),
    (Rss, "RSS"),
    (Drive, "HardDrive"),
    (Access, "Accessibility"),
    (Alert, "Caution"),
    (Overlay, "OverlayRestore"),
    (Family, "FamilySharing"),
    (Remote, "RemotePlay"),
    (Rec, "RecordingsScreenshots"),
    (Bolt, "Lightning"),
];
static ICONS: OnceLock<HashMap<Icon, Glyph>> = OnceLock::new();

/// Parses the client's exported glyphs once and caches them for the process.
pub(super) fn load() {
    ICONS.get_or_init(|| {
        let steam = crate::library::root();
        let mut icons = File::open(steam.join("steamui/sp.js"))
            .ok()
            .map(|file| read(BufReader::with_capacity(32 * 1024, file.take(32 << 20))))
            .unwrap_or_default();
        // SteamVR supplies the taskbar artwork as loose monochrome SVGs.
        let paths = [
            std::path::PathBuf::from("/opt/steamvr"),
            steam.join("steamapps/common/SteamVR"),
        ];
        if let Some(dir) = paths
            .iter()
            .map(|p| p.join("resources/webinterface/dashboard/images/icons"))
            .find(|p| p.is_dir())
        {
            for (icon, name) in [(Menu, "menu_b"), (Sound, "volume")] {
                let mut text = String::new();
                if let Ok(file) = File::open(dir.join(format!("svr_{name}.svg")))
                    && file.take(32 * 1024).read_to_string(&mut text).is_ok()
                    && let Some(glyph) = svg(&text)
                {
                    icons.insert(icon, glyph);
                }
            }
        }
        eprintln!("Orbit: {}/{} Steam icons ready", icons.len(), NAMES.len());
        icons
    });
}

pub(super) fn get(icon: Icon) -> Option<&'static Glyph> {
    ICONS.get()?.get(&icon)
}

// Webpack's export list maps stable names to build-specific local identifiers.
// Only hold the matching function, never the whole section or even a complete JS line.
fn read(mut input: impl BufRead) -> HashMap<Icon, Glyph> {
    let mut wanted: HashMap<String, Vec<Icon>> = HashMap::new();
    let mut out = HashMap::new();
    let mut chunk = Vec::with_capacity(4096);
    let mut current: Option<Vec<Icon>> = None;
    let mut in_exports = false;
    let mut body = String::new();
    let mut remaining: usize = 2 << 20;
    loop {
        chunk.clear();
        let Ok(n) = input.by_ref().take(32 * 1024).read_until(b'}', &mut chunk) else {
            break;
        };
        if n == 0 {
            break;
        }
        let Ok(text) = std::str::from_utf8(&chunk) else {
            continue;
        };
        if !in_exports {
            let Some(start) = text.find("ABXYButton:()=>") else {
                continue;
            };
            in_exports = true;
            for item in text[start..].trim_end_matches('}').split(',') {
                let Some((name, id)) = item.split_once(":()=>") else {
                    continue;
                };
                for &(icon, _) in NAMES.iter().filter(|(_, key)| *key == name) {
                    wanted.entry(id.to_owned()).or_default().push(icon);
                }
            }
            continue;
        }
        remaining = remaining.saturating_sub(n);
        if remaining == 0 {
            break;
        }
        if let Some(id) = text
            .strip_prefix("function ")
            .and_then(|line| line.split_once('('))
            .map(|pair| pair.0)
        {
            if let Some(icons) = current.take() {
                for icon in icons {
                    if let Some(glyph) = parse(icon, &body) {
                        out.insert(icon, glyph);
                    }
                }
            }
            // Minified identifiers are local to one module. A later module
            // may use the same identifier for something entirely different.
            if wanted.is_empty() || text.starts_with("function webpack") {
                break;
            }
            current = wanted.remove(id);
            body.clear();
        }
        if current.is_some() && body.len() + n <= 16 * 1024 {
            body.push_str(text);
        }
    }
    out
}

/// The value after `key` up to the next double quote.
fn attr<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.split_once(key)?.1.split_once('"').map(|pair| pair.0)
}

/// One glyph from the webpack bundle's minified function body.
fn parse(icon: Icon, body: &str) -> Option<Glyph> {
    let body = match icon {
        Back => body.split_once(r#"case"left""#)?.1.split("case").next()?,
        LeftHand => body.split_once(":(0,")?.0,
        RightHand => body.split_once(":(0,")?.1,
        _ => body,
    };
    let size = bounds(attr(body, "viewBox:\"")?)?;
    let mut paths = Vec::new();
    for path_part in body.split("\"path\",{").skip(1).take(16) {
        let path_part = path_part.split('}').next()?;
        let Some(path) = attr(path_part, "d:\"") else {
            continue;
        };
        if !path.starts_with(['M', 'm']) {
            continue;
        }
        paths.push((path_part.contains("fillRule:\"evenodd\""), ops(path)?));
    }
    (!paths.is_empty()).then_some(Glyph { size, paths })
}

/// One glyph from a loose monochrome SVG file.
fn svg(text: &str) -> Option<Glyph> {
    if text.contains("transform=") {
        return None;
    }
    let size = bounds(attr(text, "viewBox=\"")?)?;
    let mut paths = Vec::new();
    for path_part in text.split("<path").skip(1).take(16) {
        let node = path_part.split('>').next()?;
        let path = attr(node, " d=\"")?;
        paths.push((node.contains("fill-rule=\"evenodd\""), ops(path)?));
    }
    (!paths.is_empty()).then_some(Glyph { size, paths })
}

/// A viewBox string: must start at the origin and fit in 1..=4096 in both dimensions.
fn bounds(view_box: &str) -> Option<(f64, f64)> {
    let view: Vec<f64> = view_box
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [0., 0., width, height] = *view.as_slice() else {
        return None;
    };
    if !(1.0..=4096.).contains(&width) || !(1.0..=4096.).contains(&height) {
        return None;
    }
    Some((width, height))
}

/// Parses an SVG path's data into at most 1024 `Op`s; quadratic curves are not supported.
fn ops(path: &str) -> Option<Vec<Op>> {
    let mut ops = Vec::new();
    for item in SimplifyingPathParser::from(path).take(1025) {
        let op = match item.ok()? {
            Segment::MoveTo { x, y } => Op::M(x, y),
            Segment::LineTo { x, y } => Op::L(x, y),
            Segment::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => Op::B(x1, y1, x2, y2, x, y),
            Segment::ClosePath => Op::Z,
            Segment::Quadratic { .. } => return None,
        };
        ops.push(op);
    }
    if ops.is_empty() || ops.len() > 1024 {
        return None;
    }
    Some(ops)
}

#[test]
fn named_icons_are_bounded_and_independent() {
    // Synthetic data only. A bad path cannot discard another glyph or poison Cairo.
    let data = br#"ABXYButton:()=>a,Home:()=>u,Library:()=>v,Power:()=>t}
function u(){viewBox:"0 0 24 24","path",{d:"M1 1h2v3z"}}
function v(){viewBox:"0 0 0 24","path",{d:"M0 0z"}}
function t(){viewBox:"0 0 10 10","path",{d:"M1 1bad"}}
function end(){}
function u(){viewBox:"0 0 24 24","path",{d:"M3 4z"}}
function finish(){}"#;
    let data: Vec<_> = data.iter().copied().filter(|b| *b != b'\n').collect();
    let icons = read(&data[..]);
    assert_eq!(icons.len(), 1);
    assert_eq!(icons[&Home].paths[0].1.len(), 4);
}
