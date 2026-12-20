# Desktop mode

## 2026-12-14 — Account, a game's page, a game's store page, and Steam's values

The first three follow the user's captures of Big Picture on a desktop: their structure and order are copied, the sizes
are the panel's own (by eye; the captures are another, 1920-wide, screen). The panel changes nothing on the account and
never buys: those buttons open Steam.

- **Account** (the rail's avatar): header card with View Profile, Your Status, Do Not Disturb, Add Funds / Privacy
  Settings / Account Details, friend code (the 32-bit account id), account name with Sign Out and Change Account.
  `q1-ui profile`.
- **A game's page**: art, a bar with the play button (the other ways and install/uninstall behind its caret), space
  required, last played, play time and controller, then ACTIVITY (friends playing it now, its news), YOUR STUFF
  (achievements, screenshots), COMMUNITY (web content: Steam's) and GAME INFO (description, developer, publisher,
  franchise, release date, Store Page and Steam's other pages). `q1-ui game <id>`. Not there: friends who played it
  before, trading cards, DLC, your review.
- **A game's store page** (store cards and Store Page open it): picture and description, a screenshot in the trailer's
  place, review summary, developer, publisher, date, tags, purchase options and the wishlist button. `q1-ui store <id>`
  asks Steam's own `StoreBrowse.GetItems` through its page. Customer reviews, DLC list, events and "more like this" are
  not there.
- **Store front**: the panel's own, under Steam's four-button browser bar, still from
  `store.steampowered.com/api/featuredcategories` (`StoreQuery.Query` not tried).
- **Steam's settings pages** show the values Steam holds (`q1-ui settings`, read only). Voice output device, download
  region, update timing, the voice transmission, chat flashing and recording choices and the rows with no key found stay
  empty: their numbers' meaning was not confirmed in Steam's page.

Checked with `cargo test --lib` (55 passed, 2 ignored), `ui-services` tests and preview renders; the reads were run on
the headset, read only.

## 2026-12-14 — Settings in Steam's frame

Measured on the web dashboard's settings at 1024x608: a 240 px list on `#2b2d33`, 42 px an entry at 16 px
(`#b8bcbf`), lines between the groups, the current one a blue fade with a 2 px edge; the page on `#1a1c21`, its
22 px title at y 64, cards from x 343 to 997 in `#23262e`, 64 high and 6 apart; menus 250x40 and buttons in
`#3d4450`; 38x20 switches.

The list is Steam's 22 pages in its order, then the headset's own (Room, Panel & Screen, Bluetooth, Performance,
Power). It scrolls on its own under the laser. Six of Steam's pages have the panel's settings (System, Internet,
Display, Audio, Controller, Remote Play) and keep the panel's wording. The other sixteen have Steam's sections and
rows in Steam's words (read from the web dashboard's tabs; Storage lists drives and has none), each control drawn
dim and empty, under a card that says these are changed in Steam's own dashboard. Reading them needs Steam's client
API, which is still to do. Long descriptions are shortened to one line. The list's icons are the panel's own.

Sliders are Steam's: a 6 px track (white at 15 %), blue to a 24 px white knob, the value before the track. Text
sizes are Noto's equivalents, matched by ink width: Steam's 16 px card title is Noto 15 (95 px against 96), its
12 px description Noto 11 (236 against 238).

| what | web page | preview |
| --- | --- | --- |
| page title ink | 343,69,419,88 ("System") | 343,71,422,90 |
| first entry ink | 140,50,299,71 | 139,50,299,71 |
| "Display" entry ink | 140,197,191,211 | 140,197,194,213 |
| first divider | 101,174,290,174 | 101,174,290,174 |

## 2026-12-14 — Downloads, Media and the chat

Downloads is laid out as the web dashboard's (1024x608): the download under way in the top 240 px, a 1 px line
(white at 10 %), then "Up Next" (the count in `#8b929a` and a 2 px rule) and, as on the headset, "Scheduled" and "Completed" under
their own headings. Steam's "Auto-updates enabled" at the right of the rule is left out: the panel does not read
that setting.

Media: with no screenshots, Steam's grey card and heading, with a sentence of our own under it (Steam's names a
button to press, which the Quest does not have; it also offers game recordings, left out); with some, three columns edge to edge as on the headset, without a header.

The Friends page drew a chat history it did not have: two fixed dates, an invitation and "is playing". It now says
that messages are read in Steam's chat. Its layout then
follows the headset capture: a 260 px list under the heading and three icon tabs (All, Online, Playing), rows of 40 px
with a 31 px avatar and its status bar, the chosen friend's header with two buttons that open Steam's chat, and the
"Hold Y to send a quick message" bar along the foot. Positions are by eye: the capture is a curved panel seen at an angle. The Online tab borrows the bell glyph: the panel has no presence icon yet.

The pages' own buttons (Refresh, Reset this page, Pause All, Cancel...) had been painted before the top bar, so under
it: unseen, yet clickable. The bar now draws them, and the search field ends where they start (test
`a_pages_buttons_are_in_the_top_bar_and_not_under_the_search_field`).

Every avatar now carries Steam's status bar down its right side (3 px) instead of a dot.

Store is a web page in Steam (and "not available" on the headset over Steam Link) and does not render in the browser, so
it, News and Notifications keep their layout.

Ink boxes, the web page's against the preview's (x0, y0, x1, y1):

| what | web page | preview |
| --- | --- | --- |
| Downloads "Up Next" | 101,262,178,280 | 101,261,179,281 |
| Downloads empty line | 104,294,368,308 | 104,294,360,309 |
| Media heading | 207,91,894,141 | 215,89,885,143 |
| Search first picture | 103,104,271,182 | 103,104,271,182 |
| Search "In library" | 103,192,200,207 | 104,192,201,205 |

A Library cover is a little dim (`brightness(0.9)`) until pointed at, then 141x212 with a deeper shadow and no name
written on it. The blue bar the web page puts across every cover is its download bar, full because the browser
shim says so: the headset's covers have none, so Home's covers lost theirs too.

## 2026-12-14 — Search

The top bar's field turns white with what is typed and a black disc to clear it. Under it, Steam's strip (All,
Library, Friends, Store, Tools, with counts) and the games' wide art, 169x79 every 181.4 px, rows 140 apart from
y 104, "In library" under each: measured on the web dashboard's search for "de". The panel's own keyboard takes the
lower half, so one row and part of a second show at once; the rest scrolls. Store has no search here (a button opens
the Store page) and Tools is always empty.

A game's own page is not ported: the web page's never gets past its loading spinner in the browser, and none of the
headset screenshots shows one. A second try, routing the browser's main window to a game, spins the same way.

## 2026-12-14 — The Library's strip, radio row and grid

Same method as Home (below), on the web dashboard's Library, and the same tab strip in the code.

| element | measured | checked in the preview against the web page |
| --- | --- | --- |
| tab strip | docked under the top bar, tabs at y 52; a count in `#8b929a` 8 px after each word | chevrons on the same pixels |
| radio row | y 98, 40 high, 107 + 109 + 107 wide, radius 20, 2 px `#282c2f`; the chosen segment white, 14 px bold black | ink x 388-710, y 98-137 in both |
| grid | from y 162; 134x201 covers, 5 columns 186.2 apart from x 111, rows 243 apart, first at y 170 | by eye |
| sort and filter | a translucent block, 40 px buttons, 12 px bold uppercase; raised here above the panel's dock | by eye |

Steam's Library has All games, Installed and Non-Steam (the headset's also Favorites, Collections and Soundtracks);
the panel keeps its own four (All games, Installed, PC games, Recent) and Collections, which its data can fill. The
grid has 5 columns, as the web page's DOM. `cargo test --lib`: 45 passed. Not checked on the headset.

## 2026-12-14 — Home's tabs: one page going up and down, as Steam's

The first milestone of copying Steam's VR dashboard one to one. Measured on the web dashboard at 1024x608 (Chrome
DevTools Protocol, read only; no Valve file is in the repository).

