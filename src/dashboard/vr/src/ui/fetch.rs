//! What the pages list: the store, friends, downloads, Wi-Fi and Bluetooth, read on a thread of their own.
use super::{Row, View};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    process::Command as Process,
};

/// Runs `cmd` through `timeout`, with an 8 second limit.
fn output(cmd: &str, args: &[&str]) -> Option<Vec<u8>> {
    output_in("8", cmd, args)
}
/// Runs `cmd` under `timeout` with a clean locale and no preload; returns stdout only on success and under 2 MB.
pub(super) fn output_in(seconds: &str, cmd: &str, args: &[&str]) -> Option<Vec<u8>> {
    let output = Process::new("/usr/bin/timeout")
        .env_remove("LD_PRELOAD")
        .env_remove("LD_LIBRARY_PATH")
        .env("LC_ALL", "C")
        .args(["-k", "1", seconds, cmd])
        .args(args)
        .output()
        .ok()?;
    (output.status.success() && output.stdout.len() < 2_000_000).then_some(output.stdout)
}

/// A Steam avatar hash is 40 hex digits and not all zeros.
fn valid_avatar_hash(hash: &str) -> bool {
    hash.len() == 40
        && hash.bytes().all(|b| b.is_ascii_hexdigit())
        && hash.bytes().any(|b| b != b'0')
}

/// `~/.cache/<name>`, or `/tmp/<name>` when HOME is unset.
fn cache_dir(name: &str) -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .map(|home| home.join(".cache"))
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join(name)
}

/// Downloads what is not in the cache yet, 8 at a time, and forgets the files the list no longer names.
fn pictures(dir: &Path, list: &[(String, String)]) {
    if list.is_empty() || std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let names: HashSet<&str> = list.iter().map(|entry| entry.1.as_str()).collect();
    let entries: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    if entries.len() > 200 {
        for entry in entries {
            if entry
                .file_name()
                .to_str()
                .is_none_or(|name| !names.contains(name))
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let mut seen = HashSet::new();
    let missing: Vec<_> = list
        .iter()
        .filter(|(_, name)| seen.insert(name.as_str()) && !dir.join(name).is_file())
        .take(64)
        .collect();
    if missing.is_empty() {
        return;
    }
    let mut args: Vec<String> = [
        "-k",
        "1",
        "12",
        "/usr/bin/curl",
        "-qfsS",
        "-Z",
        "--parallel-max",
        "8",
        "--max-time",
        "10",
        "--max-filesize",
        "400000",
    ]
    .map(String::from)
    .to_vec();
    for (url, name) in &missing {
        args.push(url.clone());
        args.push("-o".into());
        args.push(
            dir.join(format!("{name}.part"))
                .to_string_lossy()
                .into_owned(),
        );
    }
    let _ = Process::new("/usr/bin/timeout")
        .env_remove("LD_PRELOAD")
        .env_remove("LD_LIBRARY_PATH")
        .env("LC_ALL", "C")
        .args(&args)
        .status();
    for (_, name) in missing {
        let part = dir.join(format!("{name}.part"));
        if part.metadata().is_ok_and(|m| m.len() > 0) {
            let _ = std::fs::rename(&part, dir.join(name));
        } else {
            let _ = std::fs::remove_file(&part);
        }
    }
}
fn cached(dir: &Path, name: &str) -> String {
    let path = dir.join(name);
    if path.is_file() {
        path.to_string_lossy().into_owned()
    } else {
        String::new()
    }
}

/// Only Steam's own picture servers, and nothing curl could read as another argument or URL pattern.
fn store_picture(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(host, _)| host.ends_with(".steamstatic.com"))
        && url
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/:.-_?=&%".contains(&b))
}
/// The item's final price as displayed, if the JSON has one.
fn price(item: &serde_json::Value) -> Option<String> {
    money(item, "final_price")
}
/// The item's original price when it is not free (the struck-out price on a sale).
fn was(item: &serde_json::Value) -> Option<String> {
    money(item, "original_price").filter(|price| price != "Free")
}
/// Formats a cent amount in `item[key]` with its currency symbol; zero is "Free".
fn money(item: &serde_json::Value, key: &str) -> Option<String> {
    let cents = item[key].as_u64()?;
    if cents == 0 {
        return Some("Free".into());
    }
    let amount = format!("{}.{:02}", cents / 100, cents % 100);
    Some(match item["currency"].as_str()? {
        "USD" | "CAD" | "AUD" | "NZD" => format!("${amount}"),
        "EUR" => format!("{amount} €"),
        "GBP" => format!("£{amount}"),
        code => format!("{amount} {code}"),
    })
}

/// Splits one `nmcli -t -f ACTIVE,SIGNAL,SECURITY,SSID` line into its four fields.
/// Only the first three colons separate fields; `\:` and `\\` are escaped.
fn split_nmcli_line(line: &str) -> Option<(bool, u32, String, String)> {
    let mut fields = Vec::with_capacity(4);
    let mut field = String::new();
    let mut chars = line.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(next) = chars.next() {
                field.push(next);
            }
        } else if ch == ':' && fields.len() < 3 {
            fields.push(std::mem::take(&mut field));
        } else {
            field.push(ch);
        }
    }
    fields.push(field);
    if fields.len() != 4 || fields[3].is_empty() {
        return None;
    }
    let connected = fields[0] == "yes";
    let signal = fields[1].parse::<u32>().unwrap_or(0);
    let security = if fields[2].is_empty() {
        "Open".to_owned()
    } else {
        fields[2].clone()
    };
    Some((connected, signal, security, fields[3].clone()))
}

