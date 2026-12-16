# Steam's three web processes: vrdashboard, vrwebhelper and steamwebhelper

Research note, 2026-12-16. Targets on the development headset (SteamOS Holo arm64, SteamVR 2.19.3 build of 2026-11-13,
Steam client of 2026-12-08). Static analysis: `readelf`, `strings`, `aarch64-linux-gnu-objdump` 2.44 disassembly and a
small `adrp`/`add` cross-reference script; no debugger and no runtime hook. Headset state: SteamVR was stopped,
`dashboard.enableDashboard` false, so `vrdashboard` and `vrwebhelper` were not running (their binaries and the
`vrwebhelper.sh` wrapper were read from disk); `steamwebhelper` was running under `steam.service` and its process list
was read from `/proc`.

Confidence: **[V]** = shown by a file, a string or an instruction on the device; **[I]** = inferred from strings and
structure, not executed. No Valve file is copied into the repository (AGENTS.md section 3); only names and addresses
are quoted.

## Inventory

| Program | Path on the headset | Size | Built | Notes |
| --- | --- | --- | --- | --- |
| `vrdashboard` | `/opt/steamvr/bin/linuxarm64/vrdashboard` | 406,160 B | 2026-11-13 | ELF64 PIE, arm64, entry `0x92ac`; `dynsym` has 312 entries, almost all imports, and exports no API (only weak `_ZT*PFbcE` typeinfo names and linker `__bss_start`/`_end` symbols); NEEDED `libopenvr_api.so`, `libsteam_api.so`, `libdl`, `libpthread`, `libstdc++`, `libm`, `libgcc_s`, `libc`; RUNPATH `$ORIGIN`; `.gnu_debuglink` `vrdashboard.dbg` **[V]** |
| `vrwebhelper` | `/opt/steamvr/bin/vrwebhelper/linuxarm64/vrwebhelper` | 3,883,432 B | 2026-11-13 | CEF 126.0.6478.183 (`126.0.0-6478v.3183+g659afd3+chromium-126.0.6478.183`), `libcef.so` 218 MB beside it **[V]** |
| `steamwebhelper` | `~/.local/share/Steam/steamrtarm64/steamwebhelper` (user `steamos`) | 10,311,400 B | 2026-12-08 | same CEF 126.0.6478.183, same-size `libcef.so` (218,132,264 B) **[V]** |

The two CEF copies are the same upstream build, but each program has its own `libcef.so`, `icudtl.dat`, `resources.pak`
and locale packs. `vrwebhelper` is a separate, smaller app (3.9 MB binary plus CEF); `steamwebhelper` is Chromium with
Steam's client code.

## 1. vrdashboard — the SteamVR-side host

- **Entry and OpenVR init [V]**. Main is at `0xa15c`; it calls `VR_InitInternal2` with `w1 = 2`
  (`VRApplication_Overlay`, as `tools/headset-dev/pcmarker.py` also uses 2), then `VR_IsInterfaceVersionValid("IVRSystem_026")`, `"IVRCompositor_029"`,
  `"IVROverlay_029"`. The init argument string at `0x4a110` is `{"is_system_process" : true }`. Failure strings:
  `VR_Init failed with %s`, `Unable to initialize necessary OpenVR interface (system|compositor|overlay|settings|mailbox)`.
- **Strings it carries [V]**: interfaces `IVRSystem_026`, `IVRCompositor_029`, `IVROverlay_029`, `IVROverlayInternal_XXX`,
  `IVRSettings_003`, `IVRInput_012`, `IVRApplications_008`, `IVRChaperone_004`, `IVRChaperoneSetup_007`,
  `IVRNotificationsInternal_001`, `IVRMailbox_002`, `IVRResources_001`, `IVRRenderModels_006`, `IVRPaths_002`,
  `IVRProperties_001`, `IVRBlockQueue_005`, `IVRControlPanel_006`, `IVRExtendedDisplay_001`, `IVRDriverManager_001`,
  `IVRDebug_001`, `IVRTrackedCameraInternal_XXX`, `IVRScreenshots_001`, plus Steam private interfaces
  `IVRSteamVRPrivate001/002` and `ISteamSteamVRPrivate001/002`. Startup log: `VR dashboard (v%s) starting up`; thread
  name `Dashboard Main`; class name `26CVRDashboardConsoleManager`.