Home is one vertical page, not a fixed screen. The recent games come first, then a 58 px strip of tabs, then the
tab's body. The stick takes the page up; the strip stops under the top bar and the body goes on under it. Sideways
turns one row at a time (the recent games, the tab's row, the library picks): the one under the laser, else the
first that can turn. The strip's chevrons step one tab back or on, as they do on Steam's page.

| element | measured | checked in the preview |
| --- | --- | --- |
| tab pills | 34 high, radius 17, 2 apart; 114, 134 (88 without the friends' badge) and 134 wide; 12 px bold uppercase, tracked 0.5 px | pill at x 380-493, y 389-422 in both pictures |
| tab words | What's New, Friends, Recommended | ink at x 380-493, 512-567, 602-702 (reference 603-703) |
| chevrons | 32x32 at x 103 and 965, `#8b929a` | ink within 1 px on each side |
| active pill | `#31353a` (white at 15 % over the page) | same value sampled at (386, 405) |
| badge | 46x22, radius 11, `#59bf40` on the chosen tab, `#236c39` otherwise, 16 px people glyph and the count | by eye |
| Friends body | heading 18 px, cards 378x152 every 388 px, art 86x129, `rgba(172,178,201,0.14)`; "Activity" and its dashed banner 895x80 | by eye: the web page's own Friends body crashes in the browser shim |
| hover | a tab takes the chosen tab's pill; a player card lights only the friend's chip, `rgba(103,137,161,0.2)` (pointer moved over them in the browser) | by eye |
| headings | 18 px / 500; drawn as Noto 17 px struck twice 0.4 px apart, the same ink width as the web page's | "3 friends are playing now" 200 px wide there |
| What's New cards | 211 wide every 228 px, date above, 42 px caption: from the headset screenshot, not measured | by eye |
| Recommended body | calendar 304 high, Discovery Queue 895x150 (22 px title, 19 px text), then "Play next from your library" | by eye |

Two traps in the captures. The web page's Recent Games crashes when a tab is chosen, and the 176 px error box that
replaces it moves everything up: only the offsets from the strip's top are good in those pictures. And the headset's
dashboard has things the web one does not show (a Favorites row, the calendar's columns, a blue dot after What's
New), so those come from screenshots of the headset, not from measurements.

What the panel does not know, and so differs: the Favorites row lists the first friends of the list, not the ones
marked as favourites; the calendar's columns are the store's featured games without days; the activity feed is always
the empty one. "Play next" shows the unplayed games of the library.

Checked: `cargo test --lib` 45 passed, 2 ignored (WSL), and the preview pictures. Not checked: on the headset.

## 2026-12-14 — The panel's colours and layout from Steam's own stylesheets

The panel is being brought closer to SteamOS's own VR Dashboard, whose web version is served at
`http://127.0.0.1:8787/steamui/index.html?IN_CLIENT=1` (a React bundle: the HTML is only the shell and a
`<link>` to `css/library.css`; the token sheet is `css/sp.css`, 711 custom properties). Both were fetched
read-only into a scratch folder and only numbers were extracted; no Valve file is in the repository.

Measured tokens (`sp.css`, `--color-greyneutral-1..12`, `--radius-*`, `--spacing-*`, text ramp):

- Surfaces: `#0e141b` page (greyn-2), `#171d25` raised panel (greyn-4), `#1d1f23` row (greyn-5), `#23262e`
  control/border (greyn-6), `#2d323d` hover/pressed (greyn-7).
- Text: `#f1f2f3` title, `#acb2b8` body, `#636b74` note; Steam blue `#1a9fff`, friend green `#59bf40`, play
  green `#4c9a2a`.
- Radii: 2 px (`--radius-sm`) on covers and controls, 9999 px only for true pills. Spacing scale 4/8/12/16/24/32/40/48/64.
- Font stack `"Motiva Sans", Twemoji, "Noto Sans", Helvetica, sans-serif`; Motiva Sans is not on the headset, so the
  closest installed sans is used and text width matched by size/letter-spacing.

What changed in the panel (`src/dashboard/vr/src/ui/`):

- Chrome: detached left rail (`RAIL_X 6`, `RAIL_Y 72`, `RAIL_W 46`) with its expanded menu, a `<- Back | Search`
  top bar (`TOPBAR_H 38`), sharp main surface (`MAIN_X 62`, `SURFACE 542`, 2 px corners, 1 px border), dock
  `860x50` at `DOCK_Y 552`.
- Home: `Recent Games` hero and cover row, centred `WHAT'S NEW / FRIENDS / RECOMMENDED` pills with badge and `< >`.
- Library: centred count tabs, white-active `ALL | VR | NON-VR` pill, bottom-right `ALPHABETICAL | FILTER`.
- Friends & Chat: flush dark left pane, 42 px rows, chat thread with centred date rules and activity lines, a
  composer field and a `Chat` button only when Steam can open. The thread draws what the panel knows (the
  invitation and the current game); the two date rules are the reference's.
- Settings / VR Settings: flush sidebar with a blue gradient on the active item and group dividers, page title and
  Title-Case group headers, flat borderless rows, pill toggles on Steam pages and `Off | On` segmented switches on VR
  pages. Store, Media, Downloads (`UP NEXT`), Notifications, News, My PC, picker and glance popups restyled to the
  same 2 px/bordered look.

A bug the tests caught: the Friends composer registered a `Steam` hit target even when Steam could not open
(`ui.steam == false`); it now only does when Steam is available.

Checked: `cargo test --lib` 42 passed, 2 ignored (WSL). Off-headset preview (`preview-v3`) renders every page,
`sum 38.5 ms` for all pages on the x86_64 host. Cross-built for `aarch64-unknown-linux-gnu`, linked with
`-Wl,-rpath,/opt/steamvr/bin/linuxarm64` (RUNPATH verified with `readelf -d`), installed atomically with a backup,
`quest1-home.service` active, ~1352 MB MemAvailable after the last start. Not checked: the new look through the
lenses on a worn headset (spacing/legibility) and opening via STEAM inside a live Steam Link VR session.

### Measured from the web dashboard's DOM (headless Chrome, 1024x608)

The page is a shell with iframes; the content frame (`title="SteamVR"`, 948x608 at x=76) and the rail frame
(`...mainmenu`) were dumped with `getComputedStyle` + `getBoundingClientRect` through the Chrome DevTools Protocol
(a 40-line Node script in a scratch folder, read-only: no Valve file in the repo). What that gave, and what the panel
now uses:

| element | measured | where |
| --- | --- | --- |
| rail column | 76 px wide, `#0e141b`; rail box 54 wide at (22, 88), 54 px per cell, radius 6, `#0e141b` at 85 % | `RAIL_X/Y/W`, `chrome.rs` |
| active rail cell | white 59x59 block, radius 8, glyph `#3d4450`; others `#8b929a` at 20 px | `rail()` |
| avatar | 26 px in the rail's last cell | `rail()` |
| top bar | 40 px, `#04070a`; Back 108 px block, 24 px arrow, label 16 px `#8b929a`; search field fills the rest, glyph 18 px, italic placeholder 16 px | `header()` |
| main surface | `#090e13` (page darkened by the art backdrop), content inset 26.5 px | `draw()`, `LEFT/RIGHT` |
| Home | "Recent Games" 22 px bold `#ffffff` at y 64; row at y 108, height 253; first card 442x253 (430x201 art), others 146 wide (134x201), 3 px Steam-blue underline on the art | `home.rs` |
| Home meta | title 16 px `#ffffff`; `▶ LAST TWO WEEKS: 6 HRS` 12 px bold tracked 0.5 px, white at 50 % | `home.rs` |
| Home tabs | 12 px bold uppercase tracked 0.5 px, y 391; active pill 28 high `#303439`; others plain white text; chevrons at both edges | `home.rs` |
| tokens | `PILL_ON #303439`, `SURFACE2 #090e13`, `TOPBAR #04070a`, `MUTED #8b929a`, `BODY #dcdee0`; off-palette constants replaced (dock `#0e141b`, raised `#23262e`, borders `#23262e`) | `pen.rs`, `chrome.rs`, `kit.rs`, `pages.rs`, `settings.rs` |

Behaviour: the tabs no longer carry a separate "SEE ALL" button (the DOM has none; the right chevron turns the row),
so `Go(View::News)` is no longer offered from Home; news articles still open from the cards. Tests that pinned old
pixel positions now look up the target the panel painted and tap its centre, so layout corrections do not fail
the suite.

Checked again after this pass: `cargo test --lib` 42 passed, 2 ignored; preview `preview-v6` rendered all pages;
release cross-built and deployed to the headset (`RUNPATH /opt/steamvr/bin/linuxarm64`, `quest1-home.service`
active, ~1350 MB MemAvailable). Still not checked: worn legibility, and the page on the headset in a live stream.

## 2026-12-12 — Native Quest Dashboard

Open **Quick Access → Oculus Quest → Open Quest Dashboard**, or use the
Quest Dashboard desktop entry. The default launcher now chooses the Rust
OpenVR panel. `q1-dashboard --desktop` selects the older GPUI client when
installed. The native app is a separate dashboard tab. Steam still handles
authentication, Store, Friends, downloads, Steam Link and the system overlay.

`src/dashboard/vr` builds a Rust static library. The C++ bridge calls the
OpenVR SDK. The CPU draws with Cairo into a mapped Vulkan buffer. The Rust
renderer transfers either the full 1024×608 surface or its first 144 rows
for header changes. One coherent buffer and one mutable-format GPU image
share an 8 MiB allocation budget. Decoded artwork has a separate 3 MiB
cache. These limits exclude driver allocations and temporary decoding.
Hidden panels stop drawing and exit after ten seconds without a pending
action. Link against Cairo and TurboJPEG. The native image build
uses Cargo or accepts an absolute ARM64 archive path in `Q1_PANEL_LIB`.

Home uses local Steam art, news entries and play history. Missing art
falls back to the game name. Library search uses the on-panel keyboard.
The app never uploads artwork. A single local profile can supply cached
history if Steam's live library is unavailable. Multiple profiles disable
that fallback. PC games always require a live Steam session.

Ten Linux tests covered drawing, input, memory limits and parsing. A first
Vulkan pilot on Quest used 4,864 KiB for frame allocations and 15,777 KiB
process PSS at five seconds with displays off. It needed the test timeout
because SteamVR still considered the panel visible. The installed build
also checks the display-off flag. The pilot predates the library and art
cache. It is not a measurement of the final app or of worn performance.

The first full build exited with SIGSEGV while closing the panel. Shutting
down OpenVR while its Vulkan device is still alive fixed both repeat tests
on the Quest. The installed launcher exited cleanly after the idle timeout
and used 16,213 KiB PSS at five seconds with the displays off. A separate
offscreen test drew Home, Library, PC games, Controls and Search, loaded
five sampled covers and read 64 cached news entries. Worn visual stability
and controller aiming still need a human check.

## 2026-12-12 — The SteamOS dashboard recreated in Rust

The native panel's Home follows SteamOS's dashboard layout: the floating left
rail (avatar, Home, Library, Store, Friends, News, Downloads, Settings, PC games,
Power), the hero shelf with the selected game's title and install state, the
WHAT'S NEW / FRIENDS / RECOMMENDED tabs, the news cards, and the floating bottom
dock (menu, friends, mute, Quest Home, PC games, Steam, notifications, Wi-Fi,
controller and headset batteries, clock). Every element of the reference screen
is a Rust target. The pages that used to hand off to Steam (Store, Friends,
Downloads, Wi-Fi, Bluetooth, Settings, Power) are drawn and handled by the panel.
The dock's clock is the headset's local time and the L/R batteries come from
OpenVR's controller properties, refreshed every 10 s.

Steam's dashboard is the optional one now. `bridge.cpp` watches all of Steam's
dashboard overlays (`valve.steam.gamepadui.main`, `.bar` and `.fallback`, as
reframed-vr's `docs/pico-steamvr-ui.md` lists them) and shows the Rust panel
whenever the dashboard opens on any of them. Steam's bottom bar is an overlay of
its own and stayed visible over the Rust dock, so it is hidden while the Rust
panel is the dashboard and shown again only when Steam's dashboard is chosen.
The stock UI is only shown after the user confirms the warning: "Stay in Quest"
is the default and the prompt expires after 15 s, and Open Steam dashboard is
the only control that leads there. When a scene app (a game) is running, opening
the dashboard shows only the dock, on a transparent surface: the game is not
covered by the dashboard, and choosing an entry brings the full page back.

While the dashboard is closed (or the panels are off) the resident panel polls
at 4 Hz instead of 12.5: measured on the headset with the panels off, 52 -> 20
CPU ticks over 30 s, 1.73 % -> 0.67 % of one core.

Checked: 16 `q1-panel` tests in WSL (drawing and hit testing, every Home
section, the dock-only quick bar, the separate bar surface, every page keeping
its Steam hand-off behind the warning), the release static library
cross-builds for aarch64, and on the headset q1-panel runs with no restarts
while Steam's bar probes as hidden (visible=0, alpha=0) and
`quest1.native.bar` is visible next to the active Rust dashboard. Not checked:
worn input.

The unworn bench (2026-12-13: `QUEST1_IGNORE_PROX`, brightness 2, Monado and
the frame stack restarted through the lock, then everything undone) confirmed
the bar overlay shows next to the dashboard, but its dock could not be told
apart from the dashboard's own dock in the panel snapshot: at 0.85 m and 0.34 m
down they coincide. The separate bar is therefore only useful once it can be
shown with the dashboard host stopped, which is still open.

A long press (700 ms) of the left menu button cycles the bar and then the full
panel when the dashboard is closed (off, bar, panel), read from
`IVRSystem::GetControllerState`, so the trigger does not need Steam's dashboard
UI. Both are normal overlays (`quest1.native.bar`, `quest1.native.quick`) that
share the dashboard's texture. The dashboard stays enabled as the fallback
until that trigger is checked worn.

`Media` shows Steam's saved screenshots
(`userdata/*/760/remote/<appid>/screenshots`) as a thumbnail grid, and opens one
full size through the path-based art cache, with a Back to Media tile; with none
saved it says so. A
bar entry opens the quick panel, since the bar is too small for a menu or a
page, and only the main panel's stick scrolling pages lists.

SteamVR's supported `dashboard.enableDashboard` switch was tried the same day:
with it false, vrdashboard and its eight vrwebhelper processes do not run at
all (~525 MB RSS freed), but `quest1.native.panel` disappears with them,
because our UI is itself a dashboard overlay. The switch is back at its
default. So the memory win requires making the panel and the bar normal
overlays with a trigger of their own (a controller long-press read through
OpenVR), not a settings change.

## 2026-12-13 — Standalone Rust dashboard without vrdashboard or vrwebhelper

`q1-panel` now runs standalone as a normal interactive OpenVR overlay
(`quest1.native.quick`, `VROverlayFlags_MakeOverlaysInteractiveIfVisible`,
`VRApplication_Background`) toggled by right Oculus button single-tap (preserving
<=400 ms double-tap passthrough and >=1 s hold recenter) or left Menu >700 ms
long-press, and `quest1-home.service` depends directly on `quest1-steamvr.service`.

Three official SteamVR knobs keep SteamVR's dashboard host and web helpers
completely stopped (even when `vrlink` or a game connects as `VRApplication_Scene`):
- `dashboard.enableDashboard = false` and `steamvr.startDashboardFromAppLaunch = false`
  in `quest1-frame-settings` (`device/holo-frame-mode.sh`), with
  `quest1-frame-dashboard.service` removed from `quest1-steamvr.service` `Wants=`;
- `STEAMVR_WEBHELPER=0` in `steam.service`, `steamvr-q1`, and
  `/etc/systemd/system.conf.d/quest1-no-vrwebhelper.conf` (overridable with
  `STEAMVR_WEBHELPER=1`).

Measured on the headset (2026-12-13) with `vrlink`, `quest1-home.service`
(11.1 MB), `quest1-apps.service` (1.7 MB), and `q1-ptprovider.service` (4.4 MB)
all active and 0 restarts: 0 `vrdashboard` and 0 `vrwebhelper` processes, and
`MemAvailable` rose from ~921 MB to 1,564 MB (+643 MB freed). Steam's own
`steamwebhelper` (~1.1 GB RSS under `steam.service`) still runs because the
arm64 Steam client spawns it even with `-silent`. Worn-headset verification of
standalone laser input and right Oculus tap toggle is pending.

## 2026-12-13 — Steam's dashboard during Steam Link VR

*Superseded the same day: our panel is now the dashboard of a Steam Link VR session and this switch is its fallback
(see the section below, "Our panel is the dashboard of a Steam Link VR session"). The mechanism described here is
still how Steam's dashboard is started when it is asked for.*

In a Steam Link VR session (SteamVR on the PC, vrlink here) Steam's own dashboard is the UI, and our panel only
stands aside. But the STEAM button opened nothing: with `enableDashboard` false there was no dashboard to hand over
to. It is now switched on for the length of the session only, by `q1-panel` (`host_poll` / `host_stop` in
`src/dashboard/vr/bridge.cpp`).

How SteamVR 2.19.3 takes the setting (tried on the headset):

- No restart is needed. vrclient reads it each time an OpenVR app connects ("Skipping VRDashboard startup because of
  settings" in that app's `vrclient_*.txt`), so it can be changed in the running vrserver with
  `IVRSettings::SetBool`. The file must not be edited by hand while vrserver runs: vrserver rewrites it.
- The app that connects then starts the 8 vrwebhelper processes, up in 1-2 s, unless its environment has
  `STEAMVR_WEBHELPER=0` (the system's default here, so vrlink never does). `q1-panel --dashboard-host` is that app: it
  connects with `STEAMVR_WEBHELPER=1` and leaves.
- The web helpers alone are not enough: with them and the setting still false, the STEAM button closes the dashboard
  and never opens it again.
- The separate `vrdashboard` process is not needed for the button, the page or the bar. Once started, vrserver
  starts it again each time it is ended, so it is not started at all.
- Switching off: the setting first, then SIGTERM to the web helpers. None came back, and the compositor stayed up over
  4 cycles with no stream.

What the panel does in a session, on top of `38e4328`:

- 5 s after vrlink's scene starts (a stream's start takes memory of its own) and with 450 MB available, it switches
  the dashboard on; at the end, off. A marker in `/run/user/1000` lets a panel restarted in the middle take over.
  Checked: a panel restarted during a simulated session had the dashboard back 6 s later.
- The dashboard started in the middle of a session opens with no page, so empty: the panel chooses Steam's main page at
  the first opening. Steam does not show its bar again once we have hidden it, so the panel shows and hides it with the
  dashboard. Before, it showed the bar every 500 ms, dashboard open or not.
- The bar is given back 1 m wide, Steam's own width. A panel restarted while the bar was shrunk took 1 mm for it.
- Only vrlink counts as a session. Since `c84c45f` any scene app did, our own `q1-cinema` included: Theater started
  and stopped its cinema several times a second, as the journal of 15:39 that day shows.

Measured with `streamsim` (no PC, headset on the table, STEAM pressed through `/tmp/quest1-ctrl-press`; the press must
last ~0.6 s, the idle compositor misses 0.15 s): the page and the bar visible at each opening and hidden at each
closing, 71.6-71.8 fps, `MemAvailable` 1,074 MB before the simulated stream and 617 MB 16 s into it with the dashboard
up. The dashboard itself took 220-320 MB with no stream.

In a real Steam Link VR session started by the user the same day, the dashboard's web helpers ran for the 3 minutes
watched, vrcompositor stayed up at 71.8 fps, with 385-413 MB available. Opening the dashboard worn, with the laser on
it, is still to be confirmed by the wearer.

Not explained: the first try of the live switch, in a real session with nobody wearing the headset, ended ~20 s later
with vrcompositor aborting in a `Connection` thread (glibc's assertion in `pthread_mutex_lock`), just as a test client
connected or left. A core with the same thread name is from 08:48 that day, before any of this. It did not come back in the later tests.

## 2026-12-14 — The PC's dashboard in a Steam Link VR session

The user's choice (2026-12-14, replacing both sections around this one): connected to SteamVR on the PC, the dashboard
is always the PC's. The STEAM button opens and closes it, the PC draws it into its picture, and none of Steam's web
helpers run on the headset for it.

Why the PC drew none before: SteamVR 2.19 has three dashboard modes in a vrlink session (`eVRLinkDashboardMode` in the
PC's `vrwebhelper` logs). The headset advertises capabilities to the PC as a 64-bit mask; with number 25 on both sides
the mode is `SteamVRClientUnified`, the Frame's, where the PC draws no dashboard and sends its panels to the headset's
(every session so far was in that mode). Without it, by the names and routing of the PC's web code, the mode is
`SteamVRClientLegacyDual`: each side keeps a full dashboard, and the headset sends its button presses to the PC.

- `dashboard.disableUnifiedDashboard_2` true (`device/holo-frame-mode.sh`) makes the headset's vrserver leave number 25
  out. Read in vrserver's shared memory: the bit goes away as soon as the setting changes, no restart. The Frame's
  stream profile comes from the model name ("Deckard"), not from this mask.
- The STEAM tap in a session sends `{"type":"remote_dashboard_toggle"}` to vrlink's mailbox `svl/client`
  (`pc_dashboard` in `src/dashboard/vr/bridge.cpp`, `IVRMailbox_002`), as SteamVR's own dashboard does in that mode.
  vrlink passes it on and the PC's driver_vrlink toggles its dashboard. "Open Steam dashboard" in our panel sends
  `remote_dashboard_open`. The headset's own Steam dashboard (`hostWanted`) stays as the fallback when the message
  can't be sent. A message sent with no vrlink running waits in the mailbox for the next one, so none is sent outside
  a session.
- Our panel (Stop SteamVR session, displays, games) opens with a long press of the left Menu button. While it is up, a
  STEAM tap closes it, and the next one is the PC's dashboard again.

Two faults found on the way, both older than this change:

- Short taps were missed while the panel was closed: it polled the button 4 times a second and a tap lasts ~0.1 s.
  `panel_wait` now looks at the button's shared memory every 10 ms during that wait (3-5 ticks of CPU in 5 s).
- SteamVR's dashboard stayed "visible" on the headset (`IsDashboardVisible`) after a session: vrserver opens it when a
  scene app ends (`showOnAppExit`, true on the Frame) and no web helper closed it. The next session started with it
  open, and the left Menu long press then closed our panel instead of opening it. The setting is now false.

Checked on the headset with the stream simulator and a stand-in for vrlink's mailbox: taps of 0.12 s, 5 of 5 arrive; the
long press opens our panel and a tap closes it; dashboard not visible through the session; input back to the scene when
our panel closes; 71.5-71.8 fps, no web helpers, panel tests 28/28. **Not checked: a real session** (no PC in the
simulator): that the PC's log says `SteamVRClientLegacyDual`, that its dashboard opens and takes the laser, and that
the stream keeps the Frame's profile.

## 2026-12-13 — Our panel is the dashboard of a Steam Link VR session

*Superseded on 2026-12-14 by the section above: the STEAM button opens the PC's dashboard, and our panel is on the left
Menu long press. What the panel itself offers in a session, below, still holds.*

The user's choice (2026-12-13, asked directly because it reverses the earlier instruction): in a Steam Link VR
session **our** panel is the dashboard, and Steam's is the fallback. `q1-panel` runs standalone (`enableDashboard`
false, `VRApplication_Overlay`), so nothing of Steam's dashboard host or its 8 web helpers needs to run for the
session to have a working dashboard — the ~300-500 MB stays free unless the fallback is asked for.

What the bridge does while vrlink is the scene app (`visible()`, first branch after `poll_stream_overlay`):

- The STEAM button (right Oculus tap through `/dev/shm/quest1-sysbtn`) and the left Menu long press open our quick
  panel over the PC's VR scene, as they do over a local one: `toggle_quick` no longer returns early in a session, and
  `quick_show` is callable again. `visible()` returns `quickState != 0`, so the Rust loop runs at its active rate
  (50 Hz, laser input, smooth scrolling) while our panel is up and idles otherwise.
- One dock at a time: while our panel is shown, Steam's bar (`valve.steam.gamepadui.bar`) is hidden every 500 ms and
  the bar/footer Steam showed is hidden when the panel closes (`help_steam_dashboard(open=false)`).
- The headset-worn handler still does not open the panel mid-session (it would cover the game on every wear); only an
  explicit press does.
- Steam's dashboard is the fallback (`hostWanted`): it is switched on (the mechanism in the section above) only when
  asked for from our UI ("Open Steam dashboard", `dashboard_action(true)`) or when our quick panel does not exist, and
  it is opened as soon as its host is up. At the session's start nothing of Steam's starts any more; `host_poll`
  returns immediately unless `hostWanted`, and `host_stop` runs at the session's end as before.

The users of the panel in a session see the Remote PC & Theater view with "Steam Link VR • SteamVR on PC" and
"Stop SteamVR session" (`vr_stream_active`), plus the taskbar/monitors/games entries that were already there.

What the Remote PC & Theater view does with a session (2026-12-13):

- **Displays 1 / 2 / 3** each have a `▶ Connect` button that sets that layout and starts the PC desktop stream onto
  it. In a session it reads `Set` instead: the PC renders the scene itself, so there is no screen of ours to fill,
  and the choice is what Theater uses next time. While a session runs, the app tiles of Quick Switch refuse to start
  a flat stream (a second `streaming_client` beside vrlink breaks the session) and say so.
- **＋ Add app** opens a picker listing the PC apps of the catalog; choosing one launches it and pins it to Quick
  Switch. The pins are written to `~/.config/q1-panel/pinned.tsv` (id and title), so the row survives a panel
  restart, and up to six are kept (newest first).
- **Reset position** (in the Displays card) re-places our panel in front of where the user stands now, forgets a
  dragged bar, and re-centres the cinema if one runs (`quick_reset()` in `src/dashboard/vr/bridge.cpp`). This is the
  way back if the panel is out of view in a session without closing it.

Checked on the headset: panel tests 28/28, relinked with RUNPATH verified, installed atomically (backup
`/tmp/q1-panel.bak6`), restarted through `q1restart.sh` with a live Steam Link VR session running; the session
survived and the panel logged its stand-down for vrlink. A simulated right-Oculus press (`/tmp/quest1-ctrl-press`)
did not reach the panel (it does: the panel polled too slowly, see the section above). Not checked: the session worn (STEAM opening our panel over vrlink, laser on it, Connect
and Reset position in it), and Theater with a real PC stream.

## 2026-12-12 — Touch bindings for local games

SteamVR selected its stock Oculus binding even with the Quest input profile.
At startup and on application list changes, q1apps selects the Quest legacy
binding for registered applications with an unset or stock Oculus legacy URL.
It skips system entries, templates, dashboard overlays and the Link client.
It leaves custom URLs and modern action bindings alone. A temporary ARM64
manifest on the headset picked up the Quest URL within four seconds and kept
a custom URL in a second trial. See [controller tests](controllers-native.md).

## 2026-12-14 — The panel redrawn and made quick

*Replaces the layout described in the 2026-12-12 sections above: one style for every page, and no page that waits for
its pictures.*

**What was slow.** Covers were decoded on the thread that draws, and thrown away every 30 s with the rest of the
library's data. Measured on the headset (cores 4-7, nice 5, SteamVR running with the panels off), first drawing of a
page: Home 305 ms, Library 309 ms, PC games 454 ms, against 3-5 ms once the covers were in. Scrolling the library
paid 50 ms per new cover. What changed:

- `art.rs`: two threads decode, a page draws an empty card until its picture comes, and what was scrolled past before
  a thread took it is not decoded. 12 MB of pictures are kept while the panel is open (32 pictures, 3 MB before) and
  2 MB while it is closed; a refresh of the library only looks again for the ones that were missing.
- JPEG goes through TurboJPEG, which shrinks while it decodes, and PNG through cairo. gdk-pixbuf did it before: on
  Holo its loader is glycin, which starts a `bwrap` sandbox and a decoder process. The pictures of a library page then
  took 287-319 ms in the background, 64 ms now; Home 186-204 ms, 26 ms now (same boot, panels on).
- First drawing of any page but the first one: 3-8 ms. The panel draws in ordinary memory and copies the finished page
  to the mapped Vulkan buffer. `VmRSS` 35 MB (40 MB before, plus the decoder process).
- Clicks were ignored while a request ran, up to 35 s for a PC that does not answer. Only a second request waits now.
  Volume and mute have threads of their own.
- The library and the news are read when the panel opens and every two minutes (30 s before), the store every quarter
  of an hour. Friends and the store show what is already known while they are read again.
- 72 turns a second while the laser moves or a list scrolls, 40 while the open panel is left alone (50 always before):
  5 % of a core open and idle, 1 % closed.

**What it looks like.** `ui/pen.rs` has the shapes, the colours and the icons, `ui/kit.rs` the controls every page uses:
what the laser points at turns white, pictures get a white outline, text that does not fit ends with "…". The old
pages cut text off, had buttons without a shape, and drew lists into the gap above the dock. One rail (with the names
when pointed at), a header with the page's title and its buttons, the dock with the volume; the menu lists the same
places with their names. Home tells about the game pointed at last, with its Play button. "My PC" is one entry with
two tabs, Connect and Games. The Store has pictures and prices (`header_image` of the public feed, only from
`*.steamstatic.com`, kept in `~/.cache/q1-store`). The picker of "Add a game" shows every PC game (the first six
before).

Steam's own dashboard can't open from the panel outside a Steam Link VR session (standalone, `enableDashboard` false:
the button answered "Steam is unavailable"), so its buttons only show where it can: `steam_available()`.

**Checked.** 34 tests in WSL. On the headset, panels on at minimum brightness, nobody wearing it: the panel opens with
its covers, 71.8 fps in vrcompositor, a snapshot of it in the panels looks like the preview. With the stream simulator
and a stand-in for vrlink's mailbox: 6 of 6 STEAM taps reach the PC, the Menu long press opens our panel, a tap closes
it. Not checked: worn, with the laser on each page; a real PC stream.

## 2026-12-14 — The screens that sent the user into Steam, in our panel

cairo stays: the panel with the library loaded uses 21 MB where the gpui prototype of 12 Dec used 72 MB (PSS), and it
draws only when something changes, with no GPU work of its own.

- **Settings** (`options.rs`, `ui/settings.rs`): pages of switches, sliders and menus in the look of SteamVR's own,
  only with what does something on this headset. Bench of 14 Dec: the aurora's keys act live; no effect from
  `hmdDisplayColorGain*`, contrast, sharpening, `overlayRenderQuality_2`, stage/skydome/floor, grid and play-area
  colours, `envBrightnessNominal`; the boundary and pointer keys could not be seen (no good tracking on the bench).
- **Wi-Fi and Bluetooth** (`tasks.rs`): a password keyboard, join, forget, scan and pair. The password goes to
  NetworkManager through `nmcli connection edit`'s standard input, never in a command line or a log; a network that
  does not connect is deleted.
- **Library**: Steam's collections, Install here (the size is asked of Steam first; a licence to accept is left to the
  PC) and Uninstall (`q1-ui install-check|install|uninstall`, over `SteamClient.Installs`).
- **Downloads**: progress, speed, pause, resume, start now, remove (`q1-ui download`).
- **Notifications**: Steam's own, read from the account through the page's connection (`q1-ui notifications`), with a
  dot on the bell. The message classes are found by their names in Steam's bundle: check after a Steam update.
- **Quick settings**: the clock in the dock opens volume, brightness, Wi-Fi, Bluetooth, room view, input, sleep.
- **Steam Link VR**: Settings > Controls > "STEAM in PC VR" chooses the PC's dashboard (the default) or this panel;
  My PC has a "PC's dashboard" button. The left Menu long press opens the panel either way.

Checked on the headset: q1-ui's catalog (291 games, 5 collections), downloads, notifications and install-check; the
slow settings read and written back (`cargo test on_the_headset -- --ignored`, built for arm64); nmcli's password
path on a network that does not exist; with the stream simulator, both settings of the STEAM button and the Menu long
press. **Not checked: worn**, with the laser on each page; joining a real network; pairing a device; an install, an
uninstall and a download's buttons; a real PC session.

Steam's own VR windows are still made at its start. Closing all 8 (`g_PopupManager`) saved 75 MB of the web helpers'
708 MB (PSS and swap); q1-ui still worked, since it talks to the hidden SharedJSContext page, which is most of the
rest. Not done: Steam's dashboard and chat would be gone until Steam restarts.

`src/preview.rs` draws every page to PNG and times it; built for arm64 it does so on the headset:
`Q1_PREVIEW_DIR=/tmp/pages cargo test --release --lib preview -- --ignored --nocapture`. The pictures show the local
Steam library: don't commit them.

## 2026-12-14 — A choice: this panel or Steam's own dashboard

*Settings > Controls > Dashboard* (`Stock` in `~/.config/q1-panel/settings.tsv`). "This panel" stays the default.
"Steam's own" is Valve's dashboard, unchanged: its host (above, `host_poll`) runs all the time, SteamVR opens it on the
STEAM button, and our panel comes only when the left Menu is held with Steam's dashboard closed. A Steam Link VR session
is the same with either choice (the PC's dashboard on STEAM).

Measured on the headset (simulated controllers, panels on, nobody wearing it; MemAvailable and the GPU driver's total):

| | MemAvailable | GPU memory |
| --- | --- | --- |
| This panel (Steam's dashboard never started since boot) | ~1600 MB | ~260 MB |
| Steam's own, open | ~940-1000 MB | ~590-600 MB |
| Steam's own, closed | ~930-940 MB | ~570-610 MB |
| Steam's own, closed, trimmed | ~990-1000 MB | ~470 MB |

Right after switching back to this panel, with Steam not restarted, 1260 MB was available and the GPU total 460 MB.
This panel alone, `quest1-home` stopped for 15 s and started again: ~25 MB of MemAvailable and ~10 MB of the GPU total.
(The GPU driver's per-process figure counts shared buffers, so it is not used here.) vrcompositor's `display:` line
read 72.0 fps with Steam's dashboard running; Monado's late commits were not looked at.

Trimming it:

- **Kept:** a few seconds after Steam's dashboard closes, `q1-ui trim` asks each of Steam's pages over CEF to collect its
  garbage and sends it a critical memory pressure notice. ~100-140 MB of GPU memory and ~40-60 MB of RAM come back, the
  pages rebuild what they need when opened again (checked in a snapshot after reopening).
- Freezing the hidden pages (`Page.setWebLifecycleState`) on top saved hardly more, so it is not done.
- **Not possible:** ending SteamVR's `vrwebhelper` processes (~280 MB of RAM). Without them the STEAM button shows no
  dashboard at all, only SteamVR's grid. They have no DevTools port, so their pages can't be trimmed either.
- **Not done:** fewer vrcompositor redraws when nothing moves. The head pose moves all the time and the picture is
  re-projected at every vsync. With the dashboard closed the GPU was busy 5.5 ms of each 13.9 ms.

## 2026-12-12 — Optional Quest Dashboard

The GPUI app in src/dashboard runs on demand on Steam's X display. Build
with `cargo build --locked --release` on a Linux ARM64 build host with X11,
xkbcommon, xkbcommon-x11 and FreeType development libraries. Alternatively
cross-build with aarch64-linux-gnu-gcc and an ARM64 sysroot. Supply the
absolute executable path as Q1_DASHBOARD_BIN to tools/build-native.sh.
The image installs the Quest Dashboard desktop entry and a launcher at
/usr/local/bin/q1-dashboard. Run it as steamos. Close exits the process.

The default EGL path aborted on the Android window check. The launcher
selects Linux EGL first and enables the project's X11 Vulkan presentation.
An isolated Xvfb window with an empty home rendered on the Quest. The app
also opened on display :1 for a nine-second test (72,005 KiB PSS at five
seconds), then exited on timeout. Steam, SteamVR and quest1-apps remained
active. No Steam web process was disabled. This prototype adds memory
while open. FPS is hidden with panels off. The streaming indicator uses only
the first four bytes of the shared submit counter.

The installed game list reads local app manifests. Launch and settings
requests are delegated to the running Steam client. The audio buttons
use wpctl, hand mode goes through q1-qam and room view toggles route (b).
Sleep and power-menu requests require a second click. Worn overlay input,
live game launches, Steam settings routes, audio, sleep and stream controls
remain unverified. To omit the app, leave Q1_DASHBOARD_BIN unset.

## How the Steam Frame does it

- Steam's "+" menu lists the `.desktop` entries Steam can launch. `deckard-nested-desktop.desktop` (package
  `steamdeck-kde-presets`) is the "Desktop" entry: `X-Steam-Special=Desktop`, `Exec=steamos-nested-desktop`.
  The same package ships `NoDisplay=true` copies of developer tools' entries (Qt Designer, Linguist, Assistant,
  qv4l2, qvidcap, qdbusviewer, htop, xterm...) in `/usr/local/share/applications`, which keeps them out of the menu:
  the menu shows Desktop and the apps the user installs (Flatpaks from Discover, `Apps.ListFlatpakApps`).
- `steamos-nested-desktop` makes a nested `XDG_RUNTIME_DIR`, shares PipeWire/Pulse with the main session, shadows
  `kwin_wayland_wrapper` to add `--width 1280 --height 800 --no-lockscreen`, and runs
  `dbus-run-session startplasma-wayland`: kwin_wayland nested inside the gamescope Steam runs in.
- gamescope's OpenVR backend shows each window of an app Steam runs as the SteamVR overlay
  `valve.steam.desktopgame.<appid>` (`--vr-app-overlay-key`), which the dashboard ties to the running app
  (`strGameOverlayKey`). Its overlay options: physical width 2.67 m, control bar with keyboard, click
  stabilization. `valve.plasma.desktopmode` is the overlay of the Frame's other desktop path, a whole Plasma
  session (`plasma-session.target`, `steamvr-nested-desktop.service`), for which the dashboard's
  `bareSessionMode` becomes "desktop".
- Look: `steamos-set-plasma-theme` sets the look-and-feel `com.valve.vapor.deck.desktop` (Vapor colours, Breeze
  Dark icons, the "Steam Deck Logo Default" wallpaper, the Steam Deck logo on the launcher, set by its plasmoid
  setup scripts when Plasma creates a user's desktop).

## On the Quest 1

Everything above is the same, except gamescope:

- gamescope 3.16 needs Vulkan 1.3 with DRM format modifiers, dma-buf import and `VK_EXT_physical_device_drm`; the
  Adreno 540 blob is Vulkan 1.1 without them ("failed to find physical device"). Emulating those would be far more
  code than what gamescope does here.
- So `steamos-nested-desktop` (`device/steamos-nested-desktop`, the Frame's script with "Quest 1" parts) starts an
  Xvfb of kwin's size, kwin_wayland draws its window into it (X11 backend), and `q1desktop` (`src/q1desktop`) plays
  gamescope's part: it creates the overlay with gamescope's key and options, copies the rows XDamage reports as
  changed from Xvfb's framebuffer file into a Vulkan image (only while the overlay is visible), and turns the
  overlay's mouse, scroll and keyboard events into XTest input. Closing the overlay from its control bar ends the
  session.
- One desktop at a time: Plasma takes a while to come up here and the headset reacts slowly meanwhile, so the
  "Desktop" entry gets clicked again and again. A second run of the script used to clean up the first one's
  `XDG_RUNTIME_DIR` (kwin: "Could not create wayland socket", a black overlay); a lock now makes it signal
  `q1desktop` (SIGUSR1: show the dashboard on the desktop's overlay) and exit. Only the script holds the lock
  (its children get `9>&-`), and closing the desktop ends every process of the nested session, found by its
  `XDG_RUNTIME_DIR`: `kcminit` leaves Plasma's process group, outlived the desktop (stuck once kwin is gone)
  and kept the lock, so every later launch showed nothing (user, 2026-11-05).
  `q1desktop` starts with SIGUSR1 ignored (its handler comes after SteamVR's init, seconds later): a click in
  that window used to end it, and the desktop with it. A launch that finds the lock taken but no `q1desktop`
  (the last desktop was just closed and is still ending) waits for the lock (20 s) and opens a new one
  instead of being lost. Plasma's own menu lists "Desktop" too: launched from inside the desktop
  (`XDG_RUNTIME_DIR` ends in `nested_plasma`) the script exits at once; it used to start a second desktop inside
  the first (its overlay refused, `VROverlayError_KeyInUse`), which upset the running one (user, 2026-11-07).
- A click in the "+" menu's first ~3 s after it opens was lost (user, 2026-11-07: still several clicks): Steam
  answered `Apps.LaunchNonSteamApp` in 1.9 ms without launching anything while it was loading the entries' icons.
  Each icon load runs a glycin loader in a bubblewrap sandbox, and every one failed ("Can't mount devpts on
  /newroot/dev/pts": the kernel lacked `CONFIG_DEVPTS_MULTIPLE_INSTANCES`, kernel/steamos.config), so the menu
  also had no icons. Timeline of one launch (2026-11-06, Steam's `LaunchNonSteamApp` called directly):
  the overlay is shown, black, after 3 s, KDE's splash spinner is on it at ~5 s, Plasma's desktop at ~14 s.
- Steam passes its own environment on: our Vulkan shim first in `LD_LIBRARY_PATH` and Steam's runtime after it.
  Every Qt program probes Vulkan, and the shim without libhybris' TLS preload crashed them (ksplash, kded6, the
  portals; plasmashell never came up, a black desktop). The script starts Plasma with the system's environment
  (`q1desktop` keeps the Adreno's). Plasma's shell is then up ~10 s after the click.
- The Frame's `steamdeck-kde-presets` is not in Holo's repositories: the installer copies its files out of the Frame
  image (`installer/build_image.py`, frame step, by the package's own file list), except the Frame's
  `steamos-nested-desktop` (ours is in `/usr/local/bin`, first in `PATH`). `device/holo-desktop.sh` sets the
  look-and-feel like `steamos-set-plasma-theme`.

## Known limits

- q1apps waits for vrdashboard before it connects (2026-12-12), at most 60 s. If the dashboard is still missing
  then, q1apps starts it inside its own cgroup, and the next exit of q1apps takes the dashboard bar down until
  SteamVR restarts. Not seen since the wait. Since 2026-12-19 the wait is skipped when both SteamVR dashboard
  switches are explicitly false and quest1-frame-dashboard.service is inactive or failed (nothing would open the
  dashboard); an unreadable, partial or true setting, or a unit that is still up, keeps it (device/holo-desktop.sh,
  `q1-wait-dashboard`). Not yet measured on the headset.
- Memory: with Steam, SteamVR and the tracking running, Plasma and an app push the headset deep into swap; the
  desktop and the dashboard then stall (see the Performance section of docs/todo.md).
- Everything in the desktop is drawn by llvmpipe (no GL driver for the Adreno outside libhybris), except the Flatpak
  Chromium, which draws through Vulkan ("Chromium: the GPU and hardware video" below).
- The keyboard types through the X keymap: characters missing from kwin's layout can't be typed.
- Discover installs Flatpaks system-wide, through flatpak's system helper and polkit. SteamOS's rule allows it to wheel
  members in an active local session; here steamos has no seat session and is not in wheel, so our polkit rule
  (device/holo-frame-mode.sh) grants it Flatpak's actions (except overriding parental controls).
- CPU priority (2026-11-09): the desktop, everything started from it, and Discover's installs (flatpak's system
  helper and PackageKit, drop-ins from device/holo-desktop.sh) run at nice 10, and kwin without its real-time main
  thread (`setpriv --no-new-privs` cancels its `cap_sys_nice` file capability). Before, Discover installing a flatpak
  with the system monitor open (load ~18) took vrcompositor down to 50-55 fps, an image jump at each missing frame;
  after, 70-71.8 fps at load 21. The desktop itself may lag instead.
- Flatpak apps and kernel 4.4 (2026-11-09: Chromium installed by Steam's "Install Chromium" did not start, from
  the desktop or from Steam's "+" menu):
  - flatpak gives every app's bwrap `--disable-userns`, which writes `/proc/sys/user/max_user_namespaces` (Linux
    4.9+): "bwrap: cannot open /proc/sys/user/max_user_namespaces". `device/quest1-bwrap` (FLATPAK_BWRAP, set for
    system services, user units and shells by device/holo-desktop.sh) drops that option and its
    `--assert-userns-disabled`, also from the arguments flatpak passes in a file (`--args FD`). Apps may then
    create nested user namespaces, as with older flatpak releases. Steam needs a restart to get the variable.
  - Chromium's own sandbox (zypak, `flatpak-spawn --sandbox`) runs a bwrap inside the app's user namespace, which
    maps only the user: 4.4's devpts refused to create `ptmx` without a root in the namespace ("Can't mount devpts
    on /newroot/dev/pts: Invalid argument"). kernel/devpts-ptmx-owner.patch gives `ptmx` to the mounter then, as
    upstream does.
- System Monitor (and anything else using libksysguard's process list) aborted at start: its GPU plugin sizes a
  vector with `drmGetDevices2()`'s result, an error when `/dev/dri` is missing (no DRM here). device/holo-desktop.sh
  creates an empty `/dev/dri` at boot (tmpfiles.d). Its sensors (CPU, memory...) were all missing: ksystemstats
  read `/proc/cpuinfo` block by block up to an empty line and spun forever on the last one, Qualcomm's "Hardware"
  line with no empty line after it; kernel/cpuinfo-blank-line.patch adds one.
  Its GPU tile stayed empty: ksystemstats' GPU plugin only finds DRM GPUs of AMD, Intel or NVIDIA. src/ksysgpu is a
  plugin with the same id and the same sensor names (`gpu/all/usage`, `gpu/gpu0/usage`, `coreFrequency`,
  `temperature`, `usedVram`) read from kgsl's sysfs (busy %, clock, temperature, `page_alloc` as used memory, the
  RAM as total since it is shared). It lives in `/usr/local/lib/qt6/plugins` and ksystemstats gets that path first
  (`QT_PLUGIN_PATH`: a drop-in of `plasma-ksystemstats.service`, and steamos-nested-desktop for the desktop's own
  bus); KDE loads the first plugin of an id, so KDE's files stay as they are.
  2026-12-05: the usage showed 0 % all the time with the headset worn. kgsl's `gpu_busy_percentage` is only
  refreshed by devfreq's polling, and the `performance` governor that Monado sets while the panels are on never
  polls (the file is also zeroed when read while the GPU sleeps). The usage is now the busy time from
  `gpu_clock_stats` (reading it reads the GPU's busy counters, whatever the governor) over the wall time between two
  updates. Checked on the headset with kstatsviewer: 4-6 % with the panels off, under either governor.
- USB drives (2026-12-05, user: an exFAT key "cannot be mounted"). Two causes. Linux 4.4 has no exFAT driver (5.7)
  nor NTFS (ntfs3, 5.15): tools/build-native.sh builds the FUSE ones from their release tarballs (hash-checked),
  fuse-exfat 1.4.0 (against fuse3, which flatpak brings) and ntfs-3g 2022.10.3 (its own FUSE, one static binary),
  and device/holo-desktop.sh links them as `mount.exfat`, `mount.ntfs` and `mount.ntfs-3g`, the helpers
  `mount -t <type>` runs, which is how udisks mounts. And udisks refused every drive whatever its file system:
  the desktop and Steam run without a logind seat session, so polkit never sees steamos as an active local user. A
  polkit rule (`50-quest1-removable.rules`) lets steamos mount, unmount, eject and power off removable drives, not
  the headset's own storage (`filesystem-mount-system`: its partitions are HintSystem). Checked on the headset: the
  user's exFAT key mounted from Dolphin, files owned by steamos; an NTFS image (mkntfs, on a loop device) mounted by
  udisks, a file written and read back, unmounted.
- Apps from Steam's "+" menu start on Steam's own X display (`:1`, Xvfb), which nobody sees: Steam launches them
  as they are, and on the Frame gamescope shows each one as an overlay. That display is also what Remote Play
  streams from the headset; on the Frame it shows the VR view. Steam also had no session bus
  (`DBUS_SESSION_BUS_ADDRESS`), so Flatpak apps it launched failed ("Failed to get portal proxy"): steam.service now
  sets it (device/holo-steam-session.sh), and user units get `DISPLAY=:1` (environment.d) for the portals.

## Apps from Steam's "+": q1apps

`q1apps` (src/q1desktop/q1apps.cpp, quest1-apps.service, started with SteamVR) does for `:1` what gamescope does on
the Frame: every app gets its own SteamVR dashboard overlay (tab with the app's name and icon), side by side in the
dashboard like on the Frame.

- A black, override-redirect cover window sits on top of `:1` with an empty input shape and the X cursor hidden: the
  streamed screen shows no app windows and no Linux cursor, and clicks still reach the windows under it.
- Windows are grouped by main window (2026-12-15, below; before, by X client: one app = one overlay). Each window is
  redirected on its own
  (`XCompositeRedirectWindow`); the root's subwindows are not, because that changed the pixmaps of Steam's own
  windows and Steam's VR UI lost the dashboard bar. Steam's windows (WM_CLASS steam/steamwebhelper, or the PID's
  name) are never touched.
- XDamage marks what changed; the app's windows are composed into a screen-sized canvas (XShm) and uploaded to the
  overlay texture (Vulkan, shared code with q1desktop in src/q1desktop/q1overlay.h), only while the overlay is
  shown and at most at `Q1A_HZ` (default 72, the panels' rate). Main windows fill the screen, dialogs are centred.
  Changes that come too soon after an upload wait exactly the time left, not for the next X event (2026-12-05,
  "Chromium: the GPU and hardware video" below).
- Laser input goes through XTest: pointing at an overlay raises its group (then the cover again) and gives it the
  focus. Closing the tab sends `WM_DELETE_WINDOW` to its group's windows; for the app's last group, the client is
  killed 5 s later.
  2026-12-12: an app whose overlay is visible took the focus at every loop, so two visible overlays (Chromium and
  System Monitor) took it from each other: Chromium's fields kept losing it, worst while typing (user). The X focus,
  polled on :1, changed ~27 times a second. Now an overlay that becomes visible takes the focus once; after that only
  pointing or typing at an app does. Measured again: 5 changes in 120 s, and the user found Chromium fixed.
- A closed app's overlay is not destroyed: it is parked (`VROverlayFlags_NoDashboardTab`, empty name, hidden) and
  the next app gets it, with its own name and icon (2026-12-03). vrcompositor 2.19.3 dies during the 3rd textured
  dashboard overlay shown after others were destroyed, every time (docs/todo.md, `tools/headset-dev/ovloop.cpp`);
  overlays never destroyed never set it off. Measured: Chromium opened and closed 12 times through Steam's display,
  vrcompositor up all along (before: dead at the 3rd or 4th app of each instance).
  2026-12-12: parked overlays stay only while other apps are open. 5 s after the last app closed (a quick reopen keeps
  the process), q1apps exits and systemd starts it again (`Restart=always`); SteamVR destroys its overlays itself at the
  disconnect, the path that does not set off vrcompositor's double free (docs/streaming.md, "The crash at a stream's
  end"), and nothing is left listed. The new process takes the windows already mapped. Checked on the headset with
  `glxgears` on :1: 4 apps one at a time (q1apps gone 5 s after each close, back by systemd), then two at once (the
  first close parked, no exit; the second, exit with 2 parked): vrcompositor the same process all along, its 6
  overlays destroyed by SteamVR.
  That evening, after closing their last app, the user found SteamVR's dashboard bar gone: an overlay client that
  connects while no vrdashboard runs starts one itself, inside its own cgroup (docs/passthrough.md). After a SteamVR
  restart q1apps came up before quest1-frame-dashboard's vrdashboard, so it held the dashboard and took it down at each
  exit. The unit now waits for vrdashboard first (device/holo-desktop.sh). Checked: after a SteamVR restart vrdashboard
  is in quest1-frame-dashboard's cgroup, and when the user closed their last two apps, q1apps exited and came back
  while vrdashboard, its vrwebhelper and vrcompositor stayed the same processes, with no core.
- **One overlay per main window** (2026-12-15, issue #83). Worn, Chromium's task manager opened in Chromium's
  overlay and hid the browser, with no way back; closing the overlay closed both (user). An app had one overlay
  for all its windows, and its main windows covered each other. Now each main window has its own overlay and tab:
  - its dialogs (WM_TRANSIENT_FOR, followed up a chain) go with it, centred;
  - the app's menus and tooltips (override-redirect) go with its front group;
  - direct frames go to the group of their top-level window.

  Closing a tab closes that window only (`WM_DELETE_WINDOW`, or `XDestroyWindow` for a window without it). The app's
  last tab ends the app as before. A window without a name of its own now takes its `WM_NAME` before its class.

  Checked on the headset, on the same boot:
  - With `tools/headset-dev/xwins.c` (one client: main A, main B, a dialog for A, a menu, then B unmapped), the old
    q1apps made one overlay. The new one made two, "xwins main A" and "xwins main B"; the dialog and the menu made
    none, and B's overlay went with B.
  - Chromium started on :1 with an empty page, then Shift+Escape (`tools/headset-dev/xkey.c`): "Task Manager -
    Chromium" got its own overlay next to the browser's, each with its own direct frames. Both went when Chromium
    ended, and vrcompositor stayed the same process.

  Not checked: closing one tab from the dashboard's control bar (only a click in the headset sends that event).
  The user then checked it worn: several windows, switched and closed one by one.
- **Menus over direct frames** (2026-12-15, issue #89). Worn, Chromium's menus (the three dots) showed only
  sometimes, flickered, or a submenu showed without its menu (user). Chromium's menus are override-redirect windows
  with direct frames of their own. Two faults in the copies over the overlay's image:
  - direct frames were copied whole whenever they touched the region being redrawn. Opening a submenu redrew its rows,
    and the browser below was copied whole, over the open menu above it, which r did not reach: the menu vanished;
  - a window drawn from X above a direct window was copied over by it. A submenu draws one frame, through X just
    before its direct frames are accepted, and never again: the browser covered it for good.

  Now the direct copies are clipped to the region being redrawn. That region covers the whole rows `upload()`
  rewrites, which it sends full width. Each copy also leaves out the X-drawn windows above it. The region is redrawn
  whole, bottom to top, and nothing outside it is touched.

  Checked on the headset with `tools/headset-dev/q1apps-menus.sh` (Chromium's menu, then a submenu, opened with the
  keyboard, a snapshot of the dashboard panel at each step). Before: the menu showed, then vanished with the submenu,
  which never showed. After, two runs: the menu in every step, the menu and its submenu together, nothing left
  after closing. A debug log of q1apps followed the windows, their groups and each copy (`Q1A_DEBUG=1` now also logs
  windows mapped and gone).
- A window made floating stayed in the room after its app closed, as an empty frame (user, 2026-12-05, twice). SteamVR's
  dashboard (`dashboard/chunk~8012d0c89.js`, 2.19.3) makes a frame, the window around a dashboard overlay with its
  buttons, resize handle and dock state, for each dashboard overlay that has `VROverlayFlags_VisibleInDashboard`, and
  ends it when that flag goes, as when the overlay is destroyed. A parked overlay kept it. q1apps now clears it when
  it parks an overlay and sets it again when it gives the overlay to the next app; the dashboard makes the new frame a
  moment later, so q1apps asks `ShowDashboard` again (every 0.5 s, 3 s at most) until the overlay is the active one (a
  request sent before found no frame: "Resolve ... -> undefined" in `vrwebhelper_systemui.txt`). Checked on the
  headset with the panels on: VLC through q1apps, floated with `vrcmd --dock-overlay world <key>` (SteamVR's own tool),
  the dashboard closed, VLC closed: an empty black frame stayed before, nothing after; the next VLC opened in the
  dashboard on the reused overlay; 4 cycles of open, float and close, vrcompositor the same process all along.
- The crash that parking avoids, followed further the same day (test-only tracing: a preloaded `close`/`recvmsg`/
  `sendmsg` tracer and fd checks in the layer, with `ovloop`). It is not an import the driver refuses on its own:
  vrcompositor imports, as an overlay image's memory, an fd that is one of the layer's emulated timeline semaphores
  (`/memfd:quest1-timeline`), and dies in that import's error path. vrcompositor gets image fds across processes by
  sending a kept fd through a socket pair and importing the copy it receives; the kept number was the driver's own fd
  of an exported image memory, which the driver closes at `vkFreeMemory` (checked: still its own file then), after
  which the number is free and the layer's next `memfd_create` takes it. Why vrcompositor keeps that number is not
  found (`vkGetMemoryFdKHR` returns a new fd each time, never one already open). Also seen: the driver closes the fd
  of an import that fails, which the caller then closes again (EBADF).
- The crash's cause, found on 2026-12-12 (docs/streaming.md, "The crash at a stream's end"): vrcompositor's dashboard
  keeps a pointer to a texture it has released when a dashboard overlay it drew is destroyed, and releases it again at
  the next use of that slot; the stale fds above were what the freed shared images left behind, not the cause. What
  was ruled out on the way, with `ovloop` (`ovloop 4 8`, the crash at the 3rd overlay, 3 runs of 3): the driver
  closing an fd it gave (`src/vklayer-steamvr/test_exportfd.c`: the fds of vkGetMemoryFdKHR, of exports and of imports
  stay the caller's after vkFreeMemory, straight and through the layer); an import losing its pages when the export is
  freed (`test_importlife.c`: kept, under 64 MB + 64 MB of pressure); fd numbers reused for exports (every export given
  a new number from 2048 up: still the 3rd overlay); fds received by socket; Mesa's ownership of imported fds in the
  layer; the layer's ring trim thread; dma-buf modifiers for every format; the overlay taken out of the dashboard
  (flags, hidden) 1 s before `DestroyOverlay` (still the 3rd). What avoids it: no `ShowDashboard`, or no
  `DestroyOverlay` (the overlay parked, or left to the client's exit: `ovloop ... hide noshutdown`, one overlay per
  process, 6 of 6). The stream client now leaves its overlay to its exit (`src/v4l2shim/quest1_streamovr.c`); q1apps
  parks while other apps are open and exits once none is left (above).
- One helper process per app, owning its overlay and leaving with the app (the user's idea, 2026-12-12, so that
  SteamVR does not keep closed apps' overlays): tried on 2026-12-13 with `tools/headset-dev/ovowner.cpp` (a holder
  process makes the dashboard overlay and exits without `DestroyOverlay`; one long-lived process finds it by key, sets
  it up, shows the dashboard on it, uploads a texture at 30 Hz and polls its events; 6 s per cycle). Another process
  may set the overlay's flags, name, width, mouse scale and `ShowDashboard`, and polls events on it; its textures
  (`SetOverlayTexture`, and `SetOverlayRaw` on the thumbnail) are refused (`PermissionDenied`) unless the holder makes
  it the overlay's rendering process (`SetOverlayRenderingPid`). The crash does not care who destroys the overlay but
  whose texture it held:
  - textures refused (nothing drawn): 6 cycles of 6, vrcompositor the same process;
  - the driver's textures (rendering pid): vrcompositor crashed at the 3rd holder's exit, a disconnect as clean as the
    stream client's (vrcompositor's log: "because that process disconnected");
  - the same, with the holder replacing the picture by a 1x1 raw one 1.5 s before it exits: crashed at the 2nd.

  So the disconnect is safe only for a process that leaves with its own textures: a helper would have to import each
  app's image and call `SetOverlayTexture` itself, i.e. a Vulkan device per app. A minimal OpenVR + Vulkan process
  here is ~27 MB resident and ~12 MB of GPU memory (`ovowner` itself, with a 1280x720 staging buffer), against the
  memory the headset lacks; q1apps keeps parking for now (docs/todo.md).
- The apps themselves draw with llvmpipe (no GPU in X), so they are slow (the Flatpak Chromium excepted, below); SteamVR keeps its frame rate (q1apps runs
  at Nice 5 and only uploads changed rows).
- Theater mode (2026-12-05, user: moving any window into theater mode, Steam's own included, killed vrcompositor,
  three times in a row and then SteamVR for good). vrcompositor aborted on "ASSERT: Vulkan transfer ring buffer
  overflow; transfer size 2315040!": the same assert, same size, as in Valve's tracker for SteamVR 2.18.3 on a Linux
  desktop (still open): Valve's bug. Read in vrcompositor 2.19.3: its renderer uploads through one 256 MB ring; the
  texture upload goes round it (queue idle, offset 0, "Ring Buffer Wrapped!"), the buffer upload over 64 KB only adds
  to the offset and asserts past 256 MB, and while a window moves in theater mode a 2.3 MB vertex buffer is uploaded
  every frame (~110 frames). The layer does for buffer uploads what the texture path does
  (`src/vklayer-steamvr/quest1_ringwrap.c`): past 192 MB, at the next submission after which no recorded command buffer
  still copies from the ring, it waits for the queue and sets the renderer's offset back to 0. The renderer object is
  found once by the ring's mapped pointer, VkBuffer and VkDeviceMemory side by side, checked before each write, and
  only for the vrcompositor build listed in that file (by build id): a SteamVR with Valve's fix, or another layout,
  leaves it off and the layer's log says so; retiring it is removing that file and its `qrw_*` calls. Checked: the
  renderer found at the first upload; worn, Redout 2 streamed in theater mode, the window moved, the ring taken round
  5 times, no abort (user: "the theater mode patch works").

### Remote Play spectator (the VR view in the stream)

On the Frame, a Remote Play stream from the headset shows what the wearer sees. Here the streamed screen is `:1`;
during a session the stream shows the VR view instead (Steam's PipeWire capture, fed by q1screencast,
docs/streaming.md "The capture"):

- Session detection: Steam's stream threads (`CGameStreamVide...`) exist only while a session runs; q1apps looks for
  them once a second. Nothing else runs outside a session (user's rule: active only when used, no cost in the
  headset).
- While a session runs q1apps creates `/tmp/quest1-spectator`; Monado's warp (comp_window_mdp.c, `spect_tick`)
  then turns the left eye's undistorted image (scene mode), cropped to 16:10 around the view axis, into a 1280x720
  NV12 frame on the GPU every second vsync (36 a second; "30 a second" checked once a vsync gave 24), and a thread of
  its own writes it to `/dev/shm/quest1-spectator` (two frames + a header with a sequence number), 1.6 ms a frame.
  Monado frees all of it 5 s after the file goes away. The copy time is logged every 10 s ("spectator: ...
  frames/s, copy ... ms each").
- The frame is re-projected with the warp's rotation of that vsync, as the panels show it, and the head-locked
  overlays (docs/direct-scanout.md, 2026-11-13) are blended over it. During a Steam Link VR stream the same pass puts
  the stream's picture under the frame, as Monado's warp does (2026-12-16, docs/streaming.md "The spectator view
  composited by Monado"): before, the layer sent the picture back to vrcompositor for the whole session. The eye render as it was trembled with each
  frame's prediction error while the headset's view was steady (user, 2026-11-13). Checked with a fixed 3 deg warp
  rotation (`yaw=3` in `/tmp/quest1-reproj`): the spectator moves 32 px with it.
- q1screencast streams those frames. q1apps only turns its cover dark blue (#1b2838) for the session: q1screencast
  shows the X screen again after 0.5 s without a VR frame (the headset taken off and asleep: Monado renders
  nothing), as the Frame's stream turns dark blue. Since 2026-12-16 it sends black instead of the X screen in Frame
  mode, without the cursor: Steam streams the VR view itself there (below) and comes to q1screencast only while SteamVR
  does not run, and the PC then saw Big Picture's flat window or its error page (user). (Until 2026-11-10 q1apps painted every VR frame on the cover with
  MIT-SHM and the stream captured X.)
- The cover's cursor and the root's are an empty pixmap cursor: Remote Play draws the X cursor into the stream
  (XFixes' cursor image, hidden or not). The cover takes the pointer 1 s after the last laser input on an app.
- Xvfb runs at 1280x720, the Frame's gamescope size (it was 1280x800).
- The PC only watches (user, 2026-11-09: its mouse moved and clicked the apps under the laser, its keyboard typed in
  them, and the apps' black cursor showed on the PC). `src/rpspectator` is preloaded into the Steam client
  (steam-q1) and, while `/tmp/quest1-spectator` exists:
  - drops Steam's injection of the PC's mouse and keyboard (`XTestFake{Key,Button,Motion,RelativeMotion}Event`,
    imported by steamui.so and steamclient.so); releases still pass, so nothing stays held;
  - returns the cursor image (`XFixesGetCursorImage`) fully transparent, session or not (since 2026-12-16: the one Steam
    read at the start, before the trigger existed, stayed over the PC's view);
  - keeps the PC's gamepads (the stream forwards them, "Remote Device Found" in logs/controller.txt) from getting a
    virtual gamepad on the headset, and only them (user: gamepads plugged into the headset must keep working).
    Steam Input makes one uinput device per controller it drives; a gamepad of the headset's is an input device
    with BTN_GAMEPAD before Steam wraps it, the PC's are not. So `/dev/uinput` opens only while the headset has
    more gamepads of its own (Steam's 28de:11ff ones left out) than Steam holds uinput devices; each decision is
    logged ("quest1_rpspectator: Remote Play session: ..."). The PC's controllers come with the session's start, up
    to a second before q1apps makes the trigger, so here a session also counts from the moment Steam's
    `CGameStreamVide...` thread exists. Steam has no setting to stop the forwarding itself.

  The "Microsoft X-Box 360 pad" (045e:028e) once seen on the headset was xscreen's (steam-screen.service, the
  pre-Frame flat Steam screen: the Touch controllers as a gamepad), with its Steam Input wrapper "Microsoft X-Box 360
  pad 0" (28de:11ff), made when Steam starts, not by the stream. Steam listed it as a connected "controller" (user,
  2026-11-10); Frame mode now turns steam-screen off (device/holo-frame-mode.sh).
- SteamVR's own headset view (`system.HeadsetView`, `IVRHeadsetView`) was tried first: vrcompositor renders it in
  two 256x256 passes, ignores `SetHeadsetViewSize` and the image is black here.
- **Steam's own VR capture** (`CVRStreamThread`, ">>> Starting VR stream", "Capture method set to VR OpenGL NV12 +
  V4L2 HEVC") runs on the Frame's hardware type, so in Frame mode (`-steamframe`, 2026-11-16) a spectator session
  takes it instead of the X screen and q1screencast. Every frame it calls `IVROverlayView::AcquireOverlayView` on
  SteamVR's spectator overlay with no native device (an OpenGL view). vrclient serves that by importing the
  overlay's Vulkan image into OpenGL with `GL_EXT_memory_object_fd`, which steam.service hides from llvmpipe, and
  calls the missing `glCreateMemoryObjectsEXT` anyway: Steam crashed (SIGSEGV at 0) and took vrcompositor with it
  (SteamVR 2.17 and 2.19 alike). A Vulkan view crashes too (vrclient never loaded its Vulkan entry points in Steam's
  process), and `GetOverlayImageData` only reads raw/file overlays (`VROverlayError_InvalidTexture`).
  `src/rpspectator/quest1_overlayview.c` (same preload) wraps Steam's `dlsym("VR_GetGenericInterface")` and hands
  out a proxy `IVROverlayView_003` whose OpenGL views are what q1screencast streamed: Monado's spectator frames
  (made on the first request: the proxy creates `/tmp/quest1-spectator`, removed 3 s after the last request),
  NV12 BT.709 full range converted to RGBA and uploaded into a texture of Steam's context; dark blue `#1b2838`
  after 0.5 s without a new frame. Steam then encodes it with the hardware encoder as before (V4L2 HEVC through
  `quest1_v4l2`). Vulkan/D3D11 views pass through. User-checked 2026-11-17: the PC shows the VR view.
- 2026-12-04: the PC loaded forever and Steam crashed at each session's end. memtrim's `SDL_GL_GetProcAddress`
  wrapper (preloaded into the whole client for the browser's uploads) found no SDL in the client, where libSDL3 is
  steamui.so's dlopened dependency outside the global scope, and returned NULL for every GL function: Steam's VR
  capture had no OpenGL at all (the proxy's texture 0, no encoder ever made). Fixed with a `RTLD_NOLOAD` lookup.
  Working again, it lagged: Steam drew the constant texture and converted it to NV12 on llvmpipe at every frame (220 %
  CPU, perf), for a picture the shim replaces. That wrapper now hands Steam's GL functions to rpspectator, whose draws,
  blits and dispatches do nothing from `CVRStreamThread` while the spectator view is served: Steam at 41 %. User: "the
  perf is better".
- 2026-12-17: Steam crashed again in the same place (SIGSEGV at 0, `CVRStreamThread`, dump of 2026-12-16 20:53, after
  many SteamVR restarts for the spectator work). The return address was in vrclient's GL import (the null slot is
  `glCreateMemoryObjectsEXT`, filled only when `GL_EXT_memory_object` is listed), called from slot 0 of a 4-method
  vtable (`IVROverlayView::AcquireOverlayView`), with no frame of the proxy on the stack. In the dump, the proxy's
  counter was at 8, its limit: Steam asks for `IVROverlayView_003` at each spectator session, and after a SteamVR
  restart the object is sometimes a new one, and the 9th went out unwrapped. Proxies and C tables are now in lists with no limit
  (`src/rpspectator/wrap_list.h`, `test_wrap_list.c`: 100 interfaces, each wrapped). Issue #37. Checked the same
  day: 10 cycles of a SteamVR restart then a spectator session from the PC, one Steam process: 11 sessions served,
  none refused, Steam never crashed; but only 3 new objects in those 10 restarts, so the 9th was not reached live.


## Chromium: the GPU and hardware video

2026-12-05. The goal (user): YouTube at 1080p60, smooth, in the Chromium that Steam's "Install Chromium" installs
(Flathub's `org.chromium.Chromium`, 157), shown in the dashboard through q1apps. People will try it first. Test
videos: a 1080p60 one (H.264 `avc1.64002A`), and a 4K60 one for later. Holo's own `chromium` package (142) has
no hardware decoder at all. The Flatpak's Chromium has only VA-API. Drops were read from the page
(`getVideoPlaybackQuality()`, `requestVideoFrameCallback`) through Chromium's DevTools port, with Steam, SteamVR,
the tracking and the dashboard running.

| Setup | 1080p60 dropped |
| --- | --- |
| As installed: llvmpipe, software decode | 65-69 % |
| The Adreno for drawing, software decode (VP9/AV1 picked by YouTube) | 34 %; AV1 54 % |
| The Adreno, H.264 on venus through VA-API, YouTube kept on H.264 | 3-9 %, 3 min soak ~3 % |
| Same, after the q1apps fixes below, memory not short | 0.8 % over 8 s |
| Same, with swap active (230 MB available, swap-in up to 84 MB/s) | 8 % |

**These figures were taken with the panels off** (nobody wearing the headset): Monado then stops presenting and
vrcompositor's GPU work mostly goes away. The user looked at it worn the same evening: "maybe fine when you do
nothing, but the second you interact with the page it falls apart, and even the video isn't very smooth". With the
panels on (`QUEST1_IGNORE_PROX` drop-in, brightness at the minimum), dashboard showing Chromium's overlay, the same
setup dropped **65 % idle, 68 % with the pointer moving over the player**. The section "With the panels on" below
has what was found and changed since.

`device/holo-flatpak-gpu.sh` sets it all up (a `flatpak override --system` per app id, `QUEST1_FLATPAK_GPU_APPS`,
default `org.chromium.Chromium`, and a block of flags in Chromium's `chromium-flags.conf`). The pieces:

- **The Adreno in the sandbox.** The setup is the one `steam-webhelper-gpu` uses for Steam's webhelper
  (docs/steam-gpu.md): ANGLE on Vulkan, our Vulkan shim in place of the app's `libvulkan.so.1` (vkredirect), and
  the same ANGLE features and GPU memory flags. The sandbox sees `/opt/hybris`, `/system`, `/vendor` and `/apex`
  read-only (libhybris loads Android's linker namespaces from them; without `/apex`: "library libc.so not found").
  It also gets `host-os`, so our libraries are at `/run/host/usr/local`, always the installed ones.
  `--gpu-launcher` does nothing under zypak, so `LD_PRELOAD` is set for the app. Three things stopped it:
  - **The property area.** In the app's user namespace `/dev/__properties__` belongs to uid 65534, and bionic
    refuses a property area that root does not own. Android's Vulkan loader then waited forever for
    `hwservicemanager.ready` (the GPU process at 100 %, no frame). `src/bionictls/bionicprops.c` serves the
    `__system_property_*` functions from its own reader of the area, through libhybris's hook callback. It is set
    up before the shim loads the Vulkan wrapper, which resolves its symbols at `dlopen`. It does nothing where
    root owns the file.
  - **The two device extensions ANGLE requires.** Chromium 157's ANGLE refuses a device without
    `VK_KHR_image_format_list`. Without `VK_EXT_provoking_vertex` it caps itself at ES 2.0, and Chromium wants
    ES 3.0. The Adreno 540 driver has neither. The shim emulates both (`QUEST1_VKSHIM_EMULATE=1`,
    `src/vklayer-steamvr/quest1_vkshim.c`): it lists them, takes their structures out of the chains before the driver
    sees them, and reports `provokingVertexLast`. Pipelines then keep the driver's own provoking vertex, which
    matters only for flat-shaded values; pages drew right in the checks, nothing finer was tested.
  - **Our layer's VR paths in a browser.** Two of the layer's vrcompositor and vrlink helpers ran in every process.
    The NV12 export pool's prewarm allocated ~100 MB in Chromium. The foreign-fd guard `dup3`ed `/dev/null` over
    fds that Chromium owned, which broke its IPC. Both now run only in their own process
    (`quest1_modifier_export.c`, `quest1_modifier_extfmt.c`).
- **H.264 on venus: a VA-API driver** (`src/vaapi/quest1_drv_video.c`, libva's driver `quest1`). VA-API hands the
  driver parsed parameters (SPS/PPS fields, slice headers). venus is a stateful V4L2 decoder that wants a byte
  stream. So the driver writes the SPS and PPS back from VA's picture parameters: the PPS id comes from the slice
  header, scaling lists go from raster to zigzag order, and a VUI with `bitstream_restriction` is added so venus
  outputs in decode order (`DISPLAY_DELAY_ENABLE`). It prepends them when they change and queues the slices as
  given, through `libquest1_v4l2.so` like Steam's clients. Decoded frames are matched to surfaces by timestamp and
  copied once into ION surfaces. Chromium imports those as dma-bufs (`ExportSurfaceHandle`, linear NV12) and draws
  them without another copy. Checked against FFmpeg's software decoder, frame by frame: Bad Apple (300 frames)
  and a 1080p60 High-profile clip with B-frames (180 frames) bit-identical. On a third clip the last 2 frames of
  307 differ, not followed further. Profiles: Constrained Baseline, Main and High; POC type 1 is refused.
- **What Chromium wants before it uses VA-API on X11** (`src/vaapi/quest1_gbm.c`, `libquest1_gbm.so`, preloaded):
  - **A render node.** It gets `/dev/null` (`--render-node-override=/dev/null`) and answers `DRM_IOCTL_VERSION` on
    it. Chromium links libdrm statically, so the `ioctl` is answered rather than `drmGetVersion`.
  - **DRI3 from the X server**, which Xvfb doesn't have. Only in the GPU process, the preload answers Chromium's
    `QueryExtension("DRI3")`, `Open` and the modifier queries itself. The GPU process is recognised by its command
    line, read again in each forked process, because Chromium rewrites it.
  - **A GBM device.** It allocates linear buffers on ION.
  - Feature flags: `VaapiVideoDecoder`, `AcceleratedVideoDecoder`, `AcceleratedVideoDecodeLinuxGL`,
    `AcceleratedVideoDecodeLinuxZeroCopyGL` and `VaapiIgnoreDriverChecks`.
- **YouTube's codec choice** (`src/chromium-hwvideo`, an extension loaded with `--load-extension`). YouTube takes AV1
  or VP9 whenever the browser calls them smooth, which Chromium does for its software decoders. On YouTube's pages
  the extension reports a codec the browser decodes in software as unsupported, so YouTube serves H.264. "In
  software" means not `powerEfficient` in the browser's own Media Capabilities answer, so a codec that gets a
  hardware decoder later is offered again. 1080p60 still has to be picked in YouTube's quality menu, since "Auto"
  chose 720p60 at the dashboard's window size.
- **q1apps lost a quarter of the frames** (ftrace of both processes). Chromium presented 58-59 frames a second to
  `:1`, but only 43 reached the overlay. Three causes in q1apps:
  - Uploads were spaced by at least 1/60 s, and changes that came sooner waited for the next X event. A video frame
    that came a little under 1/60 s after the last upload therefore waited for the next frame. It now waits exactly
    the time left (`ppoll`).
  - Each upload cost ~14 ms: vrclient copies the overlay's image into its own texture at every `SetOverlayTexture`
    (`vkCmdCopyImage`). Our image was compressed (UBWC), so the blob allocated, zeroed and cache-flushed a 3.7 MB
    staging buffer each time, ~30 % of q1apps' CPU, the same blob behaviour as the readbacks in
    `quest1_vkshim.c`. The overlay image is now made `MUTABLE_FORMAT`, which the blob does not compress
    (`src/q1desktop/q1overlay.h`, for every overlay of ours).
  - The canvas was cleared under a main window that covers it (a 3.7 MB `memset` a frame).

  With the cap raised to the panels' 72 Hz: 58.45 uploads a second for 58.8 presented, q1apps 56 % -> 34 % of a core.
  The overlay's picture was checked in a snapshot of the panels.
- Limits:
  - **4K60** isn't reachable: YouTube serves 4K only in VP9 and AV1. venus has a VP9 decoder that the VA driver
    doesn't drive yet (hidden frames), and no AV1 decoder.
  - **Memory**: with Steam, SteamVR, the dashboard and Chromium (~400 MB) the headset is short of memory, and once
    it swaps YouTube's page stalls (the 8 % row above). This is the open memory item of docs/todo.md.
  - Only the Flatpak Chromium has been run this way. The VA-API driver serves any VA-API client, but none other has
    been tried.
  - The video passes through two CPU copies on its way to the overlay: the presentation into Xvfb
    (`quest1_wsi_x11.c`), then q1apps' capture. (Gone with the direct frames below.)

### With the panels on (2026-12-05 evening)

Measured with `tools/headset-dev/ytbench.py` (DevTools: dropped/total over 12-20 s, idle or with the pointer sweeping
the player at 60 Hz), panels on, the dashboard showing Chromium's overlay. Same video. Run-to-run noise is large
(the same setup gave 27 % and 49 % idle a few minutes apart), so only A/Bs alternated in one session count.

- **Where the headset is**: the GPU is 80 % busy from the dashboard alone (vrcompositor ~8 ms a vsync, Monado's
  warp 2.4-2.6), 90 % with the video (Chromium ~1.1 ms a vsync). The big cores (4-7, everything but the tracking,
  device/holo-cpuset.sh) are at ~85 %; the little ones at ~50 % with nobody wearing the headset. Chromium's threads
  waited for a CPU twice as long as they ran (schedstat: 264 % waiting, 127 % running).
- **Direct frames** (`src/q1desktop/q1frames.h`): the WSI hands its swapchain images to q1apps, which gives them to
  SteamVR as the overlay's texture; no CPU copy is left (there were about nine). Dropped idle / hover 65 / 68 % ->
  35 / 53 %, later 27-32 / 41-45 %; q1apps 56 -> 6 % of a core. Installed by `device/holo-flatpak-gpu.sh`
  (`QUEST1_WSI_DIRECT=1`): as installed, idle 20-31 %, hover 31-50 % (two runs each); Steam starts with the shim.
- **What bounds it now: Chromium's GPU-process main thread.** A Chromium trace (DevTools `Tracing`, categories viz,
  gpu, cc, media) over 5 s: Viz drew and swapped only ~24 frames a second, the GPU main thread busy 81 % of the
  time, `SkiaOutputSurfaceImplOnGpu::FinishPaintCurrentFrame` 9.3 ms and `SwapBuffers` 7.0 ms a frame. perf of that
  thread: 55 % in Chromium itself (ANGLE turning GL into Vulkan, Skia), 17 % in the blob, 4 % in our layer; stack
  samples: mostly running, 1 in 6 in `vkWaitForFences`.
- **Chromium compositing in Vulkan** (`--use-vulkan --enable-features=Vulkan,VulkanFromANGLE,DefaultANGLEVulkan`,
  Skia `GaneshVulkan`; the decoder's NV12 dma-bufs come in through our layer's modifier import, `QUEST1_VK_DMABUF`):
  GPU main thread 814 -> 283 ms a second, `FinishPaintCurrentFrame` 9.3 -> 1.95 ms, `SwapBuffers` 7.0 -> 2.5 ms,
  Viz ~24 -> ~41 frames a second. Dropped 20-27 % idle and ~35 % hover, against 28-49 % / 41-55 % with ANGLE that
  session. The picture was right in a snapshot. The headset froze (ssh dead, ping alive) a few minutes into the
  next A/B with it. **Adopted** (`device/holo-flatpak-gpu.sh`, `--use-vulkan` and the features above) once that
  was explained:
  - the freeze was our test tool's: `ytbench.py stop` stopped its systemd unit, but Flatpak moves the app into a
    scope of its own, so every test Chromium kept running, and a new launch reached the old one's DevTools port.
    It happened again at 22:13 with a memory log on `/userdata`: 44-49 `chrome` processes, six GPU processes,
    ~300 MB available and the swap busy, load 36; the headset came back by itself once they were killed. The tool
    now ends its Chromium for real. With one instance, Chromium in Vulkan held still over 5 minutes: its GPU
    process at ~67 MB of GPU memory and 73 MB of ION, 314 MB available at the lowest, nothing growing;
  - alternated A/B with the direct frames, panels on, 4 x 15 s each way: dropped idle / hover with ANGLE 41-44 /
    55-58 %, with Vulkan 27-37 / 33-42 %. As installed: 17-44 % idle, 30-39 % hover;
  - a snapshot during the pile-up showed the player solid green (a picture never written); 20 snapshots 3 s
    apart with one instance, in Vulkan and then in ANGLE: none (`greenfrac`, the share of NV12-zero green).
- Tried, no gain:
  - kgsl's dispatcher (`/sys/class/kgsl/kgsl-3d0/dispatch`: inflight 15 -> 4, context_burst_count 5 -> 2):
    alternated A B A B: 27 / 29 % idle as is, 36 / 33 % changed; hover ~42 % both. A first run that looked like
    30 -> 8 % had been taken while the safety timer had turned the panels off.
  - Steam's webhelper at nice 19: no change. Stopping it (SIGSTOP, test only) for the measure: ~30 -> 19-24 %;
    with SteamVR's vrwebhelper also stopped: 15-18 %. Not a fix, but Steam's hidden UI costs ~10 points.
  - Two more swapchain images when direct (q1apps holds two): no better in the one clean run (42 / 43-50 %).
  - Chromium cannot get a higher GPU priority than vrcompositor: the blob gives HIGH only to root (see
    quest1_compat_device.c).
- **YouTube's quality changes lost the decoder's start** (about 4 in 10 with the panels on, 3 in 10 without load in
  the test below), and the video then stayed paused. Each change opens a new decoder; the VA driver queues the
  first packets (IDR with SPS/PPS) and waits with `poll()` for SOURCE_CHANGE. libquest1_v4l2.so's own thread takes
  the driver's events as they come (it learns the stream's size and sets CAPTURE up), so the device's POLLPRI was
  often gone before the VA driver's `poll()` looked: the size known to the library ("the stream is 1280x720: CAPTURE
  is the client's now"), the client asleep until its 1 s timeout ("no packet buffer free"). Fix in
  `q1dec_poll` (src/v4l2shim/quest1_vdec.c): a client that waits for POLLPRI also waits on the library's eventfd,
  readable while a SOURCE_CHANGE waits for it (as epoll clients such as vrlink already did). Test:
  `src/v4l2shim/test_vdec_poll.c` (the VA driver's order of calls; "late" looks at the decoder only after the
  handover): installed library 7/10 and 0/10 started, fixed 10/10 and 10/10. In Chromium with the panels on, every
  decoder of a quality-switch run then started (event ~20 ms after the handover). An earlier guess (venus slow to
  start, the 1 s wait raised to 5 s) was wrong and dropped. The pauses left after a switch or two, with every
  decoder running, were YouTube's cookie dialog: the test profile is empty, and YouTube shows it again ~20 s after
  it was refused. With it refused before each switch (`qsw.py`), 10 switches in a row played without a pause.
- Chromium's probing of `/dev/video*` makes the kernel print "Bad caps for driver" warnings (`v4l_querycap`) for
  one of Meta's camera drivers: noise only.

### Memory (2026-12-12)

Test (`tabsmem.sh`, not kept): Chromium with five YouTube watch tabs at 1080p, muted, over Steam and SteamVR at rest,
the panels off; anonymous memory plus swap of every Chromium process from smaps, 20 s apart.

- **Media buffers**: YouTube fills what a media source may hold ahead, 150 MB a tab by Chromium's default. Before:
  Chromium 1330 MB (660 resident + 670 swapped), the biggest tab 368 MB and growing, MemAvailable 206-264 MB.
  With `--mse-video-buffer-size-limit-mb=40` (device/holo-flatpak-gpu.sh): 870 MB, the biggest tab 236 MB,
  MemAvailable 405-497 MB. 40 MB is still 50 s and more of 1080p60 (YouTube serves H.264 at 4-6 Mbit/s here); the
  buffer measured 28 s ahead 30 s into a video. Compressed video does not compress in zram either.
- **Memory Saver** at "maximum" savings, as a recommended policy (the Flatpak's `org.chromium.Chromium.Policy`
  extension point, written by the same script): tabs left alone are discarded and load again when shown. It works
  on time, not on memory: in a 4-minute run no tab was discarded. It is for long sessions with many tabs.
- **What is left**: five tabs still need more than the headset has. Opening them keeps MemAvailable at 100-200 MB
  for about two minutes with 300-1000 program pages a second read back from storage; q1-memguard ends one tab
  (2 kills a run with its 3 s window; with a 15 s window as a test, 1 kill after two minutes of this). Four tabs
  then run at ~440 MB available. The memory cgroup of the apps (`app.slice`, MemoryHigh 768M, cgroup v2 on this
  kernel) was hit 85,000 times over the day's tests: it pushes Chromium's own pages out first, as intended.
- **Steam's minidumps**: Steam writes one for each of its asserts the first time it is hit (at every Steam start:
  CEF crash reporting, the VR overlay of the main menu, `Plat_IsGamescope()`...) and one per crash, into
  `/tmp/dumps`, in memory, and never sends them (the upload fails). 68 asserts and 4 crashes, 57 MB, after 3.5 hours
  of tests with many Steam restarts. `q1-dumps-trim.timer` (device/holo-perf.sh) drops the asserts after 30 minutes
  and the crashes after a day, every 15 minutes: 57 MB to 6.4 MB at its first run, the crashes kept.

## Worn 2026-12-15: Chromium during a stream

The user opened Reddit in Chromium during a Steam Link VR stream. The stream held and the room view did not lag
more. No freeze of the system.

- **White page, three times**: each time Chromium restarted its GPU process ("Context was lost"). Two of the three
  followed a hardware-decoded video frame that the layer could not import: NV12 480x600 and 640x360, where
  `qnv_model` made no gralloc model buffer (sizes -1 and -1), then `vkAllocateMemory` gave
  `VK_ERROR_INVALID_EXTERNAL_HANDLE`. The 720x720, 1280x720 and 1920x1080 frames of the same session were
  imported. The third restart had no import error before it (issue #82).
  Cause, found the same day: the layer kept its gralloc model buffers (one per size and usage, two usages tried per
  size) in 4 places that it never gave back, so from the third size on no model was made. The least recently used
  model is now released for a new size, and the caller holds the lock while it uses one. Reproduced on the table with
  `tools/headset-dev/vsizes/vsizes.sh` (five sizes in turn for 60 s, 19 decoder sessions): before, 3 failed 480x600
  imports and 3 GPU process restarts; after, 0 and 0. vrcompositor, which imports the stream's frames the same way,
  ran with the new layer after a SteamVR restart. The third restart's cause is still unknown.
- **Two windows of one app** (fixed the same day: one overlay per main window, below): Chromium's task manager opened in Chromium's overlay. It hid the browser window, with
  no way back to it, and closing the overlay closed both. q1apps shows all of a client's windows on one canvas,
  main windows full size (above) (issue #83).

## Notes moved from the to-do list (2026-11-08): Steam and desktop

History of measurements, fixes and open points as they were written in docs/todo.md (the to-do list until
2026-12-15; the open work is in the GitHub issues since).

- The "+" menu's Desktop entry took several clicks (user, 2026-11-06). Found: a click during the first seconds of a
  launch signalled `q1desktop` before it had its SIGUSR1 handler and ended the desktop; a click while the last desktop
  was ending was dropped. Both fixed (docs/desktop.md); a click on the entry (DOM events) launches it once, and four
  launches 1 s apart give one desktop. Left: confirm with the laser in the headset (user).
- 2026-11-07, still several clicks with the laser (user): a click in the menu's first ~3 s was dropped by Steam while
  its icon loaders (bubblewrap) failed one after the other; the kernel now has multi-instance devpts. To confirm in
  the headset (icons in the "+" menu, one click). "Desktop" from Plasma's own menu no longer starts a nested desktop.
- Discover showed no apps and asked for flatpak (user, 2026-11-06): polkit refused Flatpak's system actions to steamos
  (SteamOS's rule wants wheel and an active seat session), so the Flathub catalogue was never deployed ("DeployAppstream
  not allowed"). Fixed in holo-frame-mode.sh's polkit rule; Discover lists Flathub's apps (checked on the desktop's
  screen). Left: install an app from it in the headset (user).
- Desktop mode launcher (user, 2026-11-05 night: failed to start again): kcminit outlived the desktop and held
  the launcher's lock; fixed 2026-11-06 (docs/desktop.md), 9 launch/close cycles and a double launch OK from a
  shell with Steam's environment. Left: confirm from Steam's "+" menu in the headset; once, the first launch
  after killing old leftovers hung 48 s (plasma_session up, kwin silent) and closed fine.
- Desktop mode (docs/desktop.md): the nested Plasma runs and shows in the dashboard (user, 2026-11-05: Dolphin
  started, the headset struggling). Open:
  - lag, and the whole dashboard freezing while the desktop is used (memory: ~2 GB swapped with Plasma and
    an app; llvmpipe threads competing with vrcompositor and the tracking);
  - start it from Steam's "+" menu (the Frame's entry is installed) and check the overlay key the dashboard
    ties to the running app (`valve.steam.desktopgame.<appid>`), the control bar's keyboard and close;
  - check the Vapor look (wallpaper, dark theme, Steam Deck logo) on a fresh user, and that the "+" menu shows
    only Desktop and user-installed apps;
  - mouse orientation, scroll and keyboard typing in the headset;
  - snapshots (/root/snap.sh) show q1desktop's overlay turned by 180 degrees while it is right in the headset
    (user, 2026-11-05; Steam's overlays are right in both): don't trust snapshots for that overlay's
    orientation, find why they differ.
- 2026-11-12 (user): desktop mode works, with Steam's virtual keyboard and the laser pointer (no physical keyboard or
  mouse tried yet); the snapshots no longer show q1desktop's overlay turned.
- Steam crashed while the desktop was used (user, 2026-11-05 ~18:07) and its VR UI did not come back:
  vrdashboard asserts "stalled cross-thread pipe (pipe is disconnected)" (/tmp/dumps), the headset deep in swap.
  The dashboard's vrwebhelper (started by vrdashboard) died with it and vrdashboard never restarted it. The
  next OpenVR client to start (here q1desktop) started a new one in its own cgroup, so stopping that client
  killed the dashboard again. Fixed 2026-11-07: quest1-frame-dashboard runs a watcher that ends a vrdashboard left
  without vrwebhelper; vrserver starts a new one (tested: all vrwebhelpers killed, the dashboard back in ~35 s).

## Notes moved from the to-do list (2026-12-05)

The entries of docs/todo.md for this area as they stood on 2026-12-05, kept here for their history; what was
left moved to the GitHub issues on 2026-12-15.

- vrcompositor crashes after a few apps opened and closed through q1apps (found 2026-12-01). Chromium (flatpak)
  opened for 20 s and closed, 12 times in a row (`chromloop.sh`, headset only): vrcompositor died 3 times in 12, each
  instance at its 3rd or 4th app overlay, about 1 s after q1apps made it; SteamVR restarts by itself, and Steam's
  webhelper sometimes dies with it. The core: SIGSEGV in vrcompositor's `RenderThread`, a virtual call (vtable slot 7)
  through a freed object, reached from a `std::map` lookup (key -> shared_ptr) in a function whose caller logs
  "Failed to create new shared semaphore" (vrcompositor 2.19.3 +0x11ac00 -> +0x11a118, call at +0x11a140). The same
  rate with: the 11-29 kernel (before the LSE rewrite, kpti=0, SW PAN off), the ION pools uncapped, the layer from
  before 2026-12-01, overlay keys made unique, surfaces reused instead of destroyed, timeline semaphores destroyed 64
  destroys later, the texture cleared and the overlay hidden before `DestroyOverlay`. With quest1-apps stopped, 0 in
  12: it takes q1apps' dashboard overlays being made and destroyed. Next: an app's overlay reused for the next app
  rather than destroyed (does a hidden dashboard overlay keep its tab?), or one test client that only creates and
  destroys a dashboard overlay with `SetOverlayRaw` thumbnails, to see whether any client does it. The thumbnail
  cannot be destroyed on its own (error 21). The user's "whole stack crashed, blue screen" of 2026-12-01 came as
  Chromium was opened during a stream.
  2026-12-03, reproduced without q1apps: `tools/headset-dev/ovloop.cpp` makes a dashboard overlay, shows the dashboard on
  it (`ShowDashboard`), uploads a 1280x720 Vulkan texture at 30 Hz, destroys it, and again. vrcompositor dies during
  the 3rd overlay, every time (15 runs of 15; SIGBUS/SIGSEGV in the deferred-release path of the 2026-12-03 abort,
  0x2cce48 <- 0x2ccf6c <- 0x2d9928 ... 0x2e18a0, so the same bug as the 2D stream abort). Its log just before:
  "Failed to import cross-process image memory" / "ImportTextureFromSharedHandle - Failed to import shared image", and
  the layer's "vkAllocateMemory 4921676 bytes, memory type 0: -3" (the blob refusing an OPAQUE_FD import of an
  overlay image's memory). What changes nothing: a thumbnail (`SetOverlayRaw`) or not, the client's image kept,
  shared by all overlays or new each time, `ClearOverlayTexture` 1 s before `DestroyOverlay`, 15 s between
  overlays, a different texture size per overlay, a new client process per overlay (the 3rd process's overlay
  crashes it: vrcompositor's own state). What avoids it: overlays never destroyed (4 of 4 alive, no crash), no
  `ShowDashboard` (probably never drawn, so never imported), no texture at all. A memory trace (test-only layer
  build): vrcompositor makes three exportable 4921676-byte images for the first overlay and the client imports them;
  the next overlays make none (vrclient reuses them), and the third makes a 3.4 MB one just before the crash.
  q1apps now parks a closed app's overlay (no tab) for the next app instead of destroying it (docs/desktop.md):
  Chromium opened and closed 12 times, vrcompositor up all along; `ovloop ... park` 10 of 10. Left: the user to
  check worn that a closed app's tab goes and the next app's comes with its own name and icon; Steam's own 2D stream
  overlay (same abort) is Valve's client: find what vrcompositor imports at that moment (the fd it gets from
  0x2cd2d0 and why the blob refuses it).

- vrcompositor aborts ("double free or corruption") when a 2D game streamed from the PC starts or closes: once in
  three (2026-12-02/03). The cores agree: vrcompositor writes a shared semaphore's name into a resource state that was
  already freed (0x2cce64/0x2ccf6c from 0x2d9928, 0x2e18a0; SteamVR 2.19.3), which restarts SteamVR. First blamed on
  the per-app VR overlay browsers that IN_GAMESCOPE opens in Steam's web UI (Frame mode, src/gamescopeid); those are
  now kept away (q1-steamui-patch, docs/frame-features.md) and the abort still came, at the 2nd stream start of
  2026-12-03 00:07:27, same stack. So it is vrcompositor's overlay create/destroy path, likely the same bug as the
  q1apps item (apps opened and closed, "Failed to create new shared semaphore"), not Frame mode. steamwebhelper's
  own double free on close is guarded (docs/steam-gpu.md, 2026-12-02).
  Core of 2026-12-03 00:07 read further (gdb on the headset): the abort is in vrcompositor's deferred-release queue
  (0x2d9af0 walks a per-frame list of {type, object}, 0x2d98d0 calls the object's deleting destructor), destroying a
  `CSharedImageLinux` (type 12; RTTI), whose own tree erase (0x2ccf6c/0x2cce64) hits the corrupted heap. That list had
  19 entries, no object twice; the heap held one more pointer to the image, next to a `CSharedResourceBaseLinux`. So a
  shared image is released while something still refers to it, and the next shared semaphore opened writes into it.
  Valve's lifetime bug, triggered by clients that create and drop overlay textures (Steam's 2D stream, q1apps):
  look for the client call sequence that leads to it (overlay texture set then destroyed within a frame?) to avoid it
  in our clients.

## Solid, rounded windows with room between them (2026-12-14)

The page, the side menu and the dock are solid. What "transparent" asked for was the cut: nothing is painted
between and around them (an 85 % version was built and rejected).

- The side menu moved to x 10..64, 12 px from the page; the menu popup is drawn on the page.
- Corners of 14 px (`CORNER`); the page's are cut after it is drawn (`Pen::cut_corners`), so no page's fill can
  square them again. Steam's own are slightly rounded (`--settings-border-radius` 10 px on a 1860 px panel in the
  headset's dashboard); ours are rounder because they were asked to be.
- cairo's pixels are premultiplied, so the overlays carry `VROverlayFlags_IsPremultiplied` for the rounded edges.
- Checked: test `the_windows_are_solid_rounded_and_cut_apart` and the preview pages. Not yet seen on the lenses.

## Three windows in the room and a grab bar (2026-12-14)

Asked for: the side menu and the dock close and curved round the user, and SteamOS's thin bar to move the dashboard.
The one 1024x608 texture is cut into overlays with `SetOverlayTextureBounds` (`bridge.cpp`, `sync_parts`):

Measured on the headset (2026-12-15): all four windows draw (a silhouette of a snapshot), and
`ComputeOverlayIntersection` gives coordinates over the whole texture, not over the cut, so every window uses the
texture's size as its mouse scale. New overlays stay empty until a picture is submitted after they are made.

| window | place, from the page | curve |
|---|---|---|
| page (`quickPanel`) | where the panel was | the user's curvature setting |
| side menu | round the page's own axis past its left edge, 12 cm nearer, facing the axis | a circle of that radius |
| dock | 9 cm under, 25 cm nearer, tipped up 25 degrees, 0.9 of its width | a circle round the eyes |
| grab bar | 10 cm under the dock; 12 px pill in 440x40, 0.5 m, grey, white and a tenth longer under the laser | as the dock |

SteamVR's dashboard, read on the headset (`/opt/steamvr`, nothing copied): its grab handle is a 12 px pill, radius 20,
that grows from 1/1.1 on hover; its distances are 0.925 / 1.05 / 1.2 m and its dashboard bar is tipped 40 degrees.
Ours keeps the panel's own distance setting, so the offsets above are chosen, not measured.

The bar: the trigger takes hold, the dashboard's place is kept in the controller's frame and it keeps facing the head
(0.8 to 4 m); haptics through `TriggerLaserMouseHapticVibration` when the laser comes onto it, on taking hold and on
letting go. Opening the dashboard again centres it in front, as before. Only in our own dashboard: with Steam's host
as the dashboard, SteamVR places and moves the panel. Not yet judged worn (clicks on each window, drag feel, haptics, offsets).

## The dashboard's loop on the panels' vsync (2026-12-15)

Asked for: 75 fps exactly and smooth motion — moving the dashboard showed small steps. The panels cannot scan at
75 Hz: `q1_panel_rate()` (`quest1_refresh.h`) is 72 (or 90 with the 90 Hz panel mode), and the measured rate is
71.82 Hz (`/run/monado/quest1_vsync`, 13.924 ms, docs/performance.md 2026-11-09). A 75 Hz loop would beat against
71.82 Hz 3.2 times a second and step more, not less. The steps had two causes in `q1-panel`:

- The loop slept `13.9 ms` (or 25 ms idle) from its own clock, so it drifted against the 13.924 ms vsync: about every
  0.6 s a vsync showed the same transform again and the next showed two at once. It also used `thread::sleep`, which
  woke up to a few ms late under SteamVR's load.
- Every drag tick re-sent the window cuts, sizes and curvatures with the transform: 16 extra `SetOverlay*` IPC calls
  per tick (`cut`, `sync_parts`), and the controller pose was sampled at prediction time 0.

Now (`bridge.cpp`, `lib.rs`): `frame_tick` / `frame_wait` read Monado's vsync page (the one `driver_quest1` and the
layer use) and wake `clock_nanosleep(TIMER_ABSTIME)` 1 ms after each of the panels' vsyncs, one update per displayed
frame, with a free-running grid of the measured 13.924 ms period when no page exists (no headset, panels off). The
grab bar's hover already enters that pace (`grab_hot`), so the press and the first move of a drag wait one vsync, not
25 ms. `sync_parts` sends only the four transforms while the anchor moves and the cuts/sizes/curvature only when the
layout changes or `grabLit` toggles; `device_pose` predicts one panel period ahead. `visible()` is called once per
loop instead of twice. Checked: Rust tests 57/57, `bridge.cpp` compiles with the public OpenVR header and -Wall.
**Not checked on the headset** (unreachable when written): actual drag smoothness and frame timing.


## Media, Chat, Store and Downloads after the web copy (2026-12-15)

Asked for: the four pages like the local web copy of SteamUI. Measured there (numbers only, nothing copied; our page
is 948 px wide where the web one is 1752, so the widths scale and the heights and type sizes are 1:1):

- Downloads: a 240 px band (`#2b3037`) with the game art fading into it, the title, a NETWORK figure, a "Downloading"
  line with the percent, a 4 px progress bar, the time left, and a white 36 px pause square. The lists below use
  rows with a 136x64 thumbnail, an 18 px title and an 11 px uppercase detail. No "Clear All" (no such command here).
- Chat: a 300 px list with a 140 px header block, groups "In Game", "Online Friends" and "Offline" with counts,
  44 px rows with a 31 px avatar, a status bar and coloured names (green in game, blue online, grey offline).
- Store: a 46 px menu strip (`#182535`: Browse, Recommendations, Categories, Hardware, Ways to Play, Special
  Sections, and a search field with a blue button) over a `#1c232f` body. The front is a native approximation of
  Steam's web store (our featured lists), not the proxied web page.
- Media: 330x184 tiles with a bottom fade, the game name (14 bold) and "Screenshot" (12); white focus outline.

Checked: Rust tests 57/57 and the preview pictures of the four pages. **Not checked**: the Media caption grid (the
preview sample has no screenshot files) and the pages on the lenses. Not matched: PEAK/DISK USAGE and the
"Installing files" bar (no such data), "Auto-updates enabled", six filter icons in Chat (we have three), the time
ago in the Media captions.

## VR Settings: SteamVR's whole settings tree (2026-12-15)

Asked for: SteamVR's advanced settings panel as a settings page, Valve internals included. New page "VR Settings" in
the settings list (after Power): `vrsettings.rs` reads SteamVR's defaults file on the headset at run time
(`/opt/steamvr/resources/settings/default.vrsettings`, Valve's, never copied here) and the user's
`steamvr.vrsettings`, and merges them into sections and keys (types from the JSON). `ui/vr_settings.rs` draws a list
of sections, and a section's keys as cards: a switch for a bool, a minus and a plus (1, or a tenth of the default)
for a number, a text shown as it is, a "Default" button once a value differs. Values are read and written live
through IVRSettings (`setting_get` / `setting_set` in bridge.cpp), so a change acts at once. "Valve internals"
(switch at the top, off by default) adds the drivers' sections (`driver_*`) and the ones SteamVR wrote on its own.
**Held, shown but not changed** (`vrsettings::held`): the whole `dashboard` section (device/holo-frame-mode.sh
rewrites it at every SteamVR start) and `steamvr` motionSmoothing, supersampleScale, supersampleManualOverride,
renderTargetMultiplier and renderSystemLayerInDistortPass (AGENTS.md section 2). Checked: Rust tests 58/58 (the tree
merge has its own) and the preview pictures; the tests stub IVRSettings, so reading the real tree is checked only on
the headset.

## The rail after the screenshots of Steam Link VR (2026-12-15)

`screenshots/` (Steam Link VR's own dashboard on a Quest, kept for reference, personal data in them: never commit
new ones) shows the menu as eight entries in one box (Home, Library, Store, Friends & Chat, Media, Downloads,
Steam Settings, VR Settings) with Power in a box of its own under it; expanded, the same list with names. The rail
now has that: VR Settings (the headset glyph) replaces the avatar cell, Power is apart (bridge.cpp `RAIL_PART` is
taller). The profile is no longer in the rail. Still different from those screenshots: the taskbar there is four small
buttons (keyboard, share, display, three dots) under the page, ours is the wide dock; the VR Settings page there is
SteamVR's own (General, Play Area, Dashboard, Controllers, Video, Audio, Startup / Shutdown, Developer, Steam Link,
with Advanced Settings Hide / Show), ours lists the settings tree. Checked: tests 58/58 and the previews.

## Taskbar and VR Settings after the screenshots (2026-12-15)

The same screenshots (Steam Link VR on a Quest) show a taskbar of four small dark buttons under the page: a keyboard, a
box with an arrow out, a screen with a chevron under it, three dots. `dock()` is now that (hand-drawn glyphs in
pen.rs; they open Search, VR & My PC, My PC (or back to the PC's screen while streaming) and the quick settings). The
wide bar with volume, Wi-Fi, notifications, batteries and clock is gone: volume and brightness are in the quick
settings, Wi-Fi in Settings > Internet, batteries on Power; the clock and the notifications have no place any more.

VR Settings is SteamVR's own window: nine pages on the left (General, Play Area, Dashboard, Controllers, Video, Audio,
Startup / Shutdown, Developer, Steam Link), "Advanced Settings Hide / Show" under them (SteamVR's own
`steamvr/showAdvancedSettings`, read and written live), and each page's lines with an Off / On switch or a minus and
a plus. The keys come from SteamVR's schema and defaults on the headset (`settingsschema.vrsettings`,
`default.vrsettings`); advanced lines show with Show; the dashboard section and the render settings are held
(vrsettings.rs). Developer is the whole settings tree (the 2026-12-15 page above), Steam Link the `vrlink` section.
Checked: tests 58/58 and the previews. Not checked: the values read live on the headset.

## Icons from an open pack (2026-12-15)

Asked for: real icons, not hand-drawn ones. `src/dashboard/vr/tools/gen_icons.py` fetches 42 icons from Google's
Material Icons (Apache 2.0) and Pictogrammers' MDI (the headset, Apache 2.0) and writes
`src/ui/material_icons.rs` as cairo path operations; `pen.rs` `material()` maps each `Icon` to one and draws it
1.2 times the box (Material's glyphs fill 18 of 24 units). The licence is in `src/ui/icons/`. Steam's logo stays hand
drawn (no open pack has it). The older hand-drawn arms and Steam-geometry consts in `pen.rs` are now unreachable
fallbacks and can go. Checked: tests 58/58, previews of the library and VR Settings.

## The side menu: small, translucent, stuck, extendable (2026-12-15)

Asked for: the left menu small, extending, close to the dashboard, stuck to it, transparent. Now (`chrome.rs rail()`,
`rail_peek()`, bridge.cpp `sync_parts`): the box is #0e141b at 60 % (the room shows through; the page, the dock
and the grab bar stay solid, as asked earlier), its icons 54 px apart, drawn from y 44 so the avatar and the eight
pages end inside the page's height; the overlay is carried 3 cm nearer than the page and 3 px from its edge (was
12 cm and 12 px). Pointed at, it extends to the right over the page's edge with the names (190 px, 88 % opaque,
drawn on the page's overlay; its zones are registered first, since the first target under the laser wins). It folds
back when the laser leaves. Checked: tests 58/58, previews (`rail-peek`). Not checked: on the lenses.

## Home after the pictures of SteamVR's dashboard (2026-12-15)

Pier's two pictures of SteamVR's own dashboard are the reference ("this is how I exactly want the dashboard to be").
Home now follows them: no Play buttons under the row of recent games (the game's page keeps them); a download mark
before "NOT INSTALLED" and the green play mark before the playtime; a dark "VR" tag in the corner of a VR game's
art; the news cards carry "NEWS" in blue capitals above them and "POSTED Mon, September 11" under the title. The
dock (menu, profile, volume, white Steam block, screen, bell, Wi-Fi, batteries, clock), the side menu with the
avatar first, and VR Settings were matched earlier the same day. Checked: tests 59/59, previews.

## The dock item by item after SteamVR's (2026-12-15)

From the same two pictures: the dock is a lighter grey than the page (#262b32); on the left the menu, a standing figure
(recentres the dashboard, `ResetPanel`) and the volume; in the middle the Steam block (white while Home is open), the
screen (VR & My PC) and, with Steam's own dashboard available, its button; on the right the player's avatar (the
profile), the bell, the two controllers (a hand-drawn tilted controller, Material has none) with their batteries
under them, and the clock at 18 px. Gone from the dock: Wi-Fi (Settings > Internet) and the headset's battery (Power
page and quick settings). The figure comes from Material Icons (`accessibility_new`, tools/gen_icons.py). Checked:
tests 59/59, previews.

## The page: the web copy, not the blue of SteamVR's pictures (2026-12-15)

For an hour the page was Steam blue (#1d2f42) with Home's rows tightened after Pier's two pictures of SteamVR's
dashboard. Pier then asked for the web copy again (nine screenshots of it): the page is back to its #090e13 and
Home's rows to the web copy's numbers. Where the two references differ, the web copy wins; the dock, which the web
copy does not have, stays as in SteamVR's pictures.

## The dock's marks after the pictures (2026-12-15)

Zoomed on the dock of both pictures: SteamVR draws "bring the dashboard here" as a person standing on a ring, the
desktop as an outlined monitor, the Steam button's mark as a solid disc with a ring and a smaller ring joined by a bar,
and each controller's battery as an outlined battery with a nub, outline and fill in the level's colour (green, red
when low). These four are drawn by hand in `pen.rs` (no Valve art); Material's filled person and monitor are no longer
used for them. Checked on the previews; not seen on the lenses.

## Home and Library after the web copy's screenshots (2026-12-15)

Pier's nine screenshots of the web copy, compared page by page:

- Home, What's New: "Recently updated on this device" first (18 px / 500, white), 300x106 cards at white 15 % with
  the game's 32 px picture and name (16 px), then a 42 px band at white 5 % with the size (12 px, #dcdedf) and
  "Updated Today at 4:31 PM" (12 px, #8b929a); cards every 338 px. The sizes and times come from the app manifests'
  `SizeOnDisk` and `LastUpdated` (`device::updates()`), games updated in the last 7 days. The news cards follow.
- Home, Friends: no Favorites row; the web copy starts with the friends playing.
- Library: the tabs are the web copy's ALL GAMES, INSTALLED and NON-STEAM (a shortcut's app id has its top bit set),
  not our PC GAMES and RECENT. The capsules lose our PC and VR tags; a green dot and the number of friends playing sit
  at their bottom left, as in the web copy.

Checked: `cargo test` (61 pass) and the previews. Not seen on the lenses.

## The store's sections after the web copy (2026-12-15)

Pier's screenshots of the web copy's store: under the featured game come "Coming Soon" (three wide), "Popular
Titles" (two large, then three a row), "New & Trending" as rows on the store's grey-blue (#546270) and the specials.
Each picture stands on a 30 px black strip with its price on the right: "Free To Play", a plain price, or a sale as a
lime box (#a1cd44, dark text #121708) with the old price struck out above the new one. The fetch now also reads
`coming_soon` and each item's `original_price` from `featuredcategories`. Checked on the previews; not seen on the
lenses.

## Downloads after the web copy (2026-12-15)

Pier's screenshot of the web copy's Downloads: no buttons in the top bar; a band with the game's picture fading into
the page and, on the right, NETWORK, PEAK and DISK USAGE, "Downloading data" with the bytes and a blue bar,
"Installing files" with the percent and a green bar, the time left as "Estimated 06:51 remaining" and a blue pause
square. Below, Up Next (with AUTO-UPDATES ENABLED on the right, and NEXT beside the first game's button) and
Completed (with a Clear All button and "COMPLETED: TODAY 4:30 PM" per game); each game shows its size, no Remove
buttons. `q1-ui downloads` now also reports each game's bytes done and total, the peak and disk speeds and the time
a download finished; `q1-ui download clear` takes every finished game off the list. Checked on the preview and the
unit tests; not seen on the lenses.

## Steam's own settings pages after the web copy (2026-12-15)

Pier's twelve screenshots of the web copy's Settings, compared with the pages `steam_settings.rs` draws:

- No card saying "These are Steam's settings, as they are now" at the top of a page: the web copy has none.
- Voice: "Voice Input Device" / "Voice Output Device" (default "Default"), the microphone test with its level bar, the
  gains with "(My microphone)" / "(My friends)" under them, the transmission type and the threshold as bars of choices
  (the chosen one blue; Steam's default shown while its key is unknown), "Mute toggle hotkey assigned as" with "None",
  and the Advanced Settings (echo, noise, automatic gain, "Copy Voice Logs To Clipboard").
- Keyboard: the theme card with its note, "Visit the Points Shop", Haptics and both locations, Active Keyboards with
  "English QWERTY / Current Layout", and the eight quick chat options with Steam's default words.
- Accessibility: the UI Scale slider across its card with "SMALLER TEXT" and "LARGER TEXT" under its ends.
- Notifications: SHOW TOAST / PLAY SOUND columns of two switches per row, the flash-window bar, and every group of the
  web copy (Store News, Personal Activity, Wishlist Activity, Developer / Game News) with "Email" menus.

Not done: System's About and Steam version rows, Internet's advanced settings and the Audio page (those pages are the
headset's own controls here), Controller (the web copy has only "Add Controller"), and the menu's icons for Cloud,
In Game, Family and Remote Play. Checked on the previews; not seen on the lenses.

## The rest of Steam's own settings after the web copy (2026-12-15)

Fourteen more of Pier's screenshots: Friends & Chat, Downloads, Cloud, In Game, Family, In-Game Voice, Game Recording,
Home, Library, Store and Interface now carry the web copy's names and notes word for word ("... (requires restart)"
in the name, "Game File Transfer over Local Network" as a switch, "Limit download speed" as a switch, Chat Font Size
as a bar, the shortcut keys' own words, Family's full-width button, the In-Game Voice mic card with its "Select Device"
button, the recording modes' sentences, Home's info card). Long notes wrap on two lines. Not drawn: the nickname preview
under "Append nicknames", the red low-disk warning of Game Recording (it depends on the disk), the Remote Play page
(the headset's own stream options here). Checked on the previews; not seen on the lenses.

## The settings menu's icons after the web copy (2026-12-15)

The menu beside Steam's settings now uses the web copy's marks, from the same open pack as the rest (Material Icons,
`tools/gen_icons.py`): RSS for Internet, a drive for Storage, a microphone for Voice and In-Game Voice, a gamepad for
Controller, a keyboard, accessibility, an alert circle for Notifications, a cloud, picture-in-picture for In Game,
people for Family, cast for Remote Play and a REC mark for Game Recording. A name too long for its row is set at 13 px
instead of being cut. The taskbar's menu and bell take the web copy's bar grey (#8b929a, 20 px).

## Settings: a scroll bar on the menu, the web copy's rows under the headset's own pages (2026-12-15)

The settings menu shows a scroll bar when it is longer than the page (it already scrolled with the laser over it).
System, Audio and Controller keep the headset's own controls and now carry, under them, the web copy's own rows from
Pier's screenshots: language, Updates, Beta Participation, About and the Steam versions with "Third-Party Licenses and
Source Code" (System); Output and Voice with their devices (Audio); Connected Controllers and Advanced Settings
(Controller). The hostname is left out (personal data). Checked on the previews; not seen on the lenses.

## Internet, Remote Play and the nickname preview (2026-12-15)

Internet is "Active Networks" (the headset's own network list) then the web copy's Advanced Settings: Offline Mode
("There is no active Internet connection"), HTTP Proxy and Delete Web Browser Data. Remote Play keeps the headset's
stream options and adds, under them, the web copy's Enable Remote Play and its Learn More row. "Append nicknames to
friends' names" shows its sample chip. Left out on purpose: Game Recording's red low-disk warning, which depends on the
disk's state. Not seen on the lenses.

## Developer switch "Keep VR running" (2026-12-15)

VR Settings > Developer has a switch that keeps VR open with nobody wearing the headset, for development and tests
(until now: a hand-made `QUEST1_IGNORE_PROX` drop-in, restarts and cleaning up afterwards). How it works:

- The panel (user `steamos`) creates or removes `/run/quest1-devvr/on`. `/run` is tmpfs, so the switch is **off after
  every boot** and can never strand a headset that someone wears again.
- `device/holo-dev-vr.sh` installs `quest1-dev-vr.path`, which notices the flag and runs `quest1-dev-vr sync` as root:
  it writes a volatile Monado drop-in (`/run/systemd/system/monado.service.d/zz-dev-vr.conf`,
  `QUEST1_IGNORE_PROX=1`; Monado reads it at start only), then restarts Monado and SteamVR through the shared lock
  (`q1restart.sh main`). The frame settings already set `power/pauseCompositorOnStandby=false`.
- The panels stay lit unworn (OLED burn-in), so `quest1-dev-vr-off.timer` turns the switch off 2 hours after it was set.
  Brightness is left to the user: set it to the minimum before leaving the headset on.

## Steam's settings written back (2026-12-16)

`q1-ui settings` now reads every key the panel's rows use, plus `@regions`, `@hours`, `@mics`, `@outputs` for the
region, auto-update-hour and device lists and `_toasts`, Steam's two-character (all toasts, in-game toasts) pair.
`q1-ui set <key> <value> [kind]` writes a value back into the running client: `GetClientSetting(key)[1](v)` for the
`CMsgClientSettings` keys (the kind is `b`, `i`, `f`, `s`, `u` or omitted to keep the current type), the community
preferences for `bParenthesizeNicknames`, `eTextFilterSetting` and `bTextFilterIgnoreFriends`, the friend-settings
list, the voice interface's setters for the ten `voice_*` keys (including the mutually exclusive push-to-talk and
push-to-mute modes), `SteamClient.RemotePlay.SetRemotePlayEnabled` for `enable_remote_play`,
`SteamClient.Messaging.PostMessage("LibraryCommands", "ToggleDockedMode", ...)` for `bSingleWindowMode`, and
`_clear_download_cache` for the cache button. Keys are checked to be plain names (`[A-Za-z0-9_@]`, at most 96
characters) and the call reports success or throws; a wrong write shows "That setting could not be changed".

In the panel every row that has a key is now live: a switch or paired toast/sound toggle writes at once, a bar picks
its cell, a menu opens a sheet of its choices over the page, a slider follows the laser and commits its quantised
value on release, a text or number row opens the on-screen keyboard (with a number check), and `_toasts` is one
menu of three choices ("Anytime", "When I'm not in-game", "Never"). The row takes the new value at once and the page
is re-read from the client once the write returns. Downloads' speed limit is entered in kilobytes per second, as
Steam shows it, and saved as kbit/s (times 8), switching its heading to kilobits if `download_rate_bits_per_s` is 1.
The Accessibility page now also has Minimum Font Size, High Contrast Mode, Reduce Motion and Mono Audio; the same
pass filled the remaining row tables (pages 5, 7-14, 16-21 and the web copy's extras under System, Audio, Controller
and Internet). Rows with no setting key found stay display-only: keyboard theme, haptics and initial locations,
microphone test/hotkey/copy logs, the Store/Personal/Wishlist notification menus, the Store page's Manage buttons,
Remote Play's FAQ and the Controller add/advanced buttons. Checked: `cargo test --lib` in the panel (63 pass, 2
ignored), `cargo test` in `src/ui-services` (8 pass, 1 ignored), the settings previews, and the arm64 cross-build of
both. Installed on the headset 2026-12-16 (panel and `q1-ui` replaced with a backup in `/var/tmp/q1dash`,
`quest1-home` restarted through `q1restart.sh`): `q1-ui settings` returns the JSON and
`q1-ui set accessibility_minimum_font_size 1 i` then `0 i` reads back 0 -> 1 -> 0 (a bad kind is rejected). Not yet
seen on the lenses.

## Steam's dashboard icons: where they come from (2026-12-16)

Steam's dashboard draws its icons as inline SVG components in `steamui/sp.js` (module 69385, about 493 of them,
mostly in a 36x36 or 24x24 box with the colours in the path): Valve's own artwork, not an open pack, and `steamui/`
ships no icon font or SVG files. Per the repository rule (no extracted Valve assets), the path data is not copied;
the panel keeps its open-pack icons (`tools/gen_icons.py`: Material Icons and MDI) mapped to the closest match for
Steam's settings tabs: Internet -> Material `rss_feed` (Steam's arcs), Storage -> MDI `harddisk`, Cloud -> MDI
`cloud-sync`, Game Recording -> MDI `record-rec`, Library -> MDI `view-grid` (four solid squares, also in the rail),
Family -> Material `family_restroom`, Store -> Material `shopping_cart`, Power -> Material `bolt` (the settings tab
and the headset's Power page), Accessibility -> Material `accessibility`, Notifications -> Material `error`, Voice
and In-Game Voice -> Material `mic`, Remote Play -> Material `cast`, In Game -> Material `picture_in_picture_alt`,
Controller -> Material `sports_esports`, Keyboard -> Material `keyboard`, Downloads -> Material `download`,
Settings -> Material `settings`. `tools/gen_icons.py` regenerated `material_icons.rs` (54 icons). Checked on the
previews and `cargo test --lib`; not yet seen on the lenses.

## Orbit: Steam's fonts and icons at run time, the layout of the headset captures (2026-12-16)

The panel is now called Orbit. It takes Motiva Sans from the running Steam client (`q1-ui fonts`, a pipe into memory)
and its icons from the installed client (`steamui/sp.js`, read in bounded 32 KiB pieces) and SteamVR's dashboard
SVGs; nothing of Valve's is in the repository or written to disk. Layout follows the headset captures: a small rail that
opens to the left, a wide dock, 2 px corners; Steam's own dashboard is in Quick settings. Merged with the 90 Hz refresh
row. Checked: 65 tests; installed on the headset, 59/59 icons resolved, `q1-ui fonts` returns the four faces, q1-panel
PSS 21 MB just after start (33 MB for the previous build after an hour, so not a like-for-like comparison). Not yet seen
on the lenses.

## Performance and VR & My PC: SteamVR-metrics graphs and detail (2026-12-17)

Both pages read `device::Detail` (`src/dashboard/src/device.rs`), sampled every 2 s while options, Performance,
Power, VR & My PC or PC Games are open: CPU load, GPU busy %, memory used/free/swap, the panel's measured fps and
refresh, SoC and battery temperatures, GPU current/max clock, little/big CPU clocks, battery power in watts, and the
Wi-Fi link (`iw dev wlan0 link`: dBm, Mbit/s, band; run only while a page shows it). While Performance is open the
sample also asks `bridge.cpp` `perf_stats` for SteamVR's cumulative compositor counters, the same ones `q1-perfhud`
reads (`VRCompositor()->GetCumulativeStats` over the last ~2 s, reset when the gap exceeds 10 s): fps, application
and compositor GPU ms per frame, reprojected share and dropped frames. `Pen::graph` draws Steam's
performance-overlay style graph (three faint grid lines, a 2 px line, fading area, newest at the right edge);
`Panel::perf` keeps the last 60 readings (two minutes) in ring buffers, reset when Performance or VR & My PC is entered
from outside that group, and filled by `record_stats` on each tick.

Both pages keep the dashboard's own palette and type: only `PANEL`/`BORDER` cards with 2 px corners, `LIGHT` bold
values, `SUB`/`MUTED` sentence-case labels, and the existing `BLUE`/`GREEN` accents (no new colours, no tracked
uppercase headings like the tab strips).

- Performance (`ui/settings.rs`): four cards in two columns (Processor and Graphics in blue, Frame rate in green with
  the panel's target line and average/low, Memory used in blue) each with the reading in large type, a clock or
  frame-time note, the two-minute graph, and average/peak; then the eight-cell strip (temperature, GPU clock, CPU
  clocks, power draw / Wi-Fi, frame time, GPU app + compositor time, reprojected and dropped). Tracking, room view and
  Steam Link VR state are one line at the top right. Modelled on SteamVR's metrics overlay.
- VR & My PC (`ui/remote.rs`): the connection card gains a fact strip under a divider - stream name and Flat/VR mode,
  active screen preset and its size/distance, Wi-Fi signal with a 2-minute sparkline, headset refresh and power draw
  with a frame-rate sparkline. Screen and Presets cards use the same small sentence-case labels; the five "Start on
  the PC" tiles are sized to the page width (the fifth used to run off the right edge). The PC Games tab is unchanged.

Checked: `cargo test --lib` (66 pass, 2 ignored), previews regenerated (`performance.png`, `remote*.png`, `pc.png`),
arm64 cross-build. Not yet on the headset (the user asked to keep it off until approved): the new `perf_stats`
counters in particular have only been build-checked, not read in a running SteamVR.

## Orbit on Quest 1, Settings and PC streaming (2026-12-16)

This revision supersedes the graph and settings layouts above. The headset captures (screenshots 10 and 11)
show different layouts for Steam and SteamVR. At the panel's scale the Steam sidebar now occupies 192 px
with 32 px entries. System opens with language, software updates, beta participation, the 24-hour clock and
About. The headset controls follow without duplicating the clock. About uses one line per value because six
values in the old four-column strip exceeded the overlay. The client language menu and the update check
use `q1-ui system-info` and `q1-ui set` in the existing Steam process. The channel is read-only. Orbit's
own strings remain English. The dashboard never requests an update check on its own.

VR Settings fills the page without a search bar. It uses joined Off and On controls, a separate Advanced
Settings selector, and the IPD HUD control. The bridge asks OpenVR for its recommended render target
when the settings cache is loaded. The per-eye size and resolution mode have no write targets. SteamOS
keeps control of resolution and motion smoothing. The Steam Link tab now resolves the same IVRSettings
section for reads and writes as its entry under Developer. Changes invalidate or refresh the other view's cache.

VR & My PC separates the connection actions, live signal and refresh readings, screen geometry, presets
and launch tiles. The preset diagrams use Cairo paths. Custom dimensions clear the matching-preset
highlight. Performance gives the frame-rate trace the full width, separates frame budget from measured
application and compositor GPU times, and reports used memory as total minus available. The PC games
grid, picker and standalone bar no longer request the Wi-Fi link or refresh the graph history. These changes
leave both dock layouts in place.

Verification on 2026-12-16

- 69 panel unit tests and 9 helper tests passed. Four targeted tests for PC actions, graph
  history, VR settings and the language picker also passed on arm64. The separate renderer test produced
  80 previews on Linux and again on the Quest CPU, with synthetic data and the OLED panels off. The Quest renderer resolved
  59/59 Steam icons and 4/4 font faces. Mean warm CPU drawing times over 20 paints were 4.16 ms for
  VR General with Advanced visible, 4.97 ms for System, 6.07 ms for Performance and 8.47 ms for
  VR & My PC disconnected. The desktop and VR connection states took 7.84 and 7.13 ms respectively.
  These timings exclude Vulkan upload and display presentation.
- A read-only OpenVR probe returned 1496 × 1664 per eye and read the IPD HUD, resolution override and
  advanced controls. The first compositor sample established a baseline and the second returned counters
  two seconds later. Steam reported 30 languages, an update channel and the update-check method.
  No updates, language changes or VR setting writes were requested.
- Built both Rust targets and the C++ bridge for arm64. Linked on the headset and installed the helper
  and panel atomically with backups. Only quest1-home was restarted, under the shared lock. With the
  panels off, proportional memory was 31,673 KiB before and 21,691 KiB shortly after restart. The cache
  ages differ, so this does not establish a memory saving. The new process used 14 ticks at 100 Hz in
  10 s asleep. Live PC streaming, lens appearance and display frame timing still need a worn session.

## Native UI sounds in Orbit (2026-12-18)

Orbit now plays SteamVR's dashboard UI sounds itself rather than relying on SteamVR's web UI. The sounds
are read at run time from the installed SteamVR, as the fonts and icons are: `/opt/steamvr/resources/webinterface/dashboard/sounds/`,
falling back to `<steam root>/steamapps/common/SteamVR/...`. No Valve asset is in the repository or written
to disk. `src/dashboard/vr/src/sound.rs` holds the mapping from SteamVR's `SoundEffects.Sources`:
`ControlBarButtonClick`, `ButtonClick` and `GrabRelease` use `deck_ui_misc_10.wav`; `VolumePreview` uses
`volume_change.wav`; `PagedSettingsNavigation` uses `deck_ui_navigation.wav`. SteamVR's silent dashboard
sounds (open, close, surface click, grab) play nothing.

Steam's `enable_ui_sounds` client setting gates every sound and defaults to on when the row is absent. The
setting is included in `q1-ui settings` (`src/ui-services/src/stream.rs`, checked by a targeted test), is
read from the Steam Settings page rows and cached in the panel, and is updated immediately by
`steam_set_row`.

Sound targets are kept in parallel with hit targets in `ui.rs` (`target_sounds`, `bar_sounds` and the
`sound_scope` category). Ordinary accepted buttons, toggles, choices, pickers, menu items and text-field
actions play `ButtonClick`; dock and quick-panel controls play `ControlBarButtonClick`; settings sidebar
entries and VR settings-page navigation play `PagedSettingsNavigation`. Sliders are silent while dragged;
on release a volume slider (`Store::Level`, including Steam's voice gain keys) plays `VolumePreview` and
any other slider plays `GrabRelease`. Popup backdrops are silent, and only one sound plays per accepted
click: rejected, busy or disabled targets and backdrop dismissals make none. Playback runs off the UI
thread through the first available of `paplay`, `pw-play` or `aplay` with a timeout and a clean
environment, and stops quietly when there is no sound server or player.

Verification: `cargo test --lib` in `src/dashboard/vr` (77 passed, 2 ignored), `cargo test` in
`src/ui-services` (9 passed, 1 ignored) and `python3 tools/ci/pr_checks.py origin/main` (0 errors).
Installed on the development headset on 2026-12-18 (both binaries atomically, backups in
`/var/tmp/q1dash-1218`; only `quest1-home.service` restarted through the shared lock; `q1-ui settings`
reported `enable_ui_sounds` = 1). The user confirmed the sounds work on the headset while wearing it.