/// The networks the headset knows: id and name.
fn known_wifi() -> Vec<(String, String)> {
    let list = output(
        "/usr/bin/nmcli",
        &["-t", "-f", "UUID,TYPE", "connection", "show"],
    )
    .unwrap_or_default();
    let list = String::from_utf8_lossy(&list).into_owned();
    list.lines()
        .filter_map(|l| l.strip_suffix(":802-11-wireless"))
        .take(64)
        .filter_map(|id| {
            let name = output(
                "/usr/bin/nmcli",
                &[
                    "-e",
                    "no",
                    "-g",
                    "802-11-wireless.ssid",
                    "connection",
                    "show",
                    id,
                ],
            )?;
            Some((
                id.to_owned(),
                String::from_utf8_lossy(&name)
                    .trim_end_matches('\n')
                    .to_owned(),
            ))
        })
        .collect()
}
/// Devices a search found; those that give no name are not worth a line (it is their address again).
fn found(text: &str) -> Vec<Row> {
    text.lines()
        .filter_map(|line| line.strip_prefix("Device ")?.split_once(' '))
        .filter(|(mac, name)| !name.trim().is_empty() && name.replace('-', ":") != *mac)
        .map(|(mac, name)| Row {
            title: name.into(),
            detail: "New".into(),
            key: mac.into(),
            ..Default::default()
        })
        .collect()
}
/// q1-ui downloads. A row's key is its state: active, queued, stopped, later, paused, done; `time` is its percentage.
fn downloads(v: &serde_json::Value) -> Vec<Row> {
    let paused = v["paused"] == true;
    let (speed, left) = (
        v["speed"].as_f64().unwrap_or(0.),
        v["left"].as_f64().unwrap_or(-1.),
    );
    let rows = v["rows"].as_array().map(Vec::as_slice).unwrap_or_default();
    rows.iter()
        .filter_map(|entry| {
            let (app, title) = (entry[0].as_u64()? as u32, entry[1].as_str()?.to_owned());
            let done = entry[2].as_f64().unwrap_or(0.).clamp(0., 100.) as u64;
            let key = match entry[3].as_str()? {
                state if paused && state != "done" => "paused",
                state => state,
            };
            let mut detail = match key {
                "active" if speed > 0. => format!("{done}%  ·  {:.1} MB/s", speed / 1e6),
                "active" => format!("{done}%"),
                "paused" => format!("{done}%  ·  Paused"),
                "queued" => "Waiting for its turn".into(),
                "done" => "Done".into(),
                "later" => "Later".into(),
                _ => "Not started".into(),
            };
            if key == "active" && left > 0. {
                let minutes = (left / 60.).ceil() as u64;
                detail += &match minutes {
                    0..60 => format!("  ·  {minutes} min left"),
                    _ => format!("  ·  {} h {} min left", minutes / 60, minutes % 60),
                };
            }
            // bytes downloaded, bytes in all, when it finished: "got total completed"
            let field = |index: usize| entry[index].as_f64().unwrap_or(0.).max(0.) as u64;
            let saved = format!("{} {} {}", field(4), field(5), field(6));
            Some(Row {
                title,
                detail,
                key: key.into(),
                active: key == "active",
                app,
                time: done,
                saved,
                ..Default::default()
            })
        })
        .collect::<Vec<Row>>()
        .into_iter()
        .chain((!rows.is_empty()).then(|| Row {
            // the figures of the whole: network speed, its peak, disk speed (bytes a second), seconds left
            key: "overview".into(),
            saved: format!(
                "{} {} {} {}",
                speed.max(0.) as u64,
                v["peak"].as_f64().unwrap_or(0.).max(0.) as u64,
                v["disk"].as_f64().unwrap_or(0.).max(0.) as u64,
                left.max(0.) as u64
            ),
            ..Default::default()
        }))
        .collect()
}
/// q1-ui profile: who, then `time` the friend code, `saved` the account's name, `active` Do Not Disturb.
fn profile(v: &serde_json::Value) -> Option<Vec<Row>> {
    let text = |index: usize| v[index].as_str().unwrap_or_default().to_owned();
    let title = v[0].as_str().filter(|name| !name.is_empty())?.to_owned();
    let row = Row {
        title,
        key: text(1),
        detail: text(2),
        time: v[3].as_u64().unwrap_or(0),
        saved: text(4),
        active: v[5] == true,
        ..Default::default()
    };
    Some(vec![row])
}
/// q1-ui game and store: [key, text, more, number] rows.
fn facts(v: &serde_json::Value) -> Vec<Row> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            Some(Row {
                key: row[0].as_str()?.into(),
                title: row[1].as_str()?.into(),
                detail: row[2].as_str().unwrap_or_default().into(),
                time: row[3].as_u64().unwrap_or(0),
                ..Default::default()
            })
        })
        .collect()
}
/// q1-ui notifications. `saved` is the kind, `active` is unread, `key` a friend's avatar.
fn notices(v: &serde_json::Value) -> Vec<Row> {
    let rows = v.as_array().map(Vec::as_slice).unwrap_or_default();
    rows.iter()
        .filter_map(|row| {
            Some(Row {
                saved: row[0].as_str()?.into(),
                title: row[1].as_str()?.into(),
                detail: row[2].as_str()?.into(),
                app: row[3].as_u64().unwrap_or(0) as u32,
                time: row[4].as_u64().unwrap_or(0),
                active: row[5] == true,
                key: row[6].as_str().unwrap_or_default().into(),
            })
        })
        .collect()
}
/// A friend's face, or a game's picture: the key becomes the file.
fn with_pictures(mut rows: Vec<Row>) -> Vec<Row> {
    let face = |hash: &str| {
        (
            format!("https://avatars.steamstatic.com/{hash}_full.jpg"),
            format!("{hash}_full.jpg"),
        )
    };
    let faces: Vec<_> = rows
        .iter()
        .filter(|row| valid_avatar_hash(&row.key))
        .map(|row| face(&row.key))
        .collect();
    let games: Vec<_> = rows
        .iter()
        .filter(|row| row.app > 0)
        .map(|row| {
            let base = "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps";
            (
                format!("{base}/{}/header.jpg", row.app),
                format!("{}.jpg", row.app),
            )
        })
        .collect();
    let (friends, store) = (cache_dir("q1-avatars"), cache_dir("q1-notices"));
    pictures(&friends, &faces);
    pictures(&store, &games);
    for row in &mut rows {
        row.key = if valid_avatar_hash(&row.key) {
            cached(&friends, &format!("{}_full.jpg", row.key))
        } else {
            cached(&store, &format!("{}.jpg", row.app))
        };
    }
    rows
}