- **Localization [V]**. It opens `webinterface/dashboard/localization/webhelper_<lang>.json` under the SteamVR
  resources directory and maps Steam language names to locale tags in a table (`brazilian`→`pt_br`, `bg_bg`, `cs_cz`,
  `da_dk`, `nl_nl`, `fi_fi`, `fr_fr`, `de_de`, `el_gr`, `hu_hu`, `it_it`, `ja_jp`, `ko_kr`, `es_mx`, `nb_no`, `pl_pl`,
  `pt_pt`, `ro_ro`, `ru_ru`, `zh_cn`, `es_es`, `sv_se`, `zh_tw`, `th_th`, `tr_tr`, `uk_ua`, `vi_vn` …). Errors:
  `Unable to read language file %s from index file %s`, `Unable to read language file %s from index block`.
- **What it is for [I]**. The settings/mailbox interfaces, the console-manager name and the `startOverlayAppsFromDashboard`
  string fit the old job: a background OpenVR client that holds the dashboard state and tells vrserver/vrclient to
  start overlay apps. In SteamVR 2.19 the web pages themselves are `vrwebhelper` browsers created from
  `webhelperoverlays.json` (section 2), so `vrdashboard` is an empty shell next to them. That agrees with the headset
  observation in `docs/desktop.md` (2026-12-13): with one web helper process group running, the STEAM button, the page
  and the bar all work with `vrdashboard` not started.
- **Process housekeeping [V strings]**. It links `fork`, `execvp`, `system`, `popen`. One helper builds
  `STEAMVR_VRENV= STEAM_RUNTIME= LD_LIBRARY_PATH="$SYSTEM_LD_LIBRARY_PATH" QT_PLUGIN_PATH= /usr/bin/pkill -9 …` and
  another `… xdg-open '…' &`; `steam-runtime-launch-client --alongside-steam --directory= --pass-env=LD_LIBRARY_PATH`
  appears for the Steam Runtime case, with `STEAMVR_ENV`, `STEAM_RUNTIME`, `QT_PLUGIN_PATH`, `PRESSURE_VESSEL_RUNTIME`,
  `SYSTEM_LD_LIBRARY_PATH`. The path `vrwebhelper` is one of several binary names looked up from the runtime root
  (`0x38304`, together with `../..`, `version.txt`, `bin`), i.e. the common `GetRuntimePathForBinary` helper, not a
  launch of the helper by name here. Who actually spawns `vrwebhelper` is in `vrclient.so` (section 4).
- **Other paths [V]**. `/tmp/.steam-sem-names` (Steam Linux semaphore names), `.steam/exportedsettings.json`,
  `/sys/kernel/debug/tracing/trace_marker`, `/proc/%d/comm` PID pipe, `STEAMVR_APPKEY`, `STEAMVR_DISABLE_CRASH_REPORTING`,
  `VR_LOG_DEBUG` (loglevel `steamvr`/`loglevel`).

## 2. vrwebhelper — SteamVR's CEF browser with an OpenVR bridge

- **CEF app, not a browser window [V]**. Symbols include `cefclient_handler.cpp`, `cefclient_handler_vulkan.cpp`,
  `vrwebhelper_app.cpp`, `vrwebhelper_javascript.cpp`, and a user-agent template
  `Mozilla/5.0 (%s; en-US;) AppleWebKit/%d.%d … SteamHtmlApp/1.%s (%s, VR), SteamHTML/1.0 (Valve, VRWebHelper, Wired)`.
  It exports/imports `cef_*` and links `libcef.so`; it also links SDL (`SDL_CreateRGBSurfaceFrom`, `SDL_QuitSubSystem`)
  and calls `XSetErrorHandler`, `XGetErrorText`, `pa_strerror`.
