use super::*;
use std::{collections::HashSet, process::Command as Process};

fn output(cmd: &str, args: &[&str]) -> Option<Vec<u8>> {
    let data = Process::new("/usr/bin/timeout")
        .env_remove("LD_PRELOAD")
        .env_remove("LD_LIBRARY_PATH")
        .env("LC_ALL", "C")
        .args(["-k", "1", "8", cmd])
        .args(args)
        .output()
        .ok()?;
    (data.status.success() && data.stdout.len() < 2_000_000).then_some(data.stdout)
}

fn valid_avatar_hash(h: &str) -> bool {
    h.len() == 40
        && h.bytes().all(|b| b.is_ascii_hexdigit())
        && h.bytes().any(|b| b != b'0')
}

fn friend_avatar_dir() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .map(|h| h.join(".cache/q1-avatars"))
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp/q1-avatars"))
}

fn fetch_friend_avatars(hashes: &[String], dir: &std::path::Path) {
    let mut missing = Vec::new();
    let mut seen = HashSet::new();
    for h in hashes {
        if valid_avatar_hash(h) && seen.insert(h.as_str()) {
            let dst = dir.join(format!("{h}.jpg"));
            if !dst.is_file() {
                missing.push(h.as_str());
                if missing.len() >= 32 {
                    break;
                }
            }
        }
    }
    if missing.is_empty() || std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let mut args: Vec<String> = vec![
        "-k".into(),
        "1".into(),
        "6".into(),
        "/usr/bin/curl".into(),
        "-qfsS".into(),
        "-Z".into(),
        "--parallel-max".into(),
        "8".into(),
        "--max-time".into(),
        "4".into(),
        "--max-filesize".into(),
        "200000".into(),
    ];
    for h in &missing {
        args.push(format!("https://avatars.steamstatic.com/{h}_medium.jpg"));
        args.push("-o".into());
        args.push(dir.join(format!("{h}.jpg.part")).to_string_lossy().into_owned());
    }
    let _ = Process::new("/usr/bin/timeout")
        .env_remove("LD_PRELOAD")
        .env_remove("LD_LIBRARY_PATH")
        .env("LC_ALL", "C")
        .args(&args)
        .status();
    for h in missing {
        let part = dir.join(format!("{h}.jpg.part"));
        let dst = dir.join(format!("{h}.jpg"));
        if part.metadata().is_ok_and(|m| m.len() > 0) {
            let _ = std::fs::rename(&part, &dst);
        } else {
            let _ = std::fs::remove_file(&part);
        }
    }
}

fn split_nmcli_line(line: &str) -> Option<(bool, u32, String, String)> {
    let mut parts = Vec::with_capacity(4);
    let mut cur = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                cur.push(next);
            }
        } else if c == ':' && parts.len() < 3 {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    parts.push(cur);
    if parts.len() != 4 || parts[3].is_empty() {
        return None;
    }
    let connected = parts[0] == "yes";
    let signal = parts[1].parse::<u32>().unwrap_or(0);
    let security = if parts[2].is_empty() {
        "Open".to_owned()
    } else {
        parts[2].clone()
    };
    Some((connected, signal, security, parts[3].clone()))
}