impl View {
    pub fn remote_rows(self) -> bool {
        matches!(
            self,
            Self::Store
                | Self::Connect
                | Self::Downloads
                | Self::Friends
                | Self::Profile
                | Self::Notifications
                | Self::SteamSettings(_)
                | Self::Options(crate::options::Tab::System)
                | Self::Game(_)
                | Self::StoreItem(_)
                | Self::Wifi
                | Self::Blue
        )
    }
    pub fn fetch(self, rescan: bool) -> Option<Vec<Row>> {
        match self {
            Self::Connect => {
                let data = output(
                    "/usr/bin/sudo",
                    &["-n", "/usr/local/sbin/orbit-devices", "list"],
                )?;
                let text = std::str::from_utf8(&data).ok()?;
                Some(
                    text.lines()
                        .map(|s| Row {
                            title: s.into(),
                            key: s.into(),
                            ..Default::default()
                        })
                        .collect(),
                )
            }
            Self::Store => {
                let data = output(
                    "/usr/bin/curl",
                    &[
                        "-qfsS",
                        "--max-filesize",
                        "1900000",
                        "--max-time",
                        "5",
                        "https://store.steampowered.com/api/featuredcategories",
                    ],
                )?;
                let json: serde_json::Value = serde_json::from_slice(&data).ok()?;
                let dir = cache_dir("q1-store");
                let (mut rows, mut wanted, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
                for (key, label) in [
                    ("specials", "Special"),
                    ("coming_soon", "Coming soon"),
                    ("new_releases", "New release"),
                    ("top_sellers", "Top seller"),
                ] {
                    for item in json[key]["items"].as_array().into_iter().flatten().take(20) {
                        let (Some(name), Some(id)) = (item["name"].as_str(), item["id"].as_u64())
                        else {
                            continue;
                        };
                        if !seen.insert(id) {
                            continue;
                        }
                        let file = format!("{id}.jpg");
                        if let Some(url) =
                            item["header_image"].as_str().filter(|u| store_picture(u))
                        {
                            wanted.push((url.to_owned(), file.clone()));
                        }
                        let discount = item["discount_percent"].as_u64().unwrap_or_default();
                        let price = price(item).unwrap_or_else(|| label.into());
                        rows.push(Row {
                            title: name.chars().take(100).collect(),
                            // a sale keeps the price before it too: the web store shows it struck out
                            detail: match (discount, was(item)) {
                                (0, _) => price,
                                (_, Some(was)) => format!("-{discount}%  ·  {price}  ·  {was}"),
                                _ => format!("-{discount}%  ·  {price}"),
                            },
                            key: file,
                            active: discount > 0,
                            saved: label.into(),
                            // packages and bundles (type 1, 2) have no app page: theirs is Steam's
                            app: if item["type"].as_u64().unwrap_or(0) == 0 {
                                id as u32
                            } else {
                                0
                            },
                            ..Default::default()
                        })
                    }
                }
                pictures(&dir, &wanted);
                for row in &mut rows {
                    row.key = cached(&dir, &row.key);
                }
                Some(rows)
            }
            Self::Downloads => {
                let data = output("/usr/local/bin/q1-ui", &["downloads"])?;
                Some(downloads(&serde_json::from_slice(&data).ok()?))
            }
            Self::Notifications => {
                let data = output("/usr/local/bin/q1-ui", &["notifications"])?;
                Some(with_pictures(notices(&serde_json::from_slice(&data).ok()?)))
            }
            Self::Friends => {
                let items: Vec<Vec<String>> =
                    serde_json::from_slice(&output("/usr/local/bin/q1-ui", &["friends"])?).ok()?;
                let dir = cache_dir("q1-avatars");
                let wanted: Vec<_> = items
                    .iter()
                    .filter_map(|v| v.get(2))
                    .filter(|h| valid_avatar_hash(h))
                    .map(|h| {
                        (
                            format!("https://avatars.steamstatic.com/{h}_full.jpg"),
                            format!("{h}_full.jpg"),
                        )
                    })
                    .collect();
                pictures(&dir, &wanted);
                Some(
                    items
                        .into_iter()
                        .filter_map(|mut v| {
                            if v.len() < 2 {
                                return None;
                            }
                            let saved = v.get(3).cloned().unwrap_or_default();
                            let time = v.get(4).and_then(|s| s.parse().ok()).unwrap_or_default();
                            let hash = if v.len() >= 3 {
                                v.remove(2)
                            } else {
                                String::new()
                            };
                            let detail = v.remove(1);
                            let title = v.remove(0);
                            let active = detail != "Offline";
                            let key = if valid_avatar_hash(&hash) {
                                cached(&dir, &format!("{hash}_full.jpg"))
                            } else {
                                String::new()
                            };
                            Some(Row {
                                title,
                                detail,
                                key,
                                active,
                                saved,
                                time,
                                ..Default::default()
                            })
                        })
                        .collect(),
                )
            }
            Self::Profile => {
                let data = output("/usr/local/bin/q1-ui", &["profile"])?;
                let rows = profile(&serde_json::from_slice(&data).ok()?)?;
                let hash = rows[0].key.clone();
                let dir = cache_dir("q1-avatars");
                let name = format!("{hash}_full.jpg");
                if valid_avatar_hash(&hash) {
                    pictures(
                        &dir,
                        &[(
                            format!("https://avatars.steamstatic.com/{name}"),
                            name.clone(),
                        )],
                    );
                }
                let mut rows = rows;
                rows[0].key = if valid_avatar_hash(&hash) {
                    cached(&dir, &name)
                } else {
                    String::new()
                };
                Some(rows)
            }
            Self::SteamSettings(_) | Self::Options(crate::options::Tab::System) => {
                let query = if matches!(self, Self::SteamSettings(_)) {
                    "settings"
                } else {
                    "system-info"
                };
                let data = output("/usr/local/bin/q1-ui", &[query])?;
                let list: Vec<(String, String)> = serde_json::from_slice(&data).ok()?;
                Some(
                    list.into_iter()
                        .map(|(key, detail)| Row {
                            key,
                            detail,
                            ..Default::default()
                        })
                        .collect(),
                )
            }
            Self::Game(id) => {
                let data = output_in("12", "/usr/local/bin/q1-ui", &["game", &id.to_string()])?;
                Some(facts(&serde_json::from_slice(&data).ok()?))
            }
            Self::StoreItem(id) => {
                let data = output_in("12", "/usr/local/bin/q1-ui", &["store", &id.to_string()])?;
                let mut rows = facts(&serde_json::from_slice(&data).ok()?);
                let dir = cache_dir("q1-store");
                let file = |key: &str| format!("{id}-{key}.jpg");
                let wanted: Vec<_> = rows
                    .iter()
                    .filter(|r| (r.key == "header" || r.key == "shot") && store_picture(&r.title))
                    .map(|r| (r.title.clone(), file(&r.key)))
                    .collect();
                pictures(&dir, &wanted);
                for r in rows
                    .iter_mut()
                    .filter(|r| r.key == "header" || r.key == "shot")
                {
                    r.title = cached(&dir, &file(&r.key));
                }
                Some(rows)
            }
            Self::Wifi => {
                let known = known_wifi();
                let data = output(
                    "/usr/bin/nmcli",
                    &[
                        "-t",
                        "-f",
                        "ACTIVE,SIGNAL,SECURITY,SSID",
                        "device",
                        "wifi",
                        "list",
                        "--rescan",
                        if rescan { "yes" } else { "no" },
                    ],
                )?;
                let mut entries: Vec<_> = String::from_utf8_lossy(&data)
                    .lines()
                    .filter_map(split_nmcli_line)
                    .collect();
                entries.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
                let mut seen = HashSet::new();
                entries.retain(|e| seen.insert(e.3.clone()));
                Some(
                    entries
                        .into_iter()
                        .take(48)
                        .map(|(connected, quality, mode, ssid)| Row {
                            title: ssid.clone(),
                            detail: format!("{mode}  ·  {quality}%"),
                            saved: known
                                .iter()
                                .find(|k| k.1 == ssid)
                                .map(|k| k.0.clone())
                                .unwrap_or_default(),
                            key: ssid,
                            active: connected,
                            ..Default::default()
                        })
                        .collect(),
                )
            }
            Self::Blue => {
                if rescan {
                    let _ = output_in(
                        "10",
                        "/usr/bin/bluetoothctl",
                        &["--timeout", "8", "scan", "on"],
                    );
                }
                let paired = output("/usr/bin/bluetoothctl", &["devices", "Paired"])?;
                let connected_raw =
                    output("/usr/bin/bluetoothctl", &["devices", "Connected"]).unwrap_or_default();
                let connected: HashSet<String> = String::from_utf8_lossy(&connected_raw)
                    .lines()
                    .filter_map(|s| {
                        s.strip_prefix("Device ")?
                            .split_once(' ')
                            .map(|(mac, _)| mac.to_owned())
                    })
                    .collect();
                let mut rows: Vec<Row> = String::from_utf8_lossy(&paired)
                    .lines()
                    .filter_map(|s| {
                        let (mac, name) = s.strip_prefix("Device ")?.split_once(' ')?;
                        let is_conn = connected.contains(mac);
                        Some(Row {
                            title: name.into(),
                            detail: if is_conn {
                                "Connected".into()
                            } else {
                                "Paired".into()
                            },
                            key: mac.into(),
                            active: is_conn,
                            saved: "paired".into(),
                            ..Default::default()
                        })
                    })
                    .take(64)
                    .collect();
                rows.sort_by(|a, b| b.active.cmp(&a.active));
                if rescan && let Some(all) = output("/usr/bin/bluetoothctl", &["devices"]) {
                    let near = found(&String::from_utf8_lossy(&all));
                    let new: Vec<Row> = near
                        .into_iter()
                        .filter(|n| !rows.iter().any(|r| r.key == n.key))
                        .take(24)
                        .collect();
                    rows.extend(new);
                }
                Some(rows)
            }
            _ => None,
        }
    }
}

#[test]
fn rows_of_q1_ui() {
    let v = serde_json::json!({"paused": false, "speed": 12_300_000, "left": 130,
        "rows": [[10, "A", 42, "active"], [11, "B", 0, "queued"], [12, "C", 100, "done"]]});
    let rows = downloads(&v);
    assert_eq!(rows[0].detail, "42%  ·  12.3 MB/s  ·  3 min left");
    assert_eq!(
        (rows[0].active, rows[0].time, rows[2].detail.as_str()),
        (true, 42, "Done")
    );
    let held = serde_json::json!({"paused": true, "rows": [[10, "A", 42, "active"]]});
    assert_eq!(
        (downloads(&held)[0].key.as_str(), downloads(&held)[0].active),
        ("paused", false)
    );
    assert!(downloads(&serde_json::json!(null)).is_empty());
    let n = notices(&serde_json::json!([
        ["sale", "On sale", "Game", 10, 99, true, ""],
        ["bad"]
    ]));
    assert_eq!(
        (n.len(), n[0].app, n[0].time, n[0].active),
        (1, 10, 99, true)
    );
    let near = found(
        "Device AA:BB:CC:DD:EE:FF Headphones\nDevice AA:BB:CC:DD:EE:00 AA-BB-CC-DD-EE-00\n[NEW] x\n",
    );
    assert_eq!((near.len(), near[0].title.as_str()), (1, "Headphones"));
}
#[test]
fn profile_and_facts_of_q1_ui() {
    let rows = profile(&serde_json::json!([
        "Sam", "", "Online", 123456, "sample", true
    ]))
    .unwrap();
    assert_eq!(
        (rows[0].time, rows[0].saved.as_str(), rows[0].active),
        (123456, "sample", true)
    );
    assert!(profile(&serde_json::json!(null)).is_none());
    let rows = facts(&serde_json::json!([
        ["option", "Game", "$1.00", 10],
        ["bad"]
    ]));
    assert_eq!(
        (rows.len(), rows[0].detail.as_str(), rows[0].time),
        (1, "$1.00", 10)
    );
}
#[test]
fn nmcli_parsing() {
    assert_eq!(
        split_nmcli_line(r"yes:82:WPA2:Home\:Net"),
        Some((true, 82, "WPA2".into(), "Home:Net".into()))
    );
    assert_eq!(
        split_nmcli_line("no:45::Guest"),
        Some((false, 45, "Open".into(), "Guest".into()))
    );
    assert_eq!(split_nmcli_line("no:45:WPA2:"), None);
}

#[test]
fn avatars_and_store_pictures_are_checked() {
    assert!(!valid_avatar_hash(""));
    assert!(!valid_avatar_hash(&"0".repeat(40)));
    assert!(!valid_avatar_hash("short"));
    assert!(!valid_avatar_hash(&format!("../{}", "a".repeat(37))));
    assert!(valid_avatar_hash(&"a1b2c3d4e5".repeat(4)));
    assert!(store_picture(
        "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/10/header.jpg?t=1"
    ));
    assert!(!store_picture("https://example.com/a.jpg"));
    assert!(!store_picture(
        "https://a.steamstatic.com.example.com/a.jpg"
    ));
    assert!(!store_picture("file:///etc/passwd"));
    assert!(!store_picture("https://a.steamstatic.com/[1-999].jpg"));
}
#[test]
fn prices() {
    let item = |cents: u64, currency: &str| serde_json::json!({"final_price": cents, "currency": currency});
    assert_eq!(price(&item(1199, "CAD")).as_deref(), Some("$11.99"));
    assert_eq!(price(&item(905, "EUR")).as_deref(), Some("9.05 €"));
    assert_eq!(price(&item(0, "USD")).as_deref(), Some("Free"));
    assert_eq!(price(&serde_json::json!({})), None);
}