- **Command line and wrapper [V]**. The main process runs `./vrwebhelper -lang="en_us" -forceOnPaint=cpu` (from the
  previous sessions' process list; recorded in `tools/memprof/memprof-idle.csv`), started through
  `/opt/steamvr/bin/vrwebhelper/linuxarm64/vrwebhelper.sh`. The script sets `DISPLAY=:1`, `LD_PRELOAD` =
  `/opt/hybris/lib/libbionictls.so` plus `libq1trackedcam.so` when present, `LD_LIBRARY_PATH` =
  `/usr/local/lib/quest1-vk-steam:/opt/hybris/lib:…`, `QUEST1_STEAMVR_COMPAT=1`, `QUEST1_VKSHIM_WSI=1`; with
  `/tmp/q1-webdebug` present it adds `--remote-debugging-port=9333 --remote-allow-origins=*`, then `nice -n 10`.
  Its own option parser rejects anything else: `[VRWebHelper] Failed to initialize OnPaint type. (Unsupported Value:
  '%s')`, `… (Switch not in args)` — `forceOnPaint=cpu` selects CPU painting. Other CEF switch names in the binary's
  strings: `log-severity`, `ignore-gpu-blocklist`, `use-vulkan`, `disable-gpu`, `disable-smooth-scrolling`,
  `remote-allow-origins`, `enable-features`, `password-store` (whether each is passed through is [I]).
- **Process tree [V]**. One main browser process plus `--type=zygote`, `--type=utility --utility-sub-type=network.mojom.NetworkService`,
  `--type=utility --utility-sub-type=audio.mojom.AudioService`; with GPU painting also a gpu-process. On the headset
  the group is 8 processes, ~300-500 MB RSS (docs/desktop.md, 2026-12-13). Cache directory:
  `$XDG_CACHE_HOME/SteamVR/htmlcache`, or `$HOME/.cache/SteamVR/htmlcache` when unset (strings `XDG_CACHE_HOME`,
  `HOME`, `.cache`, `SteamVR/htmlcache`; log `Using htmlcache path %s`).
- **Overlay configuration: `/opt/steamvr/resources/webhelperoverlays.json` [V, file on device]**. Each entry is an
  overlay the helper can host: `url` (`/dashboard/<page>.html`), `type` (`overlay`, `dashboard`, `window`), `pixel_size`,
  optional `overlay_key`, `parameters`, `setting` (`["dashboard","sceneGraphTest"]`), `preload`, `preload_setting`
  (`["steamvr","debugInputBinding"]`), `create_from_mailbox` (e.g. `toast_renderer/main`, `message_overlay/main`,
  `bindingui/Overlay`, `bindingui/Desktop`, `binding_callouts/main`, `keyboard_vrwebui/main`), `valid_without_hmd`,
  `resizable`, `persist_layout`, `persist_visibility`. The 11 entries on this build:

  | key | page | type | pixel size | notes |
  | --- | --- | --- | --- | --- |
  | `notificationtoast` | `notificationtoast.html` | overlay | 524×156 | mailbox `toast_renderer/main`, key `system.toast` |
  | `messageoverlay` | `messageoverlay.html` | dashboard | 1024×600 | mailbox `message_overlay/main` |
  | `controllerbinding` | `controllerbinding.html` | dashboard | 2400×1350 | mailbox `bindingui/Overlay` |
  | `controllerbinding_desktop` | `controllerbinding.html` | window | 1920×1080 | `desktop`, preload setting `debugInputBinding` |
  | `managetrackers_desktop` | `controllerbinding.html` | window | 1920×1080 | `tracker_edit` |
  | `settings_desktop` | `settings_desktop.html` | window | 800×600 | preload, valid without HMD |
  | `systemui` | `systemui.html` | overlay | 1860×2048 | key `system.systemui` |
  | `bindingcallouts` | `bindingcallouts.html` | overlay | 2048×2048 | mailbox `binding_callouts/main` |
  | `scenegraphtest` | `scenegraphtest.html` | overlay | 1920×1080 | setting `dashboard.sceneGraphTest` |
  | `keyboard` | `keyboard.html` | overlay | 1920×1080 | mailbox `keyboard_vrwebui/main`, key `system.keyboard` |
  | `debugcommands_desktop` | `debugcommands.html` | window | 600×800 | valid without HMD |

- **Overlay creation logic [V]**. `Added overlay (%s)`, `Skipped overlay (%s) because setting "%s" is False`,
  `Skipped overlay (%s) because no HMD is present. Set valid_without_hmd to true to create it anyway.`,
  `Skipped desktop overlay (%s) because omitDesktopWebhelpers is enabled`, `VRWebHelperApp: Refusing to create overlay
  because vr::VROverlay isn't available. Maybe there's no HMD?`, `Added %d overlays from %d configurations. %d have been
  opened.` Shared state names `VR_WebHelperState` / `VR_WebHelperMutex`; mailbox `vrwebhelper/main` and
  `web_server_mailbox`; messages `create_overlays`, `destroy_overlays`, `mailbox_unhandled_message`,
  `request_mailbox_unavailable_notification`.
- **Texture path [V]**. `CefClientHandler::OnPaint` calls `IVROverlay::SetOverlayTextureBounds` and `SetOverlayTexture`;
  `OnPaint(): Popup Overlay Textures not implemented.`; a Vulkan variant lives in `cefclient_handler_vulkan.cpp`. On the
  Quest 1, `vrwebhelper.sh` runs it with `QUEST1_STEAMVR_COMPAT=1 QUEST1_VKSHIM_WSI=1` and the Vulkan redirect, so the
  shared textures come from our layer like other SteamVR clients (docs/desktop.md, docs/passthrough.md).
- **The JavaScript bridge: `window.VRHTML` and its objects [V strings; names from the symbol table and the
  renderer handler]**. `CVRWebHelperRendererHandler::RegisterVRHTMLFunctions1` / `…2` register one V8 closure per
  function: the mangled lambda symbols number 87 in `…1` (indices 0-86) and 100 in `…2` (0-99), 187 in all. `RegisterEventCallback` /
  `RegisterPathPropertyChangedEventCallback` subscribe to OpenVR events. The names the pages can call include:
  - `VROverlay.*`: `FindOverlay`, `ThisOverlayHandle`, `ThisOverlayKey`, `GetOverlayName`, `SetFlag`,
    `GetVisibleTimeInSeconds`, `ShowKeyboard`, `ShowKeyboardForOverlay`, `HideKeyboard`, `SetKeyboardPositionForOverlay`,
    `GetOverlayMouseScale`, `GetWidthInMeters`, `SetWidthInMeters`, `SetInputMethod`, `TriggerOverlayHapticEffect`,
    `SetKeyboardForwarding`, `GetPrimaryDashboardDevice`, `GetAuroraPalettes`, `ParseAuroraUserColor`.
  - `VRDashboardManager.*`: `GetOverlayImage`, `ShouldShowTrackerUI`, `GetExternalDashboardDisabled`,
    `OnMessageOverlayResponse`, `HasMessageOverlay`, `SetKeyboardOverlayToThis`, `GetKeyboardBuffer`, `CloseKeyboard`,
    `SendKeyboardDone`, `GetNightModeEnabled`, `SetNightModeEnabled`, `SendOverlayClosed`, `SendOverlayButtonPress`,
    `SendOverlayButtonUnpress`.
  - `VRSettings.Get/Set`, `VRProperties.Get*Property`, `VRPathProperties.Get/Set*PathProperty` and their
    `RegisterFor*ChangedEvents`, `VRPaths` (`VRPathRegistry.GetInstalledRuntimes/GetRuntimePath/SetRuntimePath`),
    `VRApplications.*` (launch, scene app key/state), `VRChaperone.*` / `VRChaperoneSetup.*` (room setup, playspace
    commits), `VRCompositor.IsDashboardVisibleInternal`, `VRClient.PostDashboardActivatedEvent`,
    `VRKeyboard.*`, `VRRenderModels.*`, `VRMonitor.*`, `VROverlayInternal.*` (passthrough portal, camera room view,
    toast info), `VRHTML.ShowSettingsUI/ShowBindingUI/ShowTrackerUI`.
  - VRLink: `VRLink.SendRemoteDashboardOpen/Close/Toggle`, `SendDashboardRequestToClient/Server`,
    `SendFocusDashboardBarRequest`, `SendShowSteamVRSettingsRequest`, `SendDesktopWindowClickRequest`, `IsServer`.
    This is the same `remote_dashboard_*` family our panel posts to the `svl/client` mailbox (docs/desktop.md,
    2026-12-14); `vrwebhelper` carries the sender side.
  - VR-specific mailbox topics: `/vrgamepadui/steamvr/dashboard_frames_tx|_remote`,
    `desktop_windows_tx|_remote`, `vrlink_lasermouseoverlay_tx|_remote`, `vrlink_lasermouseactive_remote`,
    `vrlink_lasermousestate_tx`, `unified_dashboard_state_remote`, `unified_lasermouse_state_remote`, and
    `/vrlink/steamvr/remoteClientRefreshRate`, `remote_roomview_enabled`, `remote_roomview_translucent`,
    `chromakey_passthrough_client_pid`, `remote_chromakey_noise_floor`, `scene_app_showing_tx`, `remote_scene_app_showing`.
  - OpenVR-native commands `vrmonitor://open/settings/bluetooth`, `…/basestation`, `vrmonitor://resetdismissedwarnings`,
    `vrmonitor://setlog`, `vrmonitor://quit`.
- **Logging [V]**. `vrwebhelper_<something>.txt` file names (the `vrwebhelper_` prefix in `LogFileForOverlay`), console
  messages `Console message (%s) from javascript console:%s`, CEF resource errors, `[VRWebHelper] Launching %s`,
  `Restarting browser %s...`, `Refusing to restart browser %s because it's crashed too many times`, `VREvent_Quit
  received. Shutting down...`, `Clean Exit`.

## 3. steamwebhelper — the Steam client's CEF

- **How it is launched [V, `/proc/<pid>/cmdline` on the headset]**. `steam-q1` → `steam` (parent `steampid=19231`) →
  `steamwebhelper -nocrashdialog -lang=en_US -cachedir=~/.local/share/Steam/config/htmlcache -steampid=… -buildid=0
  -steamid=0 -logdir=~/.local/share/Steam/logs -uimode=4 -startcount=0 -steamframe -steamos3 -steamuniverse=Public
  -realm=Global -clientui=~/.local/share/Steam/clientui -steampath=~/.local/share/Steam/steamrtarm64/steam
  -launcher=0 --valve-enable-accessibility --valve-enable-site-isolation --crl-sets-path=… --remote-allow-origins=*
  --remote-debugging-address=127.0.0.1 --remote-debugging-port=8080 --enable-smooth-scrolling
  --gpu-launcher='steam-webhelper-gpu' --ignore-gpu-blocklist --no-sandbox --disable-gpu-sandbox
  --password-store=basic --disable-gpu-early-init --log-file=…/logs/cef_log.txt --disable-quick-menu
  --disable-component-update --gaia-url=http://disabled.invalid
  --enable-features=PlatformHEVCDecoderSupport,V4L2VideoDecode --disable-features=WinRetrieveSuggestionsOnlyOnDemand,SpareRendererForSitePerProcess,BlockPromptsIfIgnoredOften,WebUsbDeviceDetection,ValveFFmpegAllowLowDelayHEVC`.
  `-uimode=4` is Big Picture / Gamepad UI (`-gamepadui` in `steam-q1`); `-steamframe` comes from the model name the
  service bind-mounts (`/usr/share/quest1/steam-dt-model`, docs/frame-mode.md). `--remote-debugging-port=8080` is what
  `q1-ui` and `q1-steamui-patch` use (docs/dashboard-handover.md, `device/q1-steamui-patch.py`).
- **The wrapper [V, file on device]**. `~/.local/share/Steam/steamrtarm64/steamwebhelper.sh` sets `DISPLAY` default
  `:0`, exports `LIBGL_KOPPER_DISABLE=true`, then `exec taskset 0x7c $(pwd)/steamwebhelper "$@"` with output to
  `~/.steam/steam/logs/steamwebhelper.log`. Mask `0x7c` = CPUs 2-6 (the big cores; docs/performance.md mentions the pin).
  `steam-q1` sets `LD_PRELOAD` (libquest1_memtrim, rpspectator, v4l2, libbionictls, libquest1_vkredirect, gamescopeid),
  `QUEST1_STEAM_VR=1`, `STEAM_CEF_GPU_CMD_PREFIX=steam-webhelper-gpu`, `MESA_EXTENSION_OVERRIDE=-GL_EXT_memory_object
  -GL_EXT_memory_object_fd -GL_EXT_semaphore -GL_EXT_semaphore_fd` (verified in `/proc/19269/environ`).
- **Processes [V, `/proc`]**. Browser process (`steamwebhelper` without `--type=`), two zygotes (`--type=zygote
  --no-zygote-sandbox` and `--type=zygote`), `--type=gpu-process` (ANGLE Vulkan through `steam-webhelper-gpu`,
  docs/steam-gpu.md), `--type=utility --utility-sub-type=network.mojom.NetworkService`, `--type=utility
  --utility-sub-type=audio.mojom.AudioService`, plus renderer children. On the idle headset 2026-12-16 there were 9
  processes, 954 MB RSS in total: browser 266 MB, largest renderer 348 MB, GPU 85 MB, network 55 MB, audio 48 MB, the
  other four helpers 21-44 MB each.
- **CEF and Chromium API surface [V strings]**. `CValveCefApp`, `BrowserView.Create` (optional `strVROverlayKey`),
  `BrowserView.CreatePopup`, `BrowserView.JSAddHeader`, `BrowserView.SetSteamURLCallback`, `EnableSteamInput`,
  `BCreateVROverlayTexture`, `BOpenVROverlayBrowser(m_eBrowserType)`, `Browser.GetSteamBrowserID`; IPC protobuf
  messages `CMsgSetUIMode`, `CMsgSetSteamID`, `CMsgOpenSteamURL`, `CMsgSteamAuthNeeded`, `CMsgSetSteamBetaName`,
  `CMsgAuthedSteamDomains`, `CMsgSteamAuthCookiesSet` (`CHTMLProtoBufMsg<…>`). Shared memory / IPC names
  `/tmp/steam_chrome_shmem_uid%d_spid%u`, `/u%d-ValveIPCSharedObj-Steam`, `/ValveIPCSHM_%d`. SteamOS-specific calls
  visible in strings: `/usr/bin/steamos-polkit-helpers/{jupiter-check-support,jupiter-dock-updater,jupiter-fan-control,
  jupiter-get-als-gain,steamos-factory-reset-config,steamos-format-device,steamos-format-sdcard,steamos-priv-write,
  steamos-reboot-other,steamos-set-hostname,steamos-set-timezone,steamos-trim-devices,steamos-update}` — the Frame's
  quick-settings helpers.
- **Two web-UI roles [I, from names and docs]**. (1) Big Picture: the browser renders the Gamepad UI page
  (`https://steamloopback.host/routes/...`, CDP target `SharedJSContext`), which on the Frame is shown through
  SteamVR overlays `valve.steam.gamepadui.main`, `.bar`, `.barpopup.<id>`, `.menu.<id>`, `.floatingfooter`,
  `.volumelevel`, `.tooltip.<id>`, `.notifications`, `.keyboard` (the CDP target titles seen on the headset and in
  `tools/memprof/memprof-idle2.html`: url `about:blank?createflags=2&pid=0&browser=-1&browserType=1&vrOverlayKey=valve.steam.gamepadui.<name>`,
  browserType 2 for `main`). `QUEST1_STEAM_VR=1` and the Vulkan redirect in `steam-q1` exist so the browser process's
  `vrclient` can hand those OPAQUE_FD textures to vrcompositor. (2) The Steam window on Xvfb (`steamui` pages) is the
  same browser without VR. `q1-steamui-patch` fixes two `IN_GAMESCOPE` side effects in that page (one OpenVR dashboard
  overlay browser per app; the VR keyboard sending XTest keys).

## 4. How they start and connect

- **Startup chain [V strings, I order]**. `vrserver`'s shared code looks up `vrwebhelper` (the runtime binary lookup),
  `vrclient.so` carries the launcher: `bin/vrwebhelper/linuxarm64/vrwebhelper.sh`, `STEAMVR_WEBHELPER`
  (`Skipping vrwebhelper init. To override set STEAMVR_WEBHELPER=1`), `Failed to start VRWebhelper from %s because %s`,
  `Started VRWebhelper '%s' with pid %u`, arguments `-lang="` and `-forceOnPaint`. `vrclient.so` also carries
  `bin/linuxarm64/vrdashboard`, `Unable to find VRDashboard at %s`, `Failed to start VRDashboard from %s because %s`,
  `Skipping VRDashboard startup because of settings.`, settings key `startDashboardFromAppLaunch`, and the
  `IVRDashboardManager_001` interface (`CVRDashboardManager_001`). So each scene app connecting can start the web
  helpers unless `STEAMVR_WEBHELPER=0`, and `vrclient.so` also gates the dashboard on `startDashboardFromAppLaunch`
  (which binary acts on that setting is [I]). The `enableDashboard` string is in `vrcompositor` (in a table beside `/actions/…` names), not in
  `vrclient.so` or `vrserver`; `disableUnifiedDashboard_2` is in `vrserver`. That is the chain the repo documents on
  2026-12-13 in `docs/desktop.md` and uses in `src/dashboard/vr/bridge.cpp` (`hostWanted`, `--dashboard-host`).
- **Two independent CEF stacks [V processes, I explanation]**. SteamVR's (`vrdashboard` + `vrwebhelper` + its `libcef.so`, 8 processes, the
  `system.systemui`/dashboard overlays) and Steam's (`steamwebhelper` + its `libcef.so`, 9 processes, the `valve.steam.gamepadui.*`
  overlays when `QUEST1_STEAM_VR=1`). They share nothing but OpenVR: `vrwebhelper` talks to vrserver through
  `IVROverlay_029`/`IVRWebHelperApp` and the mailbox; `steamwebhelper`'s browser process talks through its own
  `vrclient.so` (the one in `~/.local/share/Steam`). On the Quest 1 both are forced onto the Adreno through our
  Vulkan redirect + `libquest1_vkredirect` + `QUEST1_STEAMVR_COMPAT`, which is why `steam-q1` and `vrwebhelper.sh`
  both set `QUEST1_VKSHIM_WSI=1` (docs/steam-gpu.md, docs/desktop.md).
