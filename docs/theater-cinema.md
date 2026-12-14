# Remote PC & 3D Luxury Cinema Guide

Theater Mode lets you stream PC games ("Play in Theater") or your full PC Desktop to the Quest 1 without starting SteamVR's heavy `vrdashboard` / `vrwebhelper` (~665 MB RAM saved), either inside a native 72 fps 3D Luxury Cinema room or as a floating curved screen in Passthrough.

## 1. Using Remote PC & Theater Mode

### Start a PC Desktop session (no game required)
1. Open **My PC** (the screen icon in the rail or the dock).
2. Select **PC desktop**.
3. Your PC connects and the **3D Luxury Cinema** opens automatically with your desktop mounted on the front screen.

### Play SteamVR on PC (Steam Link VR) — instead of Theater
Theater Mode (below) is for the flat Remote Play picture. If you want to play VR
games with SteamVR running **on your PC**, use **PC VR** on the same
**My PC** page. Steam then spawns `run_vrlink.sh` and your PC renders
the VR scene (Steam Link VR) — there is no cinema screen, and the panel's
Disconnect there stops Steam Link VR cleanly. During the session the **STEAM
button (right Oculus)** opens and closes **the PC's** SteamVR dashboard
([desktop.md](desktop.md), "The PC's dashboard in a Steam Link VR session"). A long
press of the left Menu button opens our panel over the scene, with the My PC
page and the rest of the dashboard; a STEAM tap closes it. Our panel comes back by itself when the session ends. Make sure
SteamVR is installed and running on the PC first, with `driver_vrlink` enabled.

Inside our panel during a session, the My PC page gives you:

- **Presets** (Standard, Desk, Cinema) — pick the screen layout; **Connect** starts the PC desktop on that screen.
  Once connected, choosing a preset moves the stream to it. During a Steam Link VR session your PC draws the VR scene
  itself; the choice is what Theater uses afterwards.
- **Add a game** — shows all your PC's games; choosing one starts it and pins it to the row "Start on the PC".
  Pins are remembered across restarts.
- **Reset panel** — puts the panel back in front of you if you turned or moved since opening it (and re-centres
  the cinema when it is running).

### Play a PC game: Theater or VR
1. Open **Library** or **My PC → Games** and choose any PC-hosted title.
2. Select **Play in Theater** (a flat game, or the flat version of one that has both) or **Play in VR** (SteamVR and
   Steam Link VR start on the PC, then the game; in a session already running, the game joins it).
3. In Theater, once the stream starts, the dashboard hides automatically and places the game on the cinema screen.

### The controllers as a gamepad (Theater)
A game started in Theater gets the Touch controllers as its gamepad; the PC's desktop gets the laser as its mouse.
**Gamepad / Mouse** on the My PC page switches at any time. Sticks, triggers, A/B/X/Y and the stick clicks are the same
as on an Xbox pad, the grips are LB/RB, and:

| Press | Gives |
| --- | --- |
| Menu (left), short | Start |
| Menu held + right stick | D-pad |
| Menu held + B | Back (View) |
| Menu held + A | Guide (the Steam button) |
| Menu held 0.7 s, nothing else | our panel |
| right Oculus button | our panel |

The gamepad rests while the panel is open.

### Controls while streaming
- **Toggle the dashboard over your stream:** Tap the **right Oculus button** anytime.
- **Jump back to your PC screen:** Click **Show screen** on the My PC page, or the green pill with the stream's name in the dock.
- **Recenter the cinema & screen:** Open **My PC** and click **Recenter**. Both the 3D cinema room and the movie screen re-anchor to your current seated position and facing direction.
- **Switch between 3D Cinema and Passthrough:** In the **Screen** card, choose between:
  - **Cinema** — Full 3D luxury theater (tiered red velvet couches with leather armrests and cupholders, front tower & side-wall surround speakers, pleated crimson stage curtains, warm art-deco sconces, and 4 recessed carpeted hallways with double panic-bar doors and glowing **EXIT** signs).
  - **My room** — Floating curved screen in your real room.
- **Resize / curve the floating screen (My room):** Use the **Size**, **Distance**, and **Curve** (`−` / `+`) controls, or pick a preset:
  - *Standard* (`3.0 m`, 28% curve)
  - *Desk* (`2.4 m`, 16% curve)
  - *Cinema* (`4.2 m`, 42% curve)
- **Disconnect cleanly:** Click **Disconnect** on the My PC page. This stops the remote stream, closes the 3D cinema room, and returns you to the dashboard.