impl View {
    pub fn remote_rows(self) -> bool {
        matches!(
            self,
            Self::Store
                | Self::Downloads
                | Self::Friends
                | Self::Notifications
                | Self::Wifi
                | Self::Blue
        )
    }
    pub fn fetch(self, rescan: bool) -> Option<Vec<Row>> {
        match self {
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
                let mut rows = Vec::new();
                for (key, label) in [
                    ("specials", "Special"),
                    ("new_releases", "New release"),
                    ("top_sellers", "Top seller"),
                ] {
                    for item in json[key]["items"].as_array().into_iter().flatten().take(20) {
                        if let Some(name) = item["name"].as_str() {
                            let discount = item["discount_percent"].as_u64().unwrap_or_default();
                            rows.push(Row {
                                title: name.chars().take(100).collect(),
                                detail: if discount > 0 {
                                    format!("-{discount}% off")
                                } else {
                                    label.into()
                                },
                                key: String::new(),
                                active: discount > 0,
                            })
                        }
                    }
                }
                Some(rows)
            }
            Self::Downloads | Self::Friends | Self::Notifications => {
                let cmd = if self == Self::Downloads {
                    "downloads"
                } else {
                    "friends"
                };
                let items: Vec<Vec<String>> =
                    serde_json::from_slice(&output("/usr/local/bin/q1-ui", &[cmd])?).ok()?;
                let avatar_dir = (self == Self::Friends).then(friend_avatar_dir);
                if let Some(dir) = &avatar_dir {
                    let hashes: Vec<String> = items
                        .iter()
                        .filter_map(|v| v.get(2).cloned())
                        .collect();
                    fetch_friend_avatars(&hashes, dir);
                }
                Some(
                    items
                        .into_iter()
                        .filter_map(|mut v| {
                            if v.len() < 2 {
                                return None;
                            }
                            let hash = if v.len() >= 3 {
                                v.remove(2)
                            } else {
                                String::new()
                            };
                            let detail = v.remove(1);
                            let title = v.remove(0);
                            let active = self != Self::Downloads && detail != "Offline";
                            let key = avatar_dir
                                .as_ref()
                                .filter(|_| valid_avatar_hash(&hash))
                                .map(|d| d.join(format!("{hash}.jpg")))
                                .filter(|p| p.is_file())
                                .map(|p| p.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            Some(Row {
                                title,
                                detail,
                                key,
                                active,
                            })
                        })
                        .collect(),
                )
            }
            Self::Wifi => {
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
                            detail: if connected {
                                format!("Connected • {quality}% • {mode}")
                            } else {
                                format!("{quality}% • {mode} • Connect")
                            },
                            key: ssid,
                            active: connected,
                        })
                        .collect(),
                )
            }
            Self::Blue => {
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
                                "Connected • Disconnect".into()
                            } else {
                                "Paired • Connect".into()
                            },
                            key: mac.into(),
                            active: is_conn,
                        })
                    })
                    .take(64)
                    .collect();
                rows.sort_by(|a, b| b.active.cmp(&a.active));
                Some(rows)
            }
            _ => None,
        }
    }
}