- **What each repo hook assumes [V, code]**. `device/holo-frame-mode.sh` writes `enableDashboard: false`,
  `startDashboardFromAppLaunch: false`, `disableUnifiedDashboard_2: true`; `STEAMVR_WEBHELPER=0` in
  `/etc/systemd/system.conf.d/quest1-no-vrwebhelper.conf`, `steam.service`, `steamvr-q1`; `vrwebhelper.sh` and
  `vrdashboard-run` are installed/modified by `device/holo-steamvr.sh` and the image scripts; `libq1trackedcam.so`
  is preloaded into `vrwebhelper` for the dashboard's camera test (docs/passthrough.md, section "camera test");
  `q1-steamui-patch` injects into `SharedJSContext` of `steamwebhelper` on port 8080.

## Open questions

- **vrdashboard's actual job in 2.19.3** — which settings and events still reach `IVRDashboardManager_001` and whether
  `startOverlayAppsFromDashboard` is still used by any 2.19 page. Static strings alone do not decide it; one run with
  `enableDashboard` true and one client would (log `vrdashboard.txt` and count which IPC the pages use).
- **`-forceOnPaint=cpu` versus GPU painting** on the Quest 1: which of the two `OnPaint` implementations is faster
  with our layer, measured in `display:` fps (docs has CPU numbers from `memprof`, not an A/B).
