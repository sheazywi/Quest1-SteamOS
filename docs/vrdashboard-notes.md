# SteamVR's dashboard: how the original works

Behaviour and interface notes for matching it with our panel (Orbit, `src/dashboard`). Made 2026-12-16 on SteamVR
2.19.3, read-only: nothing on the headset was changed and The first pass did not start the web dashboard. A second pass
the same day, with Pier's go, ran it for a few minutes and read its layout (section 7); it is off again. Valve's code is described here, not copied.

Tags: **[live]** read on the headset 2026-12-16; **[static]** read in SteamVR's files on the headset the same day;
**[doc]** measured earlier, in the page named; **[inferred]** my reading of the above, not observed.

## 1. In short

"The dashboard" is not one program:

| Piece | What it is |
| --- | --- |
| `vrwebhelper` (8 processes) | SteamVR's Chromium. **It draws the dashboard**: bar, pages, keyboard, toasts, power menu, room setup. [doc: desktop.md, boundary.md] |
| `vrdashboard` (406 KB binary) | A small C++ helper that links the Steam API. No UI of its own: Steam connection, app launching, localisation, console. [static, partly inferred] |
| `vrserver` | Restarts `vrdashboard` when it dies, keeps the dashboard state, serves the web UI's socket on `127.0.0.1:27062`. [live, static] |
| `vrcompositor` | Composites the overlays, ray-casts the laser. |
| Steam (`steamwebhelper`) | Draws **Steam's** VR pages itself and hands them to SteamVR as `valve.steam.gamepadui.*` overlays. [doc: steam-quick-menu.md] |

`vrdashboard` is not needed for the STEAM button, the page or the bar: the web helpers and `enableDashboard` are.
[doc: desktop.md 2026-12-13]

## 2. Processes and memory

Earlier measurements with the dashboard on [doc]:

- vrdashboard + 8 vrwebhelpers: ~525-550 MB RSS; stopping them raised `MemAvailable` by 643 MB (desktop.md, 2026-12-13).
- vrwebhelpers 230 MB PSS with the dashboard shown and still (performance.md, 2026-12-04).
- ~560 MB of which 274 MB GPU memory (PSS + swap + KGSL, performance.md, 2026-11-05).
- Each OpenVR Vulkan process carries a 256 MB transfer ring (backed on first touch since our kernel patch).
- GPU: ~2.4 ms a frame for SteamVR's UI with the dashboard open during a stream (performance.md).

Today, dashboard off [live, RSS]: `vrcompositor` 255 MB, `q1-panel` 51 MB, `vrserver` 46 MB, `q1apps` 10 MB, no
`vrdashboard`, no `vrwebhelper`. Steam's own `steamwebhelper` processes (20-314 MB each) still run. `MemAvailable`
1525 MB.

## 3. Start-up and life cycle

