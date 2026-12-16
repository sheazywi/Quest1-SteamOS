# Handover: the Rust dashboard (q1-panel)

Written 2026-12-16 by Claude, for whoever works on the dashboard next. The dated log of every change is in
[desktop.md](desktop.md); the headset's safety rules are in [AGENTS.md](../AGENTS.md) and come first.

## What it is

The dashboard you see in the headset, rewritten so SteamVR's own web dashboard is not needed. One 1024x608 picture,
drawn on the CPU with Cairo, shown through OpenVR overlays. It runs on the headset as `quest1-home.service`
(`/usr/local/lib/q1-panel`), next to `q1-ui` (`/usr/local/bin/q1-ui`), which answers questions about Steam.

| Part | Where | Does |
| --- | --- | --- |
| Panel (Rust static lib `q1-panel`) | `src/dashboard/vr/src` | state, pages, drawing, input |
| Bridge (C++) | `src/dashboard/vr/bridge.cpp` | OpenVR overlays, events, linked with the lib into one program |
| Shared device code (Rust) | `src/dashboard/src` | games, updates, system actions |
| Steam helper `q1-ui` (Rust) | `src/ui-services` | talks to the running Steam client, prints JSON |
| Developer switch | `device/holo-dev-vr.sh` | "Keep VR running" (VR Settings > Developer) |

In the panel: `lib.rs` is the loop and the command handlers, `ui.rs` the state and `Command` list, `ui/pen.rs` the
drawing calls (raw Cairo FFI), `ui/chrome.rs` the rail and dock, `ui/home.rs`, `ui/pages.rs`, `ui/games.rs`,
`ui/settings.rs`, `ui/steam_settings.rs`, `ui/vr_settings.rs` the pages, `ui/fetch.rs` the data.

`bridge.cpp` cuts the one picture into windows: the page `{76,0,948,542}`, the rail `{4,38,66,500}` and the dock
`{112,552,860,50}`, plus a grab bar. A change of layout must keep these rectangles in step with the drawing.

A widget is drawn and made clickable in the same place: `zone(rect, command)` registers the target and returns
whether it is hovered. `find` takes the first target that contains the point.

## How the look was copied

Two references, both from Pier:

1. A local web copy of Steam's dashboard, served on the PC at `http://127.0.0.1:8787/steamui/index.html?IN_CLIENT=1`.
   It is not part of this repository and Claude did not set it up.
2. Screenshots of that copy, and pictures of SteamVR's own dashboard (for the dock and the rail).

The method, page by page:

1. Open the web copy in a browser pane. Each window is an iframe (`VR_uid*` is the page, others are the bar and the
   main menu). Read positions, sizes, colours and strings with `getBoundingClientRect()` and `getComputedStyle()`.
2. For pictures, crop the region and sample pixel colours with Python (Pillow).
3. Redraw it in Rust with those numbers.
4. Render the page to a PNG on the PC (below), look at it next to the reference, correct, repeat.
5. Install on the headset and check the logs.

No Valve or Meta CSS, JavaScript, fonts, icons or images are in the repository (AGENTS.md, section 3). Since
2026-12-16 the panel ("Orbit") asks the user's own installed Steam and SteamVR for them **at run time**: `q1-ui fonts`
pipes Steam's four Motiva Sans faces into the panel's memory (`ui/fonts.rs`), and `ui/icons.rs` reads named vector
icons from `steamui/sp.js` and SteamVR's dashboard SVGs. Nothing of theirs is written to disk. After a client update a
glyph that no longer resolves falls back on its own.

**Fallback icons** (previews, or a name that no longer resolves) come from Google's Material Icons and two of Material Design Icons (both Apache 2.0, licences in
`src/ui/icons/`). `tools/gen_icons.py` downloads the SVGs and turns them into Cairo path operations
(`ui/material_icons.rs`). A few marks are drawn by hand in `ui/pen.rs`. To add one: add a line in `gen_icons.py`,
run it, add the `Icon` variant and its arm in `material()`.

## Where the data comes from

| Data | Source |
| --- | --- |
| Downloads, friends, notifications, profile, Steam settings, game and store details, streaming | `q1-ui <verb>`, which evaluates JavaScript in the Steam client over its local debugging port (CDP on `127.0.0.1:8080`) and prints JSON |
| Installed games, updates | Steam's `appmanifest_*.acf` files |
| Store shelves | `https://store.steampowered.com/api/featuredcategories` (public, no key) |
| Covers, avatars | Steam's public image hosts (`*.steamstatic.com`, allow-listed in `ui/fetch.rs`) |
| VR Settings | SteamVR's `default.vrsettings`, read on the headset; values read and written through `IVRSettings` |