## 2. How It Works (Architecture)

| Component | Source | Installed on Quest 1 | Role |
| --- | --- | --- | --- |
| Stream overlay wrapper | [quest1_streamovr.c](../src/v4l2shim/quest1_streamovr.c) | `/usr/local/lib/libquest1_streamovr.so` (symlinked at `/usr/local/lib/quest1-streamclient/libopenvr_api.so`) | Redirects `streaming_client`'s `FnTable:IVROverlay_026[67]` (`CreateDashboardOverlay`) to `CreateOverlay` so video renders with `vrdashboard` stopped, resolves `VROverlayError_KeyInUse (17)` automatically, and writes the active overlay key to `/tmp/q1-stream-overlay-key`. |
| 3D Luxury Cinema | [q1-cinema.cpp](../src/cinema/q1-cinema.cpp), [cinema.vert](../src/cinema/cinema.vert), [cinema.frag](../src/cinema/cinema.frag) | `/usr/local/bin/q1-cinema` + `/usr/local/share/q1-cinema/*.spv` | Native 72 fps Vulkan + OpenVR `VRApplication_Scene` renderer (5,028 triangles, dynamic Vulkan loading via `VK_NO_PROTOTYPES` for `quest1_vkshim`). Anchors to the HMD on launch and on `SIGUSR1`, and publishes the front screen world pose to `/tmp/q1-cinema-screen.pose`. |
| Dashboard & Theater controller | [bridge.cpp](../src/dashboard/vr/bridge.cpp), [remote.rs](../src/dashboard/vr/src/ui/remote.rs) | `/usr/local/lib/q1-panel` (`quest1-home.service`) | Watches `/tmp/q1-stream-overlay-key`, starts/stops/recenters `q1-cinema`, mounts the stream overlay onto `/tmp/q1-cinema-screen.pose`, and renders the **My PC** page. |
| Steam CLI bridge | `q1-ui` | `/usr/local/bin/q1-ui` | Runs `q1-ui desktop` (PC Desktop stream), `q1-ui stop-stream` (clean disconnect + PID termination of `streaming_client`), `q1-ui vr-stream` (Steam Link VR on the PC via app 250820; Steam spawns vrlink) and `q1-ui stop-vr-stream` (SIGTERM to the `vrlinkrunthread` PID, verified exit). |

## 3. Rebuilding & Deploying

Always install binaries atomically (`*.new` then `mv -f`) so running processes never read a half-written library.

### 1. Stream overlay wrapper (`libquest1_streamovr.so`)
Build on the headset:
```sh
gcc -std=gnu11 -O2 -Wall -Wextra -fPIC -shared -fvisibility=hidden \
  quest1_streamovr.c -o /usr/local/lib/libquest1_streamovr.so.new -ldl -lpthread
mv -f /usr/local/lib/libquest1_streamovr.so.new /usr/local/lib/libquest1_streamovr.so
chmod 0755 /usr/local/lib/libquest1_streamovr.so
ln -sf ../libquest1_streamovr.so /usr/local/lib/quest1-streamclient/libopenvr_api.so
ln -sf ../libquest1_streamovr.so /usr/local/lib/quest1-streamclient/openvr_api.so
```

### 2. 3D Luxury Cinema (`q1-cinema` + SPIR-V shaders)
Compile on the headset:
```sh
mkdir -p /usr/local/share/q1-cinema
/bin/glslangValidator -V cinema.vert -o /usr/local/share/q1-cinema/cinema.vert.spv.new
/bin/glslangValidator -V cinema.frag -o /usr/local/share/q1-cinema/cinema.frag.spv.new
mv -f /usr/local/share/q1-cinema/cinema.vert.spv.new /usr/local/share/q1-cinema/cinema.vert.spv
mv -f /usr/local/share/q1-cinema/cinema.frag.spv.new /usr/local/share/q1-cinema/cinema.frag.spv

g++ -std=c++17 -O2 -Wall -Wno-missing-field-initializers -Wno-unused-function \
  -I/opt/steamvr/tools/hellovr_vulkan_linux/src/openvr/headers \
  q1-cinema.cpp \
  -L/opt/steamvr/bin/linuxarm64 -Wl,-rpath,/opt/steamvr/bin/linuxarm64 \
  -l:libopenvr_api.so -ldl \
  -o /usr/local/bin/q1-cinema.new
mv -f /usr/local/bin/q1-cinema.new /usr/local/bin/q1-cinema
chmod 0755 /usr/local/bin/q1-cinema
```