- **The `vrwebhelper.sh` `STEAMVR_WEBHELPER` path is not gated inside the script**: the variable is checked by
  `vrclient.so` before launch (string evidence). Confirm on the headset that setting `STEAMVR_WEBHELPER=1` for one
  client really spawns exactly the 8-process group (docs/desktop.md records 8 in earlier sessions).
- **`steamwebhelper`'s browser-type 1/2 overlays** (`valve.steam.gamepadui.*`): how many renderer processes each
  creates on the Frame profile, and whether `browserType=2` (main) is the only one with a GPU backing — the CDP target
  list shows ten targets, but the per-target memory split was not measured this session.
- **`webhelperoverlays.json` entries without `overlay_key`** (`messageoverlay`, `controllerbinding`, …): whether they
  get a generated `system.vrwebhelper.<name>` key — the binary has both the prefix `system.vrwebhelper.` and the full
  string `system.vrwebhelper.controllerbinding`, which suggests the name is generated — or are presented only via
  thumbnail overlays; not executed.

Not investigated: `vrmonitor`, `vrurlhandler`, `vrprismhost`; the `steamui.so`/`friendsui.so` client side of the
`CMsg*` pipe; CEF-internal behaviour (only the Valve layer around `libcef.so` was read).

## Method / scratch

Tools and downloaded copies (`vrdashboard`, `vrwebhelper`, `steamwebhelper`, `vrwebhelper.sh`,
`webhelperoverlays.json`) lived in the session's temp directory on the PC, not in this repository. Disassembly:
`aarch64-linux-gnu-objdump -d` and a script that resolves `adrp`+`add` pairs to `.rodata` targets; xrefs were checked
by hand at `0xa15c`, `0x38304`, `0x47ee4` and the string tables. No headset process was stopped, started or
reconfigured for this note.
