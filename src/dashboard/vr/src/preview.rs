//! Every page drawn to PNG, and timed, outside the headset's display:
//!   Q1_PREVIEW_DIR=/tmp/pages cargo test --lib preview -- --ignored --nocapture
//! It shows the Steam library under $HOME when there is one (covers, titles), placeholders otherwise. The same test
//! binary built for arm64 times the pages on the headset's CPU (docs/desktop.md).
use super::*;
use crate::ui::{Panel, Row, View};
use std::ffi::{CString, c_char, c_void};

#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_image_surface_create_for_data(
        p: *mut u8,
        f: i32,
        w: i32,
        h: i32,
        s: i32,
    ) -> *mut c_void;
    fn cairo_surface_write_to_png(s: *mut c_void, path: *const c_char) -> i32;
    fn cairo_surface_destroy(s: *mut c_void);
}

fn save(px: &mut [u8], name: &str) {
    let dir = std::env::var("Q1_PREVIEW_DIR").unwrap_or_else(|_| "target/preview".into());
    std::fs::create_dir_all(&dir).unwrap();
    let path = CString::new(format!("{dir}/{name}.png")).unwrap();
    unsafe {
        let offset = if name.starts_with("rail-") { 0 } else { GUTTER };
        let s = cairo_image_surface_create_for_data(
            px.as_mut_ptr().add((offset * 4) as usize),
            0,
            (TEX_W - offset) as i32,
            H as i32,
            TEX_W as i32 * 4,
        );
        assert_eq!(cairo_surface_write_to_png(s, path.as_ptr()), 0);
        cairo_surface_destroy(s);
    }
}

fn sample() -> Panel {
    let mut ui = Panel::default();
    ui.vr_loaded = true;
    ui.vr = crate::vrsettings::parse(
        &serde_json::json!({
            "steamvr": {"nightmode": false, "analogGain": 1.0, "allowDisplayLockedMode": false, "supersampleScale": 1.0,
                "preferredRefreshRate": 72.0, "haveStartedTutorialForNativeChaperoneDriver": true, "activateMultipleDrivers": false},
            "audio": {"onPlaybackDevice": "", "playbackMirrorDevice": ""},
            "power": {"turnOffScreensTimeout": 5.0, "pauseCompositorOnStandby": true},
            "driver_oculus": {"enable": true, "supersampleScale": 1.0}
        }),
        &serde_json::json!({"steamvr": {"analogGain": 0.8, "mySetting": 3}}),
    );
    let row = |t: &str, d: &str, active| Row {
        title: t.into(),
        detail: d.into(),
        active,
        ..Default::default()
    };
    (ui.catalog, ui.collections) = library::load(&[]);
    if ui.catalog.is_empty() {
        for i in 0..40u32 {
            ui.catalog.push(library::Game {
                id: i + 10,
                title: format!("Sample Game {i}"),
                last: 1,
                minutes: i as u64 * 37,
                recent: if i < 6 { 60 } else { 0 },
                ..Default::default()
            });
        }
    }
    for (i, g) in ui.catalog.iter_mut().enumerate() {
        g.pc = i % 2 == 0;
        g.vr = i % 5 == 0;
        g.installed = i % 7 == 3;
    }
    for (i, g) in ui.catalog.iter().take(6).enumerate() {
        ui.posts.push(news::Post {
            id: g.id,
            gid: i as u64 + 1,
            title: [
                "Patch notes 1.4",
                "Winter event is live",
                "Hotfix",
                "New season",
                "Roadmap",
                "Demo",
            ][i]
                .into(),
            summary: "Fixes, balance changes and a new map. ".repeat(14),
            time: 1_700_000_000,
        });
    }
    let today = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    ui.updated = vec![
        (ui.catalog[3].id, 18_600_000_000, today - 3600),
        (ui.catalog[10].id, 2_100_000_000, today - 90_000),
    ];
    let playing = ui.catalog[1].title.clone();
    ui.home_friends = vec![
        row("Alex", &playing, true),
        row("Kim", &ui.catalog[2].title.clone(), true),
        row("Sam", "Online", true),
        row("Robin", "Away", true),
        row("Charlie", "Offline", false),
        row("Jordan", "Offline", false),
        row("Taylor", "Offline", false),
    ];
    ui.home_recommended = (0..10)
        .map(|i| row(&format!("Featured {i}"), "-40%  ·  $11.99", i % 2 == 0))
        .collect();
    ui.shots = library::screenshots();
    ui.clock = "9:41 PM".into();
    ui.ctrl_bat = [Some(85), Some(60)];
    ui.stats.battery = "78%".into();
    ui.stats.wifi = "up".into();
    ui.stats.cpu = "34%".into();
    ui.stats.gpu = "41%".into();
    ui.stats.ram = "1367 MiB free".into();
    ui.stats.fps = "72 fps".into();
    ui.stats.refresh = "72.0 Hz   /   13.89 ms".into();
    ui.stats.tracking = "Good".into();
    ui.stats.charging = "Charging".into();
    ui.stats.detail = crate::device::Detail {
        cpu: Some(34.),
        gpu: Some(41.),
        ram_used: Some(64.),
        ram_free: Some(1367),
        ram_total: Some(3800),
        swap_used: Some(210),
        fps: Some(72.),
        hz: Some(72.),
        soc_c: Some(58.),
        battery_c: Some(32.),
        gpu_mhz: Some(490),
        gpu_max_mhz: Some(585),
        cpu_mhz: Some((1200, 1900)),
        watts: Some(3.4),
        wifi_dbm: Some(-52),
        wifi_mbps: Some(433),
        wifi_ghz: Some(5.),
        gpu_app_ms: Some(9.2),
        gpu_cmp_ms: Some(3.1),
        reproj: Some(4.),
        drops: Some(0),
    };
    let wave = |base: f32, amp: f32, phase: f32| -> Vec<f32> {
        (0..crate::ui::GRAPH_POINTS)
            .map(|i| {
                let t = i as f32;
                base + amp
                    * ((t * 0.21 + phase).sin() * 0.65 + (t * 0.53 + phase * 2.).sin() * 0.35)
            })
            .collect()
    };
    ui.perf = crate::ui::Perf {
        cpu: wave(34., 16., 0.3),
        gpu: wave(41., 20., 1.1),
        fps: wave(72., 1.5, 0.4),
        ram: wave(64., 2.5, 0.0),
        soc: wave(58., 4., 0.8),
        watts: wave(3.4, 1.2, 2.0),
        wifi: wave(38., 9., 0.0),
    };
    ui.values = options::OPTIONS
        .iter()
        .map(|o| (!o.default.is_nan()).then_some(o.default).or(Some(0.5)))
        .collect();
    ui.about = vec![
        ("OS Name", "SteamOS".into()),
        ("SteamOS", "20251118.3".into()),
        ("Dashboard", "Orbit".into()),
        ("Kernel", "4.4.205".into()),
        ("Storage", "87 GB free".into()),
        ("On for", "5 h 02 min".into()),
    ];
    ui
}