### 3. Dashboard (`q1-panel`)
Cross-compile the Rust library in WSL (`src/dashboard/vr`), then link on the headset and restart through the shared lock:
```sh
# In WSL (src/dashboard/vr):
cargo test --lib
cargo build --release --target aarch64-unknown-linux-gnu

# On the headset (with bridge.cpp + libq1_panel.a uploaded):
g++ -std=c++17 -O2 -Wall -Wextra \
  -I/opt/steamvr/tools/hellovr_vulkan_linux/src/openvr/headers \
  bridge.cpp libq1_panel.a \
  -L/opt/steamvr/bin/linuxarm64 -Wl,-rpath,/opt/steamvr/bin/linuxarm64 \
  -l:libopenvr_api.so -lvulkan -lcairo -lturbojpeg -lpthread -ldl -lm \
  -o /usr/local/lib/q1-panel.new
mv -f /usr/local/lib/q1-panel.new /usr/local/lib/q1-panel
chmod 0755 /usr/local/lib/q1-panel
sh /root/q1restart.sh user "update q1-panel" systemctl restart quest1-home.service
```

## 4. Why the gamepad never worked, and how a game starts (2026-12-14)

**The gamepad.** `streaming_client` always sent the PC a gamepad (SDL's OpenVR video driver attaches a "Virtual
Controller" fed by SteamVR actions), but it never moved: Valve's manifest for it
(`resource/streaming_client/sdloverlay_actions.json`) has bindings for the Index and Frame controllers only. The wrapper
now hands SteamVR our manifest, with Touch bindings and the game's rumble (`src/v4l2shim/streampad/`, installed in
`/usr/local/share/quest1-streampad`), and adds the buttons Touch lacks (`quest1_streampad.h`, test `test_streampad.c`).
A second, uinput pad would have doubled every press.

SteamVR gives an overlay app its actions only while no overlay takes the laser: 0 of 13 actions active with our panel
shown, 13 with it hidden, with or without a scene. So gamepad mode turns the stream overlay's laser off
(`theater_pad`, bridge.cpp), and opening the panel rests the gamepad by itself.

**Starting a game.** Steam asks about a launch (which version, the licence, a cloud conflict) through callbacks whose
dialogs are drawn in Steam's own window, which nobody sees in the headset: a game with a choice to make waited there.
`q1-ui stream <app> [vr]` picks the launch option from the button pressed (OpenVR / OpenXR, or the default one) and
answers the question if it still comes. A licence, a cloud conflict, a locked PC or another running game end the start
with a message on the panel (exit code 100 + Steam's `k_ERemoteClientLaunch`): those are the user's to settle.

**Checked** on the headset with simulated presses, nobody wearing it, through a stand-in that does what SDL does
(manifest, actions, dashboard overlay): every button, stick and trigger, Start, D-pad and Back reach the gamepad in the
cinema and without it; holding Menu for the D-pad does not open the panel, holding it alone does. **Not checked**: a
real game on a PC, in either way; rumble; what Steam does when a VR game is started in a running session.

## 5. Troubleshooting

- **The controllers do nothing in the game:** choose **Gamepad** on **My PC**; `/tmp/streaming_client.log` must have
  `quest1_streamovr: gamepad of the Touch controllers (error 0)`.

- **Audio plays, but no video screen appears:**
  - Verify `/usr/local/lib/quest1-streamclient/libopenvr_api.so` points to `../libquest1_streamovr.so`.
  - Check `/tmp/streaming_client.log` for `quest1_streamovr: redirected CreateDashboardOverlay` and confirm `/tmp/q1-stream-overlay-key` exists while streaming.
- **Screen appears in Passthrough, but the 3D cinema room does not load:**
  - Confirm **Cinema** is chosen in the **Screen** card of **My PC**.
  - Check `journalctl -u quest1-home.service -n 30` for `q1-cinema` startup logs and verify `/usr/local/bin/q1-cinema` and `/usr/local/share/q1-cinema/cinema.{vert,frag}.spv` exist.
- **Cinema or screen is off-center after sitting down or turning:**
  - Tap the right Oculus button → **My PC** → **Recenter**.
- **Reconnect fails after an unclean disconnect:**
  - Click **Disconnect** (or run `q1-ui stop-stream`) before starting a new stream; `libquest1_streamovr.so` also clears stale overlay keys automatically on the next launch.