No API key or account secret is used or stored. Pictures are decoded on their own threads (`art.rs`): decoding
while drawing froze the panel for 300 ms and more.

Steam's internal JavaScript names are not a stable API. After a Steam update, check `q1-ui` first.

## Tools used

- Claude Code (desktop app) wrote the code, with its built-in browser pane for reading the web copy.
- Rust (edition 2024) with two crates, `ash` (Vulkan) and `serde_json`; Cairo and TurboJPEG from the system; C++17 for
  the bridge; OpenVR headers from the headset's SteamVR.
- WSL (Debian) with `aarch64-linux-gnu-gcc` for the cross-builds, Python with Pillow on the PC.
- `tools/qsh.py`: commands and file copies over the headset's telnet on the USB network (sshd may be off).

## Build, look, install

Run these in WSL from the repository.

```sh
# tests
cd src/dashboard/vr && cargo test --lib
# every page as a PNG, with invented sample data (preview.rs)
Q1_PREVIEW_DIR=/tmp/pages cargo test --lib preview -- --ignored
# q1-ui's tests
cd src/ui-services && cargo test
# arm64 builds (in each of the two folders)
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
  cargo build --release --target aarch64-unknown-linux-gnu
```

The C++ bridge is compiled **on the headset**, which has the OpenVR headers. To install:

1. Check nobody is wearing it, no Steam Link stream runs and `/run/q1-user-testing` does not exist.
2. Copy `bridge.cpp`, `libq1_panel.a` and `q1-ui` to a folder under `/var/tmp` with `tools/qsh.py --put`.
3. On the headset:

```sh
g++ -std=c++17 -O2 -s -Wl,--gc-sections -I/opt/steamvr/tools/hellovr_vulkan_linux/src/openvr/headers \
  bridge.cpp libq1_panel.a -L/opt/steamvr/bin/linuxarm64 -Wl,-rpath,/opt/steamvr/bin/linuxarm64 \
  -l:libopenvr_api.so -lvulkan -l:libcairo.so.2 -l:libfreetype.so.6 -l:libturbojpeg.so.0 -lpthread -ldl -lm -o q1-panel
```

4. Keep a copy of the two installed files, install each as `X.new` then `mv`, and restart only the dashboard:
   `sh /root/q1restart.sh <who> "<what>" systemctl restart quest1-home.service`.
5. Check `systemctl is-active quest1-home steam monado`, `NRestarts`, `journalctl -u quest1-home` and `MemAvailable`.

## Traps met

- Python on Windows writes CRLF: read and write bytes, or scripts break on the headset.
- Git Bash rewrites `/paths`: set `MSYS_NO_PATHCONV=1`.
- The headset not showing on USB ("Device Descriptor Request Failed") was fixed by changing the cable to USB-C.
- A build and passing tests say nothing about the lenses. Layout was checked in previews, not by wearing it.

## State and what is left

- Code is on the branch `dashboard/rust-steam-home` (last dashboard commit `3a227d5`). No pull request. That commit
  is also on the local `passthrough-depth` branch, where other work continues.
- Installed on the development headset on 2026-12-15; the settings write-back build on 2026-12-16 (backups in
  `/var/tmp/q1dash`). **Nobody has yet reported how it looks on the lenses.**
- Game Recording's red low-disk warning is not reproduced.
- ~~With no Wi-Fi network listed, the Internet page shows the empty state and hides its advanced rows.~~ Fixed 2026-12-16: `wifi-empty` preview keeps the header, the note and the advanced rows.
- Steam's settings pages now write back through `q1-ui set <key> <value> [kind]` (switches, menu sheets, sliders,
  text fields, voice, community/friend keys, `enable_remote_play`, `bSingleWindowMode`, `_toasts`); verified in the
  unit tests, previews and on the headset (2026-12-16: `q1-ui set accessibility_minimum_font_size` round-trip). Rows with no setting key found are still
  display-only: keyboard theme, haptics and initial locations, microphone test/hotkey/copy logs, the Store/Personal/
  Wishlist notification menus, and informational buttons (Offline Mode, HTTP Proxy, Delete Web Browser Data,
  Manage/Add).
- Steam's dashboard icons are Valve's own inline SVGs in `steamui/sp.js` (module 69385); per the repo rule none of
  their path data is copied. The open pack icons are mapped to the closest matches by Steam's settings tab in
  `tools/gen_icons.py` (Library -> MDI view-grid, Storage -> MDI harddisk, Cloud -> MDI cloud-sync, Game Recording ->
  MDI record-rec, Family -> Material family_restroom, Store -> Material shopping_cart, Power -> Material bolt).
- News labels, favourites, calendar days and the activity feed of the web copy have no data source in the panel.