/// An invented game, as q1-ui would give it.
fn sample_facts() -> Vec<Row> {
    let row = |key: &str, title: &str, detail: &str, time: u64| Row {
        key: key.into(),
        title: title.into(),
        detail: detail.into(),
        time,
        ..Default::default()
    };
    let about = "An invented game, to show how a page is laid out: its description runs over a few lines of the card.";
    vec![
        row("name", "Sample Game", "", 0),
        row("about", about, "", 0),
        row("developer", "Sample Studio", "", 0),
        row("publisher", "Sample House", "", 0),
        row("released", "1700000000", "", 1_700_000_000),
        row("controller", "Full Controller Support", "", 0),
        row("reviews", "Very Positive", "87% of 1,234", 87),
        row("tag", "Adventure", "", 0),
        row("tag", "Co-op", "", 0),
        row("tag", "Open World", "", 0),
        row("option", "Sample Game", "$19.99", 0),
        row("option", "Sample Game Deluxe", "$23.99|$29.99", 20),
    ]
}

type Setup = fn(&mut Panel);
fn pages(ui: &Panel) -> Vec<(&'static str, View, Setup)> {
    let none: Setup = |_| ();
    let rows: Setup = |ui| ui.rows = ui.home_friends.clone();
    vec![
        ("home", View::Home, none),
        ("home-friends", View::Home, |ui| ui.home_tab = 1),
        ("home-recommended", View::Home, |ui| ui.home_tab = 2),
        ("home-quiet", View::Home, |ui| ui.home_friends.clear()),
        ("home-docked", View::Home, |ui| {
            (ui.scroll, ui.scroll_target) = (337., 337.)
        }),
        ("home-friends-docked", View::Home, |ui| {
            ui.home_tab = 1;
            (ui.scroll, ui.scroll_target) = (337., 337.)
        }),
        ("home-recommended-docked", View::Home, |ui| {
            ui.home_tab = 2;
            (ui.scroll, ui.scroll_target) = (337., 337.)
        }),
        ("home-recommended-end", View::Home, |ui| {
            ui.home_tab = 2;
            (ui.scroll, ui.scroll_target) = (9999., 9999.)
        }),
        ("library", View::Library, none),
        ("library-scrolled", View::Library, |ui| {
            (ui.scroll, ui.scroll_target) = (120., 120.)
        }),
        ("pc", View::Pc, none),
        ("search", View::Search, none),
        ("search-typed", View::Search, |ui| ui.query = "a".into()),
        ("game", View::Game(ui.catalog[0].id), none),
        ("settings", View::Controls, none),
        ("set-room", View::Options(options::Tab::Room), none),
        ("set-input", View::Options(options::Tab::Input), none),
        ("set-sound", View::Options(options::Tab::Sound), none),
        ("set-theater", View::Options(options::Tab::Theater), none),
        ("set-stream", View::Options(options::Tab::Stream), none),
        ("set-system", View::Options(options::Tab::System), |ui| {
            ui.rows = [
                ("_language", "english"),
                ("@languages", r#"[{"data":"english","label":"English"}]"#),
                ("@channel", "No beta chosen"),
                ("@check", "1"),
            ]
            .into_iter()
            .map(|(k, v)| Row {
                key: k.into(),
                detail: v.into(),
                ..Default::default()
            })
            .collect();
        }),
        (
            "set-system-end",
            View::Options(options::Tab::System),
            |ui| {
                ui.scroll_target = 9999.;
                ui.scroll = 9999.;
            },
        ),
        ("set-menu", View::Controls, |ui| ui.sheet = Some(2)),
        ("set-steam", View::SteamSettings(9), |ui| {
            let row = |k: &str| Row {
                key: k.into(),
                detail: "1".into(),
                ..Default::default()
            };
            ui.rows = vec![
                row("play_sound_on_toast"),
                row("achievement_notification_toast"),
            ];
        }),
        ("set-steam-voice", View::SteamSettings(5), none),
        ("set-steam-voice-end", View::SteamSettings(5), |ui| {
            ui.scroll_target = 9999.
        }),
        ("set-steam-keyboard", View::SteamSettings(7), none),
        ("set-page-10", View::SteamSettings(10), none),
        ("set-page-11", View::SteamSettings(11), none),
        ("set-page-11-values", View::SteamSettings(11), |ui| {
            let row = |k: &str, v: &str| Row {
                key: k.into(),
                detail: v.into(),
                ..Default::default()
            };
            ui.rows = vec![
                row("download_region", "14"),
                row(
                    "@regions",
                    "[{\"id\":14,\"label\":\"Vienna\"},{\"id\":2,\"label\":\"London\"}]",
                ),
                row("download_throttle_rate", "1000"),
                row("download_rate_bits_per_s", "1"),
                row("default_app_update_behavior", "3"),
                row("restrict_auto_updates", "1"),
                row(
                    "@hours",
                    "[{\"id\":0,\"label\":\"12:00 AM\"},{\"id\":6,\"label\":\"6:00 AM\"}]",
                ),
                row("restrict_auto_updates_start", "0"),
                row("restrict_auto_updates_end", "6"),
                row("download_peer_content", "2"),
                row("enable_shader_precache", "1"),
                row("enable_shader_background_processing", "1"),
                row("shader_precached_size", "120"),
            ];
        }),
        ("set-page-12", View::SteamSettings(12), |ui| {
            let row = |k: &str| Row {
                key: k.into(),
                detail: "1".into(),
                ..Default::default()
            };
            ui.rows = vec![row("cloud_enabled"), row("show_screenshot_manager")];
        }),
        ("set-page-13", View::SteamSettings(13), none),
        ("set-page-13-end", View::SteamSettings(13), |ui| {
            let row = |k: &str, v: &str| Row {
                key: k.into(),
                detail: v.into(),
                ..Default::default()
            };
            ui.rows = vec![
                row("overlay_fps_counter_corner", "1"),
                row("overlay_fps_counter_detail_level", "3"),
                row("overlay_fps_counter_scale_factor", "1"),
                row("overlay_fps_counter_saturation_factor", "0.5"),
                row("overlay_fps_counter_bgopacity", "0.6"),
                row("server_ping_rate", "0"),
                row("default_ping_rate", "5000"),
                row("steam_networking_share_ip", "2"),
            ];
            ui.scroll_target = 9999.;
            ui.scroll = 9999.;
        }),
        ("set-page-19", View::SteamSettings(19), |ui| {
            let row = |k: &str, v: &str| Row {
                key: k.into(),
                detail: v.into(),
                ..Default::default()
            };
            ui.rows = vec![
                row("library_display_size", "2"),
                row("library_display_icon_in_game_list", "1"),
                row("ready_to_play_includes_streaming", "1"),
                row("library_low_perf_mode", "0"),
            ];
        }),
        ("set-page-14", View::SteamSettings(14), none),
        ("set-page-16", View::SteamSettings(16), none),
        ("set-page-17", View::SteamSettings(17), none),
        ("set-page-18", View::SteamSettings(18), none),
        ("set-page-20", View::SteamSettings(20), none),
        ("set-page-21", View::SteamSettings(21), none),
        ("set-steam-access", View::SteamSettings(8), none),
        ("set-steam-notify-end", View::SteamSettings(9), |ui| {
            ui.scroll_target = 9999.
        }),
        ("store", View::Store, |ui| {
            ui.rows = (0..20)
                .map(|i| Row {
                    title: format!("Featured {i}"),
                    detail: ["-40%  ·  $11.99  ·  $19.99", "$29.99", "Free"][i % 3].into(),
                    saved: ["Special", "Coming soon", "Top seller", "New release"][i / 5].into(),
                    ..Default::default()
                })
                .collect();
        }),
        ("friends", View::Friends, rows),
        ("downloads", View::Downloads, |ui| {
            ui.rows = ui
                .catalog
                .iter()
                .take(4)
                .enumerate()
                .map(|(i, g)| Row {
                    title: g.title.clone(),
                    detail: [
                        "42%  ·  12.3 MB/s  ·  4 min left",
                        "Waiting for its turn",
                        "Not started",
                        "Done",
                    ][i]
                        .into(),
                    key: ["active", "queued", "stopped", "done"][i].into(),
                    saved: [
                        "8000000000 11500000000 0",
                        "0 5900000000 0",
                        "0 3400000000 0",
                        "18600000000 18600000000 1765833000",
                    ][i]
                        .into(),
                    active: i == 0,
                    time: [42, 0, 0, 100][i],
                    app: g.id,
                    ..Default::default()
                })
                .collect();
            ui.rows.push(Row {
                key: "overview".into(),
                saved: "9300000 14200000 10100000 411".into(),
                ..Default::default()
            });
        }),
        ("downloads-empty", View::Downloads, none),
        ("profile", View::Profile, |ui| {
            ui.steam = true;
            let row = Row {
                title: "Player".into(),
                detail: "Online".into(),
                time: 123456789,
                saved: "player".into(),
                ..Default::default()
            };
            ui.rows = vec![row]
        }),
        ("game-stuff", View::Game(ui.catalog[0].id), |ui| {
            ui.game_tab = 1;
            ui.rows = vec![Row {
                key: "achievements".into(),
                title: "40".into(),
                time: 7,
                ..Default::default()
            }]
        }),
        ("game-info", View::Game(ui.catalog[0].id), |ui| {
            (ui.steam, ui.game_tab) = (true, 3);
            ui.rows = sample_facts()
        }),
        ("game-ways", View::Game(ui.catalog[0].id), |ui| {
            ui.ways_open = true
        }),
        ("store-item", View::StoreItem(10), |ui| {
            ui.steam = true;
            ui.rows = sample_facts()
        }),
        ("store-item-end", View::StoreItem(10), |ui| {
            ui.steam = true;
            ui.rows = sample_facts();
            (ui.scroll, ui.scroll_target) = (9999., 9999.)
        }),
        ("news", View::News, none),
        ("article", View::Article(1), none),
        ("notifications", View::Notifications, |ui| {
            let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
            ui.rows = [
                (
                    "friend",
                    "Alex wants to be your friend",
                    "Answer on your PC or phone",
                ),
                ("sale", "4 games of your wishlist are on sale", ""),
                ("item", "New item in your inventory", "Sample Game"),
                ("other", "Steam Support has answered", ""),
            ]
            .iter()
            .enumerate()
            .map(|(i, (kind, t, d))| Row {
                title: (*t).into(),
                detail: (*d).into(),
                saved: (*kind).into(),
                active: i < 2,
                time: now - 90_000 * i as u64 - 700,
                ..Default::default()
            })
            .collect()
        }),
        ("media", View::Shots, none),
        ("wifi", View::Wifi, |ui| {
            ui.rows = ["Home", "Guest", "Office"]
                .iter()
                .enumerate()
                .map(|(i, n)| Row {
                    title: (*n).into(),
                    detail: if i == 0 {
                        "WPA2  ·  82%".into()
                    } else {
                        "WPA2  ·  54%".into()
                    },
                    key: (*n).into(),
                    active: i == 0,
                    saved: if i < 2 { "id".into() } else { String::new() },
                    ..Default::default()
                })
                .collect()
        }),
        ("bluetooth", View::Blue, |ui| {
            ui.rows = [
                ("Headphones", "Connected", "paired"),
                ("Gamepad", "Paired", "paired"),
                ("Keyboard", "New", ""),
            ]
            .iter()
            .enumerate()
            .map(|(i, (t, d, s))| Row {
                title: (*t).into(),
                detail: (*d).into(),
                key: "x".into(),
                saved: (*s).into(),
                active: i == 0,
                ..Default::default()
            })
            .collect()
        }),
        ("password", View::Wifi, |ui| {
            let secret = crate::tasks::Secret("correct horse".into());
            ui.join = Some(crate::ui::Join {
                ssid: "Guest".into(),
                secret,
                ..Default::default()
            })
        }),
        ("password-symbols", View::Wifi, |ui| {
            let secret = crate::tasks::Secret("short".into());
            ui.join = Some(crate::ui::Join {
                ssid: "Guest".into(),
                secret,
                shown: true,
                ..Default::default()
            });
            ui.symbols = true
        }),
        ("glance", View::Library, |ui| ui.glance = true),
        ("collections", View::Library, |ui| {
            ui.collections = ["Favorites", "To play", "Co-op"]
                .iter()
                .map(|n| (n.to_string(), vec![10]))
                .collect();
            ui.library_sets = true
        }),
        ("install", View::Home, |ui| {
            ui.ask = Some(crate::tasks::Ask {
            title: "Install Sample Game?".into(),
            text: "It needs 1.5 GB of the 87 GB free on the headset. Many PC games do not run on the headset itself yet.".into(),
            yes: "Install", danger: false, task: crate::tasks::Task::Install(10),
        })
        }),
        ("performance", View::Performance, none),
        ("power", View::Power, none),
        ("vr-general", View::VrSettings, |ui| ui.vr_sample(false)),
        ("vr-general-advanced", View::VrSettings, |ui| {
            ui.vr_sample(true)
        }),
        ("vr-startup", View::VrSettings, |ui| {
            ui.vr_page = 6;
            ui.vr_sample(true)
        }),
        ("vr-developer", View::VrSettings, |ui| {
            ui.vr_page = 7;
            ui.vr_sample(true)
        }),
        ("vr-developer-keep", View::VrSettings, |ui| {
            ui.vr_page = 7;
            ui.dev_vr = true;
            ui.vr_sample(true)
        }),
        ("vr-section", View::VrSection(0), |ui| ui.vr_sample(true)),
        ("vr-driver", View::VrSection(3), |ui| {
            ui.vr_internals = true;
            ui.vr_sample(true)
        }),
        ("remote", View::Link, none),
        ("remote-pick", View::Link, |ui| ui.picking = true),
        ("hover", View::Library, none),
        ("remote-live", View::Link, |ui| ui.stream_active = true),
        ("remote-vr", View::Link, |ui| {
            ui.stream_active = true;
            ui.vr_stream_active = true
        }),
        ("menu", View::Home, |ui| ui.menu = true),
        ("rail-peek", View::Home, none),
        ("warning", View::Home, |ui| ui.warning = true),
    ]
}

#[test]
#[ignore]
fn preview() {
    Panel::load_style();
    let mut px = vec![0u8; memory::BYTES];
    let mut total = 0.;
    for (name, view, setup) in pages(&sample()) {
        let mut ui = sample();
        ui.view = view;
        setup(&mut ui);
        let t = Instant::now();
        assert!(ui.paint(&mut px));
        let cold = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now();
        crate::art::wait(&mut ui.covers);
        let covers = t.elapsed().as_secs_f64() * 1e3;
        if name == "rail-peek" {
            ui.hover = ui.hit(40., H as f32 - 201.).map(|v| v.0);
        }
        if name == "hover" {
            ui.hover = ui.hit(300., H as f32 - 201.).map(|v| v.0);
        }
        assert!(ui.paint(&mut px));
        let t = Instant::now();
        for _ in 0..20 {
            assert!(ui.paint(&mut px));
        }
        let warm = t.elapsed().as_secs_f64() * 1e3 / 20.;
        total += warm;
        println!("{name:18} first {cold:7.2} ms   pictures {covers:7.2} ms   again {warm:6.2} ms");
        save(&mut px, name);
    }
    println!("sum {total:.1} ms");
}