1. `vrserver` starts. Settings are those `quest1-frame-settings` writes before it.
2. Each OpenVR app that connects makes **vrclient** decide whether to start the dashboard. It reads
   `dashboard.enableDashboard` and `STEAMVR_WEBHELPER` then, with no restart ("Skipping VRDashboard startup because of
   settings" / "Skipping vrwebhelper init"). [doc, static]
3. The web helpers start through `bin/vrwebhelper/linuxarm64/vrwebhelper.sh`: it needs an X server (ours: `:1`, or it
   quits), we add `nice -n 10`, the camera-test shim, and CEF debugging on `127.0.0.1:9333` if `/tmp/q1-webdebug`
   exists. [static]
4. `vrdashboard` is started by vrserver again whenever it is missing. It does **not** restart a dead web helper: it
   asserts "stalled cross-thread pipe" and the dashboard stays gone; `vrdashboard-run` covered that. [doc: desktop.md]
5. When Steam connects, vrserver logs "Connected to Steam, calling StartVRDashboard", and `steamwebhelper` then connects as a
   background app. This starts **Steam's** VR UI, not `vrdashboard`: it happens with SteamVR's dashboard off. [live,
   vrserver.txt]
6. Steam's page is ready when the overlay `valve.steam.gamepadui.main` exists (`vrdash show --wait`).

Switch-off used here: `dashboard.enableDashboard=false`, `steamvr.startDashboardFromAppLaunch=false`,
`STEAMVR_WEBHELPER=0`, unit `quest1-frame-dashboard` inactive. [live]

## 4. What vrdashboard itself does [static, meaning inferred]

- Uses `IVRMailbox_002` (and names `vrcompositor_mailbox`), overlay, settings, applications, input, chaperone and
  screenshot interfaces.
- Links `libsteam_api` and Steam's private SteamVR interface (`SteamSteamVRPrivate001/002`), registers for persona and
  Steam-shutdown callbacks, sends `steam://vr_connection_ready/`.
- Has a `startOverlayAppsFromDashboard` setting, a console manager, `webhelper_*` localisation loading, and launches
  things outside Steam's container with `steam-runtime-launch-client --alongside-steam` / `xdg-open`.

## 5. The web pages vrwebhelper loads

`resources/webhelperoverlays.json` is the registry: a page, an overlay key, a kind and a mailbox that creates it on
demand. Pages are in `resources/webinterface/dashboard/`. [static]

| Page | Overlay key | Kind | Pixels | Created by |
| --- | --- | --- | --- | --- |
| `systemui.html` (bar, tabs, power, settings, room setup) | `system.systemui` | overlay | 1860x2048 | at start |
| `keyboard.html` | `system.keyboard` | overlay | 1920x1080 | mailbox `keyboard_vrwebui/main` |
| `notificationtoast.html` | `system.toast` | overlay | 524x156 | `toast_renderer/main` |
| `messageoverlay.html` | `system.messageoverlay` | dashboard | 1024x600 | `message_overlay/main` |
| `controllerbinding.html` | | dashboard | 2400x1350 | `bindingui/Overlay` |
| `bindingcallouts.html` (labels on controllers) | | overlay | 2048x2048 | `binding_callouts/main` |
| `settings_desktop`, `debugcommands`, binding/tracker windows | | desktop windows | | not used here (`omitDesktopWebhelpers`) |

The whole UI is large: `systemui.js` 349 KB plus shared chunks of 710 KB and 260 KB, fonts, keyboard layouts for 19
languages.

## 6. Overlay keys

From SteamVR's pages [static], except `.fallback`, `.barpopup`, `.tooltip`, `.volumelevel`, `.notifications`,
`.floatingfooter` and `.frame.menu` [doc: steam-quick-menu.md, bridge.cpp].

- System: `system.systemui`, `system.keyboard`, `system.toast`, `system.messageoverlay`, `system.settings`,
  `system.desktop`, `system.window`, `system.standalone`, `system.dashboard.quicklaunch`,
  `system.dashboard.nowplaying`, `system.generated.*` (apps), `system.vrwebhelper.controllerbinding`.
- Steam: `valve.steam.gamepadui.main` (page), `.bar` (dock), `.mainmenu`, `.keyboard`, `.appoverlay`, `.bootstrapper`,
  `.frame.menu`, `.floatingfooter`, `.fallback`, `.barpopup.*`, `.tooltip`, `.volumelevel`, `.notifications`;
  `valve.steam.desktop`, `valve.steam.desktopgame`; `steam.app.<id>` for games.
- Ours: `quest1.native.panel`, `.rail`, `.dock`, `.grab`, `.quick`, `.bar`. Stream: `steamlink_openvr*`.

## 7. Layout: every object, measured [live, scene graph]

The web UI is a 3D scene in metres, not one window. Read from the running page `systemui` (CEF debugging), main page
open on Steam's library, no keyboard. `x` right, `y` up, `z` toward the viewer. Positions are from the dashboard's
anchor. **Where the anchor sits relative to the eyes is not settled** (see "What differs"). Everything under the
page sits in a group scaled by **0.41**; the numbers below already include it.

The anchor offset is (0, **-0.09**, **-1.15**) m. The same node has a second position 0.25 m lower on the theater
animation channel (not observed when it applies).

| Object | Size w x h (m) | Position x, y, z (m) | Rotation | Notes |
| --- | --- | --- | --- | --- |
| Main page (Steam's, 1920x1080) | 1.093 x 0.615 | 0, -0.48 (bottom edge; centre -0.17), -1.13 | none: upright, facing the anchor | curved, see below |
| Bar (`gamepadui.bar`, 1800x120) | 1.13 x 0.075 [inferred from 0.00153 m/px] | 0, -0.58 (top edge), -1.00 | tipped back 40 degrees | 0.10 below the page, 0.13 nearer |
| Grab handle | 0.27 x 0.044 | under the bar (0.04 below its bottom) | with the bar, 40 degrees | |
| Frame controls strip | 0.20 x 0.033 | under the page, 0.016 below | none | |
| Resize handle | 0.041 wide | page's bottom right corner | none | |
| `gamepadui.frame.menu` popup (side menu) | not read (own texture) | right edge on the page's left edge, 6 mm gap, 4 mm forward | none of its own | takes the page's curve |
| Button tooltips | | 0.06 above, 0.02 forward of the button | | |

The `frame.menu` popup is the original's counterpart to our rail: flush beside the page, not turned or brought forward.

Curvature: the bar curves round an axis 2.95 m in front of the dashboard's anchor, a radius of about **2.8 m**. The
page has its own axis, the same 2.95 written inside the 0.41 group, which by the scene's hierarchy gives a radius of
about **1.21 m** (axis near the viewer's head) [inferred: not confirmed by eye or snapshot; unscaled it would be
2.95 m]. In `SetOverlayCurvature` terms (width / 2 pi radius) a 1.093 m page is **0.14** at 1.21 m, 0.06 at 2.95 m.

Also from the page's code [static]: dashboard position Near 0.925 / Middle 1.05 / Far 1.2 / Steam's gamepad UI
1.15 m (matches the anchor offset in the scene graph); vertical offset slider -25 to +25 cm; scale slider; re-centring ("relatch") with a
dead zone; windows can be undocked to a hand or the room; theater screen settings (`defaultTheaterScale` 2.8,
`defaultTheaterDistance` 3.0).

### Orbit, measured the same way [live, overlay API]

Positions from Orbit's page centre, which sits 1.8 m ahead at about eye height (0.01 m above).

| Window | Size w x h (m) | From the page centre x, y, z (m) | Rotation | Curvature (radius) |
| --- | --- | --- | --- | --- |
| Page | 2.083 x 1.19 | 0, 0, 0 (1.8 m away) | none | 0.24 (1.38 m) |
| Rail | 0.101 x 0.92 | -0.97, 0, +0.44 | turned 46 degrees to the viewer | 0.012 (1.35 m) |
| Dock | 1.709 x 0.099 | 0, -0.69, +0.25 | tipped back 25 degrees | 0.175 (1.55 m) |
| Grab bar | 0.40 x 0.036 | 0, -0.77, +0.26 | tipped back 25 degrees | 0.041 (1.55 m) |

### What differs

Independent of where the anchor is:

| | Original | Orbit |
| --- | --- | --- |
| Page width | 1.09 m | 2.08 m |
| Page radius | about 1.2 m [inferred] | 1.38 m |
| Bar under the page's lower edge | 0.10 m below, 0.13 m nearer | 0.09 m below, 0.25 m nearer |
| Bar tilt | 40 degrees | 25 degrees |
| Bar width | 1.13 m, as wide as the page | 1.71 m |
| Grab handle | 0.27 m, just under the bar | 0.40 m, under the dock |
| Side menu | flush at the page's left edge, on its curve, 4 mm forward | 0.10 m rail on the page's curve (the 46 degrees is that curve at the left edge, not a turn of its own), 3 cm forward |

Distance and height depend on the anchor. Two readings of the original disagree, both with the headset lying on a
table:

| | Scene graph (from its anchor) | World position read through the overlay API, against the headset | Orbit |
| --- | --- | --- | --- |
| Page distance | 1.13 m | 1.35 m | 1.8 m |
| Page centre | 0.17 m below the anchor | 0.09 m above the headset | about eye height |

One look while wearing it settles which. To copy the original in our code (`panel_config` in `bridge.cpp`): width
1.09, distance 1.13 to 1.35, height to be set after that look, curve width / (2 pi x 1.2) = 0.14; dock tilt -0.70 rad
(ours -0.436). The dock then scales to 0.89 m (the original's bar is 1.13). Text gets noticeably smaller in angle, so
check legibility when worn.

## 8. Input and events

- The STEAM / Oculus button reaches an app as `VREvent_DashboardRequested` (505) when the dashboard is disabled; with it
  enabled SteamVR toggles by itself. [doc, bridge.cpp]
- Pointer: the laser arrives as overlay mouse events. With the dashboard open SteamVR sends Steam's page a mouse move at
  **every composed frame**, even when still (~0.28 of a core wasted in Steam). [doc: performance.md]
- Web side uses: smooth scroll, haptics (`TriggerOverlayHapticEffect`), `SetInputMethod`/`SetFlag`/`SetWidthInMeters`,
  keyboard `ShowKeyboardForOverlay` / `SetKeyboardPositionForOverlay`, an input-focus stack shared with games
  (`inputCaptureEnabled`). [static]
- Sounds for UI actions ship with the pages. First-run hints exist for laser mouse and system button. [static]

## 9. IPC

- **Mailboxes** (`IVRMailbox_002`, JSON with a `type`) are the bus between vrserver, vrcompositor, vrlink and the web
  pages. Names seen: `web_server_mailbox`, `web_steam_mailbox`, `vrcompositor_mailbox`, `vrgamepadui_messages`,
  `settings/overlay`, `settings/desktop`, `svl/client`, `driver_hmd/eyetracking`, the creation mailboxes in section 5.
- Useful message types: `show_or_hide_dashboard_or_frame`, `remote_dashboard_toggle` (to `svl/client`: opens the PC's
  dashboard; we send it, the web side does it with the native call `VRLink.SendRemoteDashboardToggle`) [doc], `relatch_dashboard`, `update_scene_graph`, `transform_request`, `focus_panel` /
  `defocus_panel`, `force_activate_laser_mouse`, `request_window_list_update`, `request_task_view`, `start_pairing`,
  `start_update`.
- The pages open `ws://127.0.0.1:27062` (optionally with a secret) to vrserver. [static; vrserver listening: live]
- Native calls from JavaScript go through a `VRHTML` object: overlays, settings, applications (launch, scene app),
  chaperone and room setup, audio devices and volume, battery and device events, capabilities, room view, power
  (`SystemShutdownMachine`, `SystemRestartMachine`, quit SteamVR, turn controller off), Steam language, VRLink stream
  status.
- vrlink sessions have three dashboard modes; our `disableUnifiedDashboard_2=true` keeps the PC's dashboard in the
  stream. [doc: desktop.md 2026-12-14]

## 10. Settings the dashboard reads [static]

`steamvr.vrsettings`, over `default.vrsettings`:

- `dashboard/`: enableDashboard, expectSteam, position_2, verticalOffsetCm_2, laserLength, allowCurvature,
  allowExitVR, allowSystemSleep/Restart/Shutdown, showPowerOptions, allowAppQuitting, showDesktop, enableWindowView,
  classicDashboardLayout, arcadeMode, maxInlineTabs, preferGamepadMode, allowVRGamepadUI, allowSteamOverlays,
  autoShowGameTheater, theater*, defaultTheater*, relatch*, grabHandleAcceleration, inputCaptureEnabled,
  lastAccessedExternalOverlayKey, allowInHeadsetControllerPairing/Update, steamMatchesHMDFramerate.
- Also many `steamvr/`, `camera/`, `collisionBounds/`, `audio/`, `power/`, `GpuSpeed/` keys (the settings pages).
- Set on this headset [live]: enableDashboard false, expectSteam true, preferGamepadMode true, laserLength 0.4,
  cursorScale 0.8, laserRayWidthScale 0.8, maxInlineTabs 3, scaleSlider 0.5-2.5, showOnAppExit false,
  disableUnifiedDashboard_2 true.

## 11. How it hooks Steam

- Steam renders its own VR UI (`steam -gamepadui ... -steamframe`): React runs in `SharedJSContext`; each
  `valve.steam.gamepadui.*` overlay is a popup of it. CEF debugging on `127.0.0.1:8080` (our `q1-ui`, `q1qam`).
  [doc: steam-quick-menu.md]
- SteamVR's pages talk to Steam's UI by mailbox: `vrgamepadui_message` with a request/response header and a payload,
  sent to `web_steam_mailbox`, received on `vrgamepadui_messages`. [static]
- Steam's quick access menu is opened from a button in SteamVR's dashboard bar (`VRDashboard_QuickAccessMenu`).
  [doc: steam-quick-menu.md]
- `vrdashboard` holds the Steam API side (section 4).

## 12. Orbit against the original

Already covered: a dashboard overlay or standalone overlay, rail and dock, grab bar, curve, STEAM button, the PC
dashboard toggle in Steam Link, Steam data through `q1-ui`, VR settings read and written through `IVRSettings`, hiding
Steam's bar, falling back to the stock dashboard.

Worth copying, cheap for us:

1. Layout: see section 7, "What differs": nearer, narrower, lower, bar tipped 40 degrees.
2. Relatch: bring the panel back in front when the user looks away, with a dead zone.
3. Toasts (524x156) and a message box (1024x600) as their own small overlays, only while shown.
4. A keyboard: the original's is a web page; Steam also has one (`valve.steam.gamepadui.keyboard`).
5. Room setup, controller binding and power actions live only in the web UI; keep "open Steam's dashboard" for them.
6. Memory: Steam still draws all its VR pages (main, bar, keyboard, popups, notifications) although Orbit hides
   them: they were live CEF targets on 2026-12-16. Whether they can be dropped is worth measuring.

Not checked: how it looks worn (curvature, height), animations, the keyboard's place, the tab order, what
`vrdashboard` does at run time.

## How this was read

Telnet (`tools/qsh.py`): process list, `strings`-style scans of `vrdashboard`, `vrserver`, `vrclient.so`,
`vrwebhelper` and the dashboard's JavaScript, the JSON registry and settings files, `vrserver.txt`. To redo after a
SteamVR update, start from `webhelperoverlays.json`.

**Reading the live layout again.** Switch `dashboard.enableDashboard` on and connect with `STEAMVR_WEBHELPER=1`
(`q1-panel --dashboard-host`), with `quest1-home` stopped. `/tmp/q1-webdebug` did not add the debugging port here, so
the main `vrwebhelper` was relaunched with `--remote-debugging-port=9333` and its own environment. The `systemui`
page's `vsg-transform` and `vsg-node` elements hold the whole scene. **To close:** press the system button
(`/tmp/quest1-ctrl-press`, "right system 1 0.6") while the dashboard is still enabled, then disable it and end the
helpers, with `STEAMVR_WEBHELPER=0` on every tool that connects afterwards. Ending the helpers first leaves SteamVR
saying the dashboard is visible, and Orbit then treats it as open.

## Orbit now uses these numbers (2026-12-17, not yet installed)

Defaults in `ui.rs` and `options.rs`, placement in `bridge.cpp`: page 1.09 m wide (slider 1.18 with the gutter) at
1.15 m, curve 0.14, height -0.21 (page middle 0.17 under the eyes); dock as wide as the page, 0.10 m under it, 0.13 m
nearer, tipped 40 degrees, radius about 2.8 m; grab handle 0.27 m; rail 4 mm off the page's curve. Slider ranges
widened to 0.8 m. A panel with saved settings (`~/.config/q1-panel/settings.tsv`) keeps its old values. Tests pass;
not checked on the headset (it was off the USB network).
