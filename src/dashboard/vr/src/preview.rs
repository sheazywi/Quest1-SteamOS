//! Every page drawn to PNG, and timed, outside the headset's display:
//!   Q1_PREVIEW_DIR=/tmp/pages cargo test --lib preview -- --ignored --nocapture
//! It shows the Steam library under $HOME when there is one (covers, titles), placeholders otherwise. The same test
//! binary built for arm64 times the pages on the headset's CPU (docs/desktop.md).
use super::*;
use crate::ui::{Panel, Row, View};
use std::ffi::{CString, c_char, c_void};

#[link(name = "cairo")]
unsafe extern "C" {
    fn cairo_image_surface_create_for_data(p: *mut u8, f: i32, w: i32, h: i32, s: i32) -> *mut c_void;
    fn cairo_surface_write_to_png(s: *mut c_void, path: *const c_char) -> i32;
    fn cairo_surface_destroy(s: *mut c_void);
}

fn save(px: &mut [u8], name: &str) {
    let dir = std::env::var("Q1_PREVIEW_DIR").unwrap_or_else(|_| "target/preview".into());
    std::fs::create_dir_all(&dir).unwrap();
    let path = CString::new(format!("{dir}/{name}.png")).unwrap();
    unsafe {
        let s = cairo_image_surface_create_for_data(px.as_mut_ptr(), 0, W as i32, H as i32, W as i32 * 4);
        assert_eq!(cairo_surface_write_to_png(s, path.as_ptr()), 0);
        cairo_surface_destroy(s);
    }
}

fn sample() -> Panel {
    let mut ui = Panel::default();
    let row = |t: &str, d: &str, active| Row { title: t.into(), detail: d.into(), key: String::new(), active };
    ui.catalog = library::load(&[]);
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
            title: ["Patch notes 1.4", "Winter event is live", "Hotfix", "New season", "Roadmap", "Demo"][i].into(),
            summary: "Fixes, balance changes and a new map. ".repeat(14),
            time: 1_700_000_000,
        });
    }
    let playing = ui.catalog[1].title.clone();
    ui.home_friends = vec![
        row("Alex", &playing, true),
        row("Sam", "Online", true),
        row("Robin", "Away", true),
        row("Charlie", "Offline", false),
        row("Jordan", "Offline", false),
        row("Taylor", "Offline", false),
    ];
    ui.home_recommended = (0..10).map(|i| row(&format!("Featured {i}"), "-40%  ·  $11.99", i % 2 == 0)).collect();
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
    ui
}

type Setup = fn(&mut Panel);
fn pages(ui: &Panel) -> Vec<(&'static str, View, Setup)> {
    let none: Setup = |_| ();
    let rows: Setup = |ui| ui.rows = ui.home_friends.clone();
    vec![
        ("home", View::Home, none),
        ("home-friends", View::Home, |ui| ui.home_tab = 1),
        ("home-recommended", View::Home, |ui| ui.home_tab = 2),
        ("library", View::Library, none),
        ("pc", View::Pc, none),
        ("search", View::Search, none),
        ("game", View::Game(ui.catalog[0].id), none),
        ("settings", View::Controls, none),
        ("store", View::Store, |ui| ui.rows = ui.home_recommended.clone()),
        ("friends", View::Friends, rows),
        ("downloads", View::Downloads, |ui| {
            ui.rows = ui.catalog.iter().take(4).enumerate().map(|(i, g)| Row {
                title: g.title.clone(),
                detail: if i == 0 { "42%".into() } else { "Queued".into() },
                ..Default::default()
            }).collect()
        }),
        ("news", View::News, none),
        ("article", View::Article(1), none),
        ("notifications", View::Notifications, rows),
        ("media", View::Shots, none),
        ("wifi", View::Wifi, |ui| {
            ui.rows = ["Home", "Guest", "Office"].iter().enumerate().map(|(i, n)| Row {
                title: (*n).into(),
                detail: if i == 0 { "WPA2  ·  82%".into() } else { "WPA2  ·  54%".into() },
                key: (*n).into(),
                active: i == 0,
            }).collect()
        }),
        ("bluetooth", View::Blue, none),
        ("performance", View::Performance, none),
        ("power", View::Power, none),
        ("remote", View::Link, none),
        ("remote-pick", View::Link, |ui| ui.picking = true),
        ("hover", View::Library, none),
        ("remote-live", View::Link, |ui| ui.stream_active = true),
        ("remote-vr", View::Link, |ui| {
            ui.stream_active = true;
            ui.vr_stream_active = true
        }),
        ("menu", View::Home, |ui| ui.menu = true),
        ("warning", View::Home, |ui| ui.warning = true),
    ]
}

#[test]
#[ignore]
fn preview() {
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