impl Panel {
    fn page_header(&mut self, p: &Pen, title: &str, refresh: bool, steam_btn: Option<&str>) {
        p.text(76, 74, 22, LIGHT, title);
        let mut right = 1008;
        if let Some(label) = steam_btn {
            let w = 186;
            right -= w;
            self.tile(p, Rect(right, 48, w, 36), label, Steam, false);
            right -= 10;
        }
        if refresh {
            let w = 104;
            right -= w;
            let label = if self.view == View::Wifi {
                "Rescan"
            } else {
                "Refresh"
            };
            self.tile(p, Rect(right, 48, w, 36), label, RefreshPage, false);
        }
    }
    pub(super) fn page_body(&mut self, p: &Pen) -> bool {
        use View::*;
        let title = match self.view {
            Store => "Store",
            Friends => "Friends & Chat",
            Downloads => "Downloads",
            News => "What's new",
            Article(_) => "News",
            Notifications => "Notifications",
            Shots => "Media",
            Wifi => "Internet & Wi-Fi",
            Blue => "Bluetooth",
            Performance => "Performance",
            Power => "Power",
            Link => "Steam Link",
            _ => return false,
        };
        let steam_btn = match self.view {
            Store => Some("Open Steam Store"),
            Friends => Some("Open Steam Friends"),
            Downloads => Some("Open Steam Downloads"),
            Wifi | Blue => Some("Open in Steam"),
            Link => Some("Steam Remote Play"),
            Power => Some("Steam power menu"),
            _ => None,
        };
        let refresh = matches!(
            self.view,
            Store | Friends | Downloads | Notifications | Wifi | Blue
        );
        self.page_header(p, title, refresh, steam_btn);

        if self.view == Shots {
            let shots = crate::library::screenshots();
            if shots.is_empty() {
                p.card(Rect(76, 102, 932, 72), CARD);
                p.text(100, 145, 17, SUB, "No screenshots yet");
            }
            let n = 6;
            self.offset = self.offset.min(shots.len().saturating_sub(1) / n * n);
            for (i, (_, name, path)) in shots.iter().skip(self.offset).take(n).enumerate() {
                let idx = self.offset + i;
                let x = 76 + (i as i32 % 3) * 312;
                let y = 100 + (i as i32 / 3) * 176;
                let r = Rect(x, y, 296, 166);
                self.targets.push((r, Go(Shot(idx))));
                let key = (crate::art::path_id(path), 296, 166);
                if let Some(bytes) = self.covers.file(key, path) {
                    unsafe {
                        let s = cairo_image_surface_create_for_data(
                            bytes.as_mut_ptr(),
                            0,
                            296,
                            166,
                            296 * 4,
                        );
                        cairo_set_source_surface(p.0, s, x as f64, y as f64);
                        cairo_paint(p.0);
                        cairo_surface_destroy(s)
                    }
                } else {
                    p.card(r, CARD);
                    p.text(x + 10, y + 20, 12, SUB, name);
                }
            }
            return true;
        }

        if let Article(gid) = self.view {
            if let Some(post) = self.posts.iter().find(|post| post.gid == gid) {
                p.card(Rect(76, 98, 932, 396), CARD);
                p.label(Rect(100, 108, 884, 52), 21, LIGHT, &post.title);
                let mut line = String::new();
                let mut y = 190;
                for word in post.summary.split_whitespace() {
                    if line.chars().count() + word.chars().count() > 78 {
                        p.label(Rect(100, y, 884, 30), 17, SUB, &line);
                        line.clear();
                        y += 32;
                    }
                    if y > 452 {
                        break;
                    }
                    line.push_str(word);
                    line.push(' ');
                }
                if y <= 452 {
                    p.label(
                        Rect(100, y, 884, 30),
                        17,
                        SUB,
                        if post.summary.is_empty() {
                            "No cached summary available"
                        } else {
                            &line
                        },
                    )
                }
            } else {
                p.text(76, 136, 18, SUB, "This update is no longer cached")
            }
            self.tile(p, Rect(76, 506, 168, 42), "‹ All news", Go(News), false);
            return true;
        }
        if self.view == Power {
            p.card(Rect(444, 102, 564, 146), CARD);
            p.text(468, 140, 14, SUB, "POWER STATUS");
            p.text(
                468,
                182,
                22,
                LIGHT,
                &format!("Battery  {}   •   {}", self.stats.battery, self.stats.charging),
            );
            p.text(
                468,
                218,
                15,
                SUB,
                if self.confirm.is_some() {
                    "Press the highlighted action again to confirm."
                } else {
                    "Actions take effect immediately on the headset."
                },
            );
            for (i, (label, cmd, confirm)) in [
                ("Sleep", Run(Action::Sleep), self.confirm == Some(Action::Sleep)),
                (
                    "Restart",
                    Run(Action::Restart),
                    self.confirm == Some(Action::Restart),
                ),
                (
                    "Shut down",
                    Run(Action::Shutdown),
                    self.confirm == Some(Action::Shutdown),
                ),
                ("Close dashboard", Close, false),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 102 + i as i32 * 70;
                self.tile(p, Rect(76, y, 344, 58), label, cmd, confirm);
            }
            return true;
        }
        if self.view == Link {
            p.card(Rect(76, 102, 932, 164), CARD);
            p.text(102, 142, 14, SUB, "REMOTE PLAY");
            p.text(
                102,
                182,
                22,
                LIGHT,
                &format!(
                    "{} games ready on PC   •   {}",
                    self.catalog.iter().filter(|g| g.pc).count(),
                    if self.stats.link {
                        "Stream active"
                    } else {
                        "Waiting for launch"
                    }
                ),
            );
            p.text(
                102,
                224,
                16,
                SUB,
                "Keep Steam running on the paired PC with Remote Play enabled.",
            );
            self.tile(p, Rect(76, 286, 248, 56), "Browse PC games", Go(Pc), true);
            return true;
        }
        if self.view == Performance {
            self.tile(
                p,
                Rect(804, 48, 204, 36),
                "Headset controls",
                Go(Controls),
                false,
            );
            let metrics = [
                ("CPU", self.stats.cpu.as_str()),
                ("GPU", self.stats.gpu.as_str()),
                ("MEMORY", self.stats.ram.as_str()),
                ("COMPOSITOR", self.stats.fps.as_str()),
                ("DISPLAY", self.stats.refresh.as_str()),
                ("TRACKING", self.stats.tracking.as_str()),
                ("BATTERY", self.stats.battery.as_str()),
                (
                    "ROOM VIEW",
                    if self.stats.room { "On" } else { "Off" },
                ),
                (
                    "INPUT",
                    if self.stats.hands == "hands" {
                        "Hands"
                    } else {
                        "Controllers"
                    },
                ),
                (
                    "STEAM LINK",
                    if self.stats.link { "Active" } else { "Idle" },
                ),
            ];
            for (i, (label, val)) in metrics.iter().enumerate() {
                let col = i as i32 % 2;
                let row = i as i32 / 2;
                let x = 76 + col * 474;
                let y = 102 + row * 84;
                p.card(Rect(x, y, 458, 72), CARD);
                p.text(x + 18, y + 26, 13, SUB, label);
                p.text(x + 18, y + 54, 19, LIGHT, val);
            }
            return true;
        }
        let online = if self.view == Notifications {
            self.rows.iter().filter(|r| r.active).count()
        } else {
            0
        };
        let rows: Vec<Row> = if self.view == News {
            self.posts
                .iter()
                .map(|post| Row {
                    title: post.title.clone(),
                    detail: "Read article".into(),
                    key: String::new(),
                    active: true,
                })
                .collect()
        } else if self.view == Notifications {
            let mut rows: Vec<_> = self.rows.iter().filter(|r| r.active).cloned().collect();
            for post in self.posts.iter().take(4) {
                rows.push(Row {
                    title: post.title.clone(),
                    detail: "Steam news".into(),
                    key: String::new(),
                    active: true,
                });
            }
            rows
        } else {
            self.rows.clone()
        };
        let hero = if self.view == Store {
            rows.first().cloned()
        } else {
            None
        };
        if let Some(top) = &hero {
            p.card(Rect(76, 98, 932, 150), 0x1b2b38);
            p.block(Rect(76, 98, 5, 150), MINT);
            p.text(100, 128, 11, MINT, "FEATURED ON STEAM");
            p.label(Rect(100, 136, 660, 42), 27, LIGHT, &top.title);
            p.text(100, 198, 16, SUB, &top.detail);
            p.text(
                100,
                228,
                13,
                SUB,
                "Prices and availability come from Steam's public store feed.",
            );
            self.tile(p, Rect(800, 168, 184, 46), "View on Steam", Steam, false);
        }
        let rows = if hero.is_some() {
            rows.into_iter().skip(1).collect()
        } else {
            rows
        };
        let n = if hero.is_some() { 3 } else { self.step() };
        self.offset = self.offset.min(rows.len().saturating_sub(1) / n * n);
        if self.offset > 0 {
            self.tile(p, Rect(810, 508, 94, 40), "‹ Prev", Turn(false), false)
        }
        if self.offset + n < rows.len() {
            self.tile(p, Rect(912, 508, 94, 40), "Next ›", Turn(true), false)
        }
        let friends = self.view == Friends;
        let top = if friends {
            176
        } else if hero.is_some() {
            270
        } else {
            102
        };
        if friends {
            p.text(76, 96, 11, SUB, "FAVORITES");
            for (i, row) in rows.iter().take(8).enumerate() {
                let x = 104 + i as i32 * 58;
                let r = Rect(x - 18, 108, 40, 40);
                let drawn = !row.key.is_empty() && {
                    let path = std::path::Path::new(&row.key);
                    let key = (crate::art::path_id(path), 40, 40);
                    if let Some(bytes) = self.covers.file(key, path) {
                        unsafe {
                            let s = cairo_image_surface_create_for_data(
                                bytes.as_mut_ptr(),
                                0,
                                40,
                                40,
                                40 * 4,
                            );
                            cairo_set_source_surface(p.0, s, r.0 as f64, r.1 as f64);
                            cairo_rectangle(p.0, r.0 as f64, r.1 as f64, 40., 40.);
                            cairo_fill(p.0);
                            cairo_surface_destroy(s);
                        }
                        if row.active {
                            p.block(Rect(r.0, r.1 + 37, 40, 3), 0x94d766);
                        }
                        true
                    } else {
                        false
                    }
                };
                if !drawn {
                    p.block(r, if row.active { 0x2f5a48 } else { 0x2a3a4d });
                    let initial: String = row.title.chars().next().unwrap_or('?').to_string();
                    p.text(x - 4, 134, 17, LIGHT, &initial);
                }
                p.label(
                    Rect(x - 28, 150, 60, 18),
                    9,
                    SUB,
                    &row.title.chars().take(8).collect::<String>(),
                );
            }
        }
        if rows.is_empty() {
            p.card(Rect(76, top, 932, 72), CARD);
            p.text(
                100,
                top + 43,
                17,
                SUB,
                if self.status.is_empty() {
                    match self.view {
                        Downloads => "No queued transfers",
                        News => "No cached news",
                        Notifications => "No new notifications",
                        Shots => "No screenshots yet",
                        Blue => "No paired Bluetooth devices",
                        Wifi => "No Wi-Fi networks found (select Rescan)",
                        _ => "No entries available",
                    }
                } else {
                    self.status
                },
            );
        }
        for (i, row) in rows.iter().skip(self.offset).take(n).enumerate() {
            let idx = self.offset + i;
            let y = top + i as i32 * 66;
            let r = Rect(76, y, 932, 56);
            let interactive = matches!(self.view, News | Wifi | Blue);
            let focus = interactive && self.hover == Some(r);
            p.block(
                r,
                if focus {
                    FOCUS
                } else if row.active && matches!(self.view, Wifi | Blue) {
                    CARD_ACTIVE
                } else {
                    CARD
                },
            );
            if row.active {
                p.block(
                    Rect(76, y, 4, 56),
                    if self.view == News { MINT } else { 0x94d766 },
                );
            }
            let title_x = if friends {
                let ar = Rect(88, y + 8, 40, 40);
                let drawn = !row.key.is_empty() && {
                    let path = std::path::Path::new(&row.key);
                    let key = (crate::art::path_id(path), 40, 40);
                    if let Some(bytes) = self.covers.file(key, path) {
                        unsafe {
                            let s = cairo_image_surface_create_for_data(
                                bytes.as_mut_ptr(),
                                0,
                                40,
                                40,
                                40 * 4,
                            );
                            cairo_set_source_surface(p.0, s, ar.0 as f64, ar.1 as f64);
                            cairo_rectangle(p.0, ar.0 as f64, ar.1 as f64, 40., 40.);
                            cairo_fill(p.0);
                            cairo_surface_destroy(s);
                        }
                        true
                    } else {
                        false
                    }
                };
                if !drawn {
                    p.block(ar, if row.active { 0x2f5a48 } else { 0x2a3a4d });
                    let initial: String = row.title.chars().next().unwrap_or('?').to_string();
                    p.text(ar.0 + 14, ar.1 + 26, 17, LIGHT, &initial);
                }
                140
            } else {
                96
            };
            p.label(Rect(title_x, y, 704 - title_x, 56), 17, LIGHT, &row.title);
            p.label(
                Rect(718, y, 274, 56),
                15,
                if row.active {
                    if self.view == News { MINT } else { 0x94d766 }
                } else {
                    SUB
                },
                &row.detail,
            );
            if self.view == News {
                self.targets
                    .push((r, Go(Article(self.posts[idx].gid))))
            } else if self.view == Notifications {
                if idx < online {
                    self.targets.push((r, Go(Friends)))
                } else if let Some(post) = self.posts.get(idx - online) {
                    self.targets.push((r, Go(Article(post.gid))))
                }
            } else if self.view == Shots {
                self.targets.push((r, Go(Shot(idx))))
            } else if matches!(self.view, Wifi | Blue) {
                self.targets.push((r, RowAction(idx)))
            }
        }
        true
    }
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
fn friend_avatar_validation_and_paint() {
    assert!(!valid_avatar_hash(""));
    assert!(!valid_avatar_hash(&"0".repeat(40)));
    assert!(!valid_avatar_hash("short"));
    assert!(!valid_avatar_hash(&format!("../{}", "a".repeat(37))));
    assert!(valid_avatar_hash(&"a1b2c3d4e5".repeat(4)));

    let dir = std::env::temp_dir().join(format!("q1-favatar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("f.bmp");
    // 1x1 24-bit BMP filled with solid red (B=0, G=0, R=255), padded to 4 bytes.
    let mut b = b"BM".to_vec();
    b.extend_from_slice(&58u32.to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&1i32.to_le_bytes());
    b.extend_from_slice(&1i32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(&0u32.to_le_bytes());
    b.extend_from_slice(&4u32.to_le_bytes());
    b.extend_from_slice(&[0; 16]);
    b.extend_from_slice(&[0, 0, 255, 0]);
    std::fs::write(&path, &b).unwrap();

    let mut ui = Panel::default();
    ui.view = View::Friends;
    ui.rows = vec![Row {
        title: "Friend".into(),
        detail: "Online".into(),
        key: path.to_string_lossy().into_owned(),
        active: true,
    }];
    let mut px = vec![0u8; crate::memory::BYTES];
    assert!(ui.paint(&mut px, true));
    // Favorites avatar rect is (86..126, 108..148); center (106, 128) must be solid red (BGR = 0,0,255).
    let fav = (128 * W as usize + 106) * 4;
    assert_eq!((px[fav], px[fav + 1], px[fav + 2]), (0, 0, 255));
    // List row 0 avatar rect is (88..128, 184..224); center (108, 204) must also be solid red.
    let row = (204 * W as usize + 108) * 4;
    assert_eq!((px[row], px[row + 1], px[row + 2]), (0, 0, 255));
    let _ = std::fs::remove_dir_all(&dir);
}
