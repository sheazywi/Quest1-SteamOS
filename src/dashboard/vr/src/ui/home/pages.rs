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
                            let app_id = item["id"]
                                .as_u64()
                                .map(|n| n.to_string())
                                .unwrap_or_default();
                            rows.push(Row {
                                title: name.chars().take(100).collect(),
                                detail: if discount > 0 {
                                    format!("-{discount}% off")
                                } else {
                                    label.into()
                                },
                                key: app_id,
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
        if self.view == Shots {
            let shots = crate::library::screenshots();
            if shots.is_empty() {
                self.page_header(p, title, false, None);
                p.card(Rect(76, 102, 932, 72), CARD);
                p.text(100, 145, 17, SUB, "No screenshots yet");
                return true;
            }
            // Screenshot_8 style: full-bleed 3-column media grid right under the top bar
            let clip = Rect(70, 44, 944, 494);
            let rows = shots.len().div_ceil(3) as i32;
            let content_h = rows * 164;
            let scroll = self.set_scroll_max((content_h - clip.3).max(0) as f32);
            self.with_clip(p, clip, |this| {
                for (idx, (_, name, path)) in shots.iter().enumerate() {
                    let x = 76 + (idx as i32 % 3) * 313;
                    let y = 46 + (idx as i32 / 3) * 164 - scroll;
                    if y + 156 < clip.1 || y > clip.1 + clip.3 {
                        continue;
                    }
                    let r = Rect(x, y, 306, 156);
                    this.push_target(r, Go(Shot(idx)));
                    let key = (crate::art::path_id(path), 306, 156);
                    if let Some(bytes) = this.covers.file(key, path) {
                        unsafe {
                            let s = cairo_image_surface_create_for_data(
                                bytes.as_mut_ptr(),
                                0,
                                306,
                                156,
                                306 * 4,
                            );
                            cairo_set_source_surface(p.0, s, x as f64, y as f64);
                            cairo_paint(p.0);
                            cairo_surface_destroy(s)
                        }
                        if this.is_hovered(r) {
                            p.block(Rect(x, y, 306, 3), 0x1a9fff);
                        }
                    } else {
                        p.card(r, if this.is_hovered(r) { FOCUS } else { CARD });
                        p.text(x + 10, y + 24, 12, SUB, name);
                    }
                }
            });
            p.scrollbar_v(Rect(1010, 48, 4, 486), self.scroll, self.scroll_max);
            return true;
        }

        if self.view == Friends {
            // Screenshot_7 style: two-column split Friends & Chat
            let source = if !self.rows.is_empty() {
                self.rows.clone()
            } else {
                self.home_friends.clone()
            };
            let filtered: Vec<Row> = match self.friends_filter {
                1 => source.iter().filter(|r| r.active).cloned().collect(),
                2 => source
                    .iter()
                    .filter(|r| steam::is_playing(&r.detail))
                    .cloned()
                    .collect(),
                _ => source,
            };
            // Left sidebar
            p.block(Rect(76, 46, 238, 490), 0x151c26);
            p.text(90, 72, 16, LIGHT, "Favorites");
            for (i, (lbl, x, w)) in [("All", 88, 52), ("Online", 144, 68), ("Playing", 216, 86)]
                .into_iter()
                .enumerate()
            {
                let r = Rect(x, 82, w, 24);
                self.targets.push((r, FriendsFilter(i)));
                let active = self.friends_filter == i;
                if active || self.hover == Some(r) {
                    p.round(r, if active { 0x3b4754 } else { FOCUS }, 10.);
                }
                p.label(
                    Rect(r.0 + 8, r.1, r.2 - 16, r.3),
                    10,
                    if active { LIGHT } else { SUB },
                    lbl,
                );
            }
            let clip = Rect(76, 112, 238, 424);
            let content_h = filtered.len() as i32 * 54;
            let scroll = self.set_scroll_max((content_h - clip.3).max(0) as f32);
            if filtered.is_empty() {
                p.text(
                    90,
                    146,
                    13,
                    SUB,
                    if self.status.is_empty() {
                        "No friends found"
                    } else {
                        self.status
                    },
                );
            } else {
                self.with_clip(p, clip, |this| {
                    for (idx, row) in filtered.iter().enumerate() {
                        let y = 114 + idx as i32 * 54 - scroll;
                        if y + 50 < clip.1 || y > clip.1 + clip.3 {
                            continue;
                        }
                        let r = Rect(76, y, 238, 50);
                        this.push_target(r, SelectFriend(idx));
                        let selected = idx == this.selected_friend;
                        let focus = this.is_hovered(r);
                        if selected || focus {
                            p.block(r, if focus { FOCUS } else { 0x243347 });
                        }
                        if selected {
                            p.block(Rect(76, y, 3, 50), 0x1a9fff);
                        }
                        this.draw_friend_avatar(p, Rect(88, y + 7, 36, 36), row);
                        p.label(Rect(132, y + 6, 174, 20), 13, LIGHT, &row.title);
                        let col = if steam::is_playing(&row.detail) {
                            0x94d766
                        } else if row.active {
                            MINT
                        } else {
                            SUB
                        };
                        p.label(Rect(132, y + 26, 174, 18), 11, col, &row.detail);
                    }
                });
                p.scrollbar_v(Rect(310, 116, 3, 416), self.scroll, self.scroll_max);
            }

            // Right detail & chat pane
            p.block(Rect(320, 46, 688, 490), 0x10161e);
            p.block(Rect(320, 46, 688, 58), 0x1b232e);
            let sel = filtered
                .get(self.selected_friend)
                .or_else(|| filtered.first())
                .cloned();
            if let Some(ref f) = sel {
                self.draw_friend_avatar(p, Rect(334, 56, 38, 38), f);
                p.label(Rect(382, 54, 340, 24), 16, LIGHT, &f.title);
                let col = if steam::is_playing(&f.detail) {
                    0x94d766
                } else if f.active {
                    MINT
                } else {
                    SUB
                };
                p.label(Rect(382, 78, 340, 20), 12, col, &f.detail);

                // Profile card inside right pane
                p.round(Rect(344, 128, 640, 172), 0x18202b, 12.);
                self.draw_friend_avatar(p, Rect(366, 152, 72, 72), f);
                p.label(Rect(456, 152, 500, 30), 22, LIGHT, &f.title);
                p.label(Rect(456, 188, 500, 24), 14, col, &f.detail);
                p.text(
                    456,
                    244,
                    12,
                    SUB,
                    "Direct chat and game invites open in Steam Friends & Chat.",
                );
                if let Some(game) = self
                    .catalog
                    .iter()
                    .find(|g| g.title.eq_ignore_ascii_case(&f.detail))
                    .cloned()
                {
                    self.tile(
                        p,
                        Rect(456, 254, 184, 34),
                        "View Game ›",
                        Go(View::Game(game.id)),
                        true,
                    );
                }
            } else {
                p.text(344, 82, 16, SUB, "Friends & Chat");
            }
            self.tile(p, Rect(736, 58, 92, 34), "Refresh", RefreshPage, false);
            self.tile(p, Rect(836, 58, 160, 34), "Open Steam Chat", Steam, false);

            // Bottom quick-message bar
            let msg_r = Rect(344, 484, 640, 40);
            self.targets.push((msg_r, Steam));
            p.round(
                msg_r,
                if self.hover == Some(msg_r) {
                    FOCUS
                } else {
                    0x1b232e
                },
                8.,
            );
            p.label(
                Rect(360, 484, 520, 40),
                13,
                SUB,
                "Select to open Steam Friends & Chat to send a message...",
            );
            p.label(Rect(932, 484, 40, 40), 16, MINT, "➤");
            return true;
        }

        if self.view == Downloads {
            // Screenshot_9 style: MANAGING DOWNLOADS FOR THIS DEVICE + Up Next + Scheduled
            p.round(Rect(76, 52, 266, 26), 0x1a222d, 6.);
            p.text(86, 69, 10, SUB, "MANAGING DOWNLOADS FOR");
            p.text(246, 69, 10, 0x1a9fff, "THIS DEVICE");
            self.tile(p, Rect(706, 48, 96, 34), "Refresh", RefreshPage, false);
            self.tile(
                p,
                Rect(810, 48, 198, 34),
                "Open Steam Downloads",
                Steam,
                false,
            );

            let active_dl: Vec<Row> = self
                .rows
                .iter()
                .filter(|r| r.detail != "Queued" && r.detail != "0%")
                .cloned()
                .collect();
            let scheduled: Vec<Row> = self
                .rows
                .iter()
                .filter(|r| r.detail == "Queued" || r.detail == "0%")
                .cloned()
                .collect();

            p.text(76, 106, 15, LIGHT, &format!("Up Next ({})", active_dl.len()));
            p.text(838, 106, 11, SUB, "AUTO-UPDATES ENABLED");
            p.block(Rect(76, 114, 932, 1), 0x283240);
            if let Some(top) = active_dl.first() {
                p.block(Rect(76, 124, 932, 54), 0x18202b);
                p.block(Rect(76, 124, 4, 54), 0x1a9fff);
                p.label(Rect(92, 128, 620, 26), 15, LIGHT, &top.title);
                p.label(Rect(92, 154, 400, 18), 11, MINT, &top.detail);
            } else {
                p.text(
                    76,
                    146,
                    13,
                    SUB,
                    if self.status.is_empty() {
                        "There are no downloads in the queue"
                    } else {
                        self.status
                    },
                );
            }

            p.text(
                76,
                206,
                15,
                LIGHT,
                &format!("Scheduled ({})", scheduled.len()),
            );
            p.block(Rect(76, 214, 932, 1), 0x283240);
            let clip = Rect(70, 220, 944, 318);
            let content_h = scheduled.len() as i32 * 68;
            let scroll = self.set_scroll_max((content_h - clip.3).max(0) as f32);
            if scheduled.is_empty() {
                p.text(76, 250, 13, SUB, "No scheduled updates.");
            } else {
                self.with_clip(p, clip, |this| {
                    for (i, row) in scheduled.iter().enumerate() {
                        let y = 224 + i as i32 * 68 - scroll;
                        if y + 60 < clip.1 || y > clip.1 + clip.3 {
                            continue;
                        }
                        p.block(Rect(76, y, 932, 60), 0x171e28);
                        if let Some(game) = this
                            .catalog
                            .iter()
                            .find(|g| g.title.eq_ignore_ascii_case(&row.title))
                            .cloned()
                        {
                            this.cover(p, Rect(84, y + 6, 102, 48), &game, false);
                        } else {
                            p.block(Rect(84, y + 6, 102, 48), 0x222c3a);
                        }
                        p.label(Rect(202, y + 8, 540, 24), 15, LIGHT, &row.title);
                        p.label(Rect(202, y + 34, 300, 18), 11, SUB, &row.detail);
                        let btn = Rect(956, y + 12, 38, 36);
                        this.push_target(btn, Steam);
                        p.round(
                            btn,
                            if this.is_hovered(btn) {
                                FOCUS
                            } else {
                                0x2a3544
                            },
                            6.,
                        );
                        p.label(Rect(btn.0 + 11, btn.1, 20, btn.3), 15, LIGHT, "↓");
                    }
                });
                p.scrollbar_v(Rect(1010, 224, 4, 310), self.scroll, self.scroll_max);
            }
            return true;
        }

        self.page_header(p, title, refresh, steam_btn);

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
            let live = self.stream_active || self.stats.link;
            let pc_count = self.catalog.iter().filter(|g| g.pc).count();
            let active_name = if self.active_stream_name.is_empty() {
                "PC Desktop".to_owned()
            } else {
                self.active_stream_name.clone()
            };

            // Top Remote PC & Theater status banner
            p.card(Rect(76, 98, 932, 118), CARD);
            if live {
                p.block(Rect(76, 98, 4, 118), 0x76c62f);
                p.text(100, 126, 12, 0x76c62f, "●  REMOTE PC CONNECTED");
                if self.vr_stream_active {
                    // Steam Link VR: the PC renders the VR scene itself. There is
                    // no Theater screen to focus, recenter, or disconnect via the
                    // flat-stream stop; offer only the VR stop.
                    p.label(
                        Rect(100, 134, 480, 32),
                        21,
                        LIGHT,
                        "Steam Link VR  •  SteamVR on PC",
                    );
                    p.text(
                        100,
                        192,
                        13,
                        SUB,
                        "Full VR is running on your PC. Theater/cinema screens apply to flat Remote Play only.",
                    );
                    self.tile(
                        p,
                        Rect(746, 116, 244, 40),
                        "Stop SteamVR session",
                        Run(Action::StopVrStream),
                        true,
                    );
                    self.tile(p, Rect(590, 116, 148, 40), "PC Games", Go(Pc), false);
                } else {
                    p.label(
                        Rect(100, 134, 480, 32),
                        21,
                        LIGHT,
                        &format!("Theater Mode  •  {active_name}"),
                    );
                    p.text(
                        100,
                        192,
                        13,
                        SUB,
                        "Tap right Oculus button anytime to toggle this panel over your PC screen.",
                    );
                    self.tile(p, Rect(590, 116, 148, 40), "▶  Theater", TheaterFocus, true);
                    self.tile(p, Rect(746, 116, 118, 40), "Recenter", TheaterRecenter, false);
                    self.tile(p, Rect(872, 116, 118, 40), "Disconnect", Run(Action::StopStream), false);
                }
            } else {
                p.block(Rect(76, 98, 4, 118), 0x1a9fff);
                p.text(100, 126, 12, 0x1a9fff, "REMOTE PC & THEATER");
                p.text(
                    100,
                    160,
                    20,
                    LIGHT,
                    &format!("{pc_count} PC games ready  •  Desktop access available"),
                );
                p.text(
                    100,
                    192,
                    13,
                    SUB,
                    "Connect directly to your PC desktop without launching a game, or pick a PC title below.",
                );
                self.tile(p, Rect(610, 122, 198, 46), "▶  PC Desktop", Run(Action::Desktop), true);
                self.tile(p, Rect(816, 122, 174, 46), "▶  SteamVR on PC", Run(Action::VrStream), false);
                self.tile(p, Rect(610, 172, 198, 34), "PC Games", Go(Pc), false);
                p.text(
                    816,
                    178,
                    12,
                    SUB,
                    "SteamVR on PC = full VR on your PC (Steam Link VR), not this Theater screen.",
                );
            }

            // Middle row: Left = Theater Screen Adjustments, Right = Multi-Screen Presets
            p.card(Rect(76, 228, 456, 152), CARD);
            p.text(98, 256, 12, SUB, "THEATER SCREEN");
            self.tile(
                p,
                Rect(310, 236, 198, 26),
                if self.cinema_on() { "3D Cinema: ON" } else { "Passthrough Mode" },
                ToggleCinema,
                self.cinema_on(),
            );
            let controls = [
                ("Size", format!("{:.2} m", self.theater_w()), TheaterSize(-1), TheaterSize(1)),
                ("Distance", format!("{:.1} m", self.theater_d()), TheaterDist(-1), TheaterDist(1)),
                ("Curvature", format!("{}%", (self.theater_c() * 100.0).round() as i32), TheaterCurve(-1), TheaterCurve(1)),
            ];
            for (i, (label, val, minus, plus)) in controls.into_iter().enumerate() {
                let y = 270 + i as i32 * 34;
                p.text(98, y + 20, 14, LIGHT, label);
                p.label(Rect(236, y, 88, 28), 14, MINT, &val);
                self.tile(p, Rect(342, y, 78, 28), "−", minus, false);
                self.tile(p, Rect(430, y, 78, 28), "+", plus, false);
            }

            p.card(Rect(548, 228, 460, 152), CARD);
            p.text(570, 256, 12, SUB, "DISPLAYS & LAYOUTS");
            if self.vr_stream_active {
                self.tile(p, Rect(880, 246, 108, 24), "Reset panel", ResetPanel, false);
            } else {
                self.tile(p, Rect(884, 246, 104, 24), "Reset position", ResetPanel, false);
            }
            let screens = [
                (0, "Display 1 · Standard", "3.0 m  •  28% curve"),
                (1, "Display 2 · Desk", "2.4 m  •  16% curve"),
                (2, "Cinema · Ultrawide", "4.2 m  •  42% curve"),
            ];
            for (i, title_s, sub_s) in screens {
                let y = 268 + i as i32 * 34;
                let r = Rect(568, y, 340, 30);
                self.targets.push((r, SelectScreen(i)));
                let sel = self.active_screen == i;
                let focus = self.hover == Some(r);
                p.round(
                    r,
                    if sel {
                        0x243b55
                    } else if focus {
                        FOCUS
                    } else {
                        0x1b232e
                    },
                    6.,
                );
                if sel {
                    p.block(Rect(568, y + 4, 3, 22), 0x1a9fff);
                }
                p.label(Rect(580, y, 230, 30), 13, if sel { LIGHT } else { SUB }, title_s);
                p.label(Rect(806, y, 96, 30), 12, if sel { MINT } else { SUB }, sub_s);
                // Connect fills that screen with the PC desktop (Theater); in a Steam Link VR session the PC
                // renders the scene itself, so the button only sets the layout Theater will use.
                let cr = Rect(914, y + 1, 80, 28);
                self.push_target(cr, ScreenConnect(i));
                let cfocus = self.is_hovered(cr);
                p.round(cr, if cfocus { FOCUS } else { 0x243b55 }, 6.);
                p.label(
                    Rect(916, y + 1, 78, 28),
                    12,
                    if cfocus { LIGHT } else { MINT },
                    if self.vr_stream_active { "Set" } else { "▶ Connect" },
                );
            }

            // Bottom row: Quick PC Apps & Games Switcher (Desktop + recent/top PC titles) and "+ Add app".
            if self.picking {
                p.card(Rect(76, 396, 932, 140), CARD);
                p.text(96, 424, 12, SUB, "ADD ANY PC APP TO THE DASHBOARD");
                self.tile(p, Rect(884, 412, 104, 26), "Done", PickApp(false), false);
                let apps: Vec<_> = self.catalog.iter().filter(|g| g.pc).take(6).collect();
                for (i, g) in apps.iter().enumerate() {
                    let x = 96 + (i % 2) as i32 * 440;
                    let y = 442 + (i / 2) as i32 * 30;
                    let r = Rect(x, y, 424, 26);
                    self.targets.push((r, Run(Action::Stream(g.id))));
                    let focus = self.is_hovered(r);
                    p.round(r, if focus { FOCUS } else { 0x1b232e }, 6.);
                    p.label(Rect(x + 10, y, 384, 26), 12, if focus { LIGHT } else { SUB }, &g.title);
                    p.label(Rect(x + 396, y, 24, 26), 12, MINT, "+");
                }
                if apps.is_empty() {
                    p.text(96, 452, 13, SUB, "No PC apps found yet: connect to the PC once.");
                }
                return true;
            }
            p.text(76, 408, 12, SUB, "QUICK SWITCH  •  PC DESKTOP & APPS");
            let mut entries: Vec<(String, Command, bool)> = vec![(
                "PC Desktop".into(),
                Run(Action::Desktop),
                live && active_name == "PC Desktop",
            )];
            for (id, title_g) in &self.remote_recent {
                if entries.len() >= 3 {
                    break;
                }
                entries.push((
                    title_g.clone(),
                    Run(Action::Stream(*id)),
                    live && active_name == title_g.as_str(),
                ));
            }
            for g in self.catalog.iter().filter(|g| g.pc) {
                if entries.len() >= 3 {
                    break;
                }
                if entries.iter().any(|(t, _, _)| t == &g.title) {
                    continue;
                }
                entries.push((
                    g.title.clone(),
                    Run(Action::Stream(g.id)),
                    live && active_name == g.title.as_str(),
                ));
            }
            let filled = entries.len();
            for (i, (label, cmd, is_live)) in entries.into_iter().enumerate() {
                let x = 76 + i as i32 * 236;
                let r = Rect(x, 420, 224, 54);
                self.tile(p, r, &label, cmd, is_live);
            }
            self.tile(
                p,
                Rect(76 + filled as i32 * 236, 420, 224, 54),
                "＋  Add app",
                PickApp(true),
                false,
            );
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
            self.set_scroll_max(0.0);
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
            return true;
        }
        let clip = Rect(70, top - 4, 944, 538 - (top - 4));
        let content_h = rows.len() as i32 * 66;
        let scroll = self.set_scroll_max((content_h - clip.3).max(0) as f32);
        self.with_clip(p, clip, |this| {
            for (idx, row) in rows.iter().enumerate() {
                let y = top + idx as i32 * 66 - scroll;
                if y + 56 < clip.1 || y > clip.1 + clip.3 {
                    continue;
                }
                let r = Rect(76, y, 932, 56);
                let interactive = matches!(this.view, News | Wifi | Blue | Notifications | Shots);
                let focus = interactive && this.is_hovered(r);
                p.block(
                    r,
                    if focus {
                        FOCUS
                    } else if row.active && matches!(this.view, Wifi | Blue) {
                        CARD_ACTIVE
                    } else {
                        CARD
                    },
                );
                if row.active {
                    p.block(
                        Rect(76, y, 4, 56),
                        if this.view == News { MINT } else { 0x94d766 },
                    );
                }
                let title_x = if friends {
                    let ar = Rect(88, y + 8, 40, 40);
                    let drawn = !row.key.is_empty() && {
                        let path = std::path::Path::new(&row.key);
                        let key = (crate::art::path_id(path), 40, 40);
                        if let Some(bytes) = this.covers.file(key, path) {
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
                        if this.view == News { MINT } else { 0x94d766 }
                    } else {
                        SUB
                    },
                    &row.detail,
                );
                if this.view == News {
                    this.push_target(r, Go(Article(this.posts[idx].gid)))
                } else if this.view == Notifications {
                    if idx < online {
                        this.push_target(r, Go(Friends))
                    } else if let Some(post) = this.posts.get(idx - online) {
                        this.push_target(r, Go(Article(post.gid)))
                    }
                } else if this.view == Shots {
                    this.push_target(r, Go(Shot(idx)))
                } else if matches!(this.view, Wifi | Blue) {
                    this.push_target(r, RowAction(idx))
                }
            }
        });
        p.scrollbar_v(Rect(1010, top, 4, 534 - top), self.scroll, self.scroll_max);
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
    // Sidebar row 0 avatar rect is (88..124, 121..157); center (106, 139) must be solid red (BGR = 0,0,255).
    let row = (139 * W as usize + 106) * 4;
    assert_eq!((px[row], px[row + 1], px[row + 2]), (0, 0, 255));
    // Right pane header avatar rect is (334..372, 56..94); center (353, 75) must also be solid red.
    let hdr = (75 * W as usize + 353) * 4;
    assert_eq!((px[hdr], px[hdr + 1], px[hdr + 2]), (0, 0, 255));
    let _ = std::fs::remove_dir_all(&dir);
}
