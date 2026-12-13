# Remote PC & 3D Luxury Cinema Guide

Theater Mode lets you stream PC games ("Play on PC") or your full PC Desktop to the Quest 1 without starting SteamVR's heavy `vrdashboard` / `vrwebhelper` (~665 MB RAM saved), either inside a native 72 fps 3D Luxury Cinema room or as a floating curved screen in Passthrough.

## 1. Using Remote PC & Theater Mode

### Start a PC Desktop session (no game required)
1. Open the **Remote PC & Theater** tab from the top bar (or open **PC Games**).
2. Select **▶ PC Desktop**.
3. Your PC connects and the **3D Luxury Cinema** opens automatically with your desktop mounted on the front screen.

### Play SteamVR on PC (Steam Link VR) — instead of Theater
Theater Mode (below) is for the flat Remote Play picture. If you want to play VR
games with SteamVR running **on your PC**, use **▶ SteamVR on PC** in the same
Remote PC & Theater tab. Steam then spawns `run_vrlink.sh` and your PC renders
the VR scene (Steam Link VR) — there is no cinema screen, and the panel's
Disconnect there stops Steam Link VR cleanly. During the session the **STEAM
button (right Oculus)** opens **our** panel over the PC's VR scene (the left Menu
long press works too), with the Remote PC & Theater tab, the taskbar, monitors and
games; pressing it again closes the panel. Steam's own dashboard is the fallback:
choose **Open Steam dashboard** in our panel and it starts Steam's, with its
bottom bar ([desktop.md](desktop.md), "Our panel is the dashboard of a Steam Link
VR session"). Our panel comes back by itself when the session ends. Make sure
SteamVR is installed and running on the PC first, with `driver_vrlink` enabled.

Inside our panel during a session, the Remote PC & Theater tab gives you:

- **Displays 1 / 2 / 3** — pick the screen layout; the `▶ Connect` button starts the PC desktop on that screen
  (outside a VR session). During a Steam Link VR session the button reads `Set`, because your PC draws the VR scene
  itself; the choice is what Theater uses afterwards.
- **＋ Add app** — opens a picker with your PC apps; choosing one launches it and pins it to the Quick Switch row.
  Pins are remembered across restarts.
- **Reset position** — puts the panel back in front of you if you turned or moved since opening it (and re-centres
  the cinema when it is running).

### Stream a PC game ("Play on PC")
1. Open **Library** or **PC Games** and choose any PC-hosted title.
2. Select **Play on PC**.
3. Once the stream starts, the dashboard hides automatically and places the game on the cinema screen.

### Controls while streaming
- **Toggle the dashboard over your stream:** Tap the **right Oculus button** anytime.
- **Jump back to your PC screen:** Click **▶ Theater** in the Remote PC banner, or click the green-dot **Remote PC** pill on the bottom dock.
- **Recenter the cinema & screen:** Open the **Remote PC & Theater** tab and click **Recenter**. Both the 3D cinema room and the movie screen re-anchor to your current seated position and facing direction.
- **Switch between 3D Cinema and Passthrough:** In the **THEATER SCREEN** card, click **3D Cinema: ON** to toggle between:
  - **3D Cinema: ON** — Full 3D luxury theater (tiered red velvet couches with leather armrests and cupholders, front tower & side-wall surround speakers, pleated crimson stage curtains, warm art-deco sconces, and 4 recessed carpeted hallways with double panic-bar doors and glowing **EXIT** signs).
  - **Passthrough Mode** — Floating curved screen in your real room.
- **Resize / curve the floating screen (Passthrough Mode):** Use the **Size**, **Distance**, and **Curvature** (`−` / `+`) controls, or pick a preset under **DISPLAYS & LAYOUTS**:
  - *Display 1 · Standard* (`3.0 m`, 28% curve)
  - *Display 2 · Desk* (`2.4 m`, 16% curve)
  - *Cinema · Ultrawide* (`4.2 m`, 42% curve)
- **Disconnect cleanly:** Click **Disconnect** in the Remote PC banner. This stops the remote stream, closes the 3D cinema room, and returns you to the dashboard.

## 2. How It Works (Architecture)

| Component | Source | Installed on Quest 1 | Role |
| --- | --- | --- | --- |
| Stream overlay wrapper | [quest1_streamovr.c](../src/v4l2shim/quest1_streamovr.c) | `/usr/local/lib/libquest1_streamovr.so` (symlinked at `/usr/local/lib/quest1-streamclient/libopenvr_api.so`) | Redirects `streaming_client`'s `FnTable:IVROverlay_026[67]` (`CreateDashboardOverlay`) to `CreateOverlay` so video renders with `vrdashboard` stopped, resolves `VROverlayError_KeyInUse (17)` automatically, and writes the active overlay key to `/tmp/q1-stream-overlay-key`. |
| 3D Luxury Cinema | [q1-cinema.cpp](../src/cinema/q1-cinema.cpp), [cinema.vert](../src/cinema/cinema.vert), [cinema.frag](../src/cinema/cinema.frag) | `/usr/local/bin/q1-cinema` + `/usr/local/share/q1-cinema/*.spv` | Native 72 fps Vulkan + OpenVR `VRApplication_Scene` renderer (5,028 triangles, dynamic Vulkan loading via `VK_NO_PROTOTYPES` for `quest1_vkshim`). Anchors to the HMD on launch and on `SIGUSR1`, and publishes the front screen world pose to `/tmp/q1-cinema-screen.pose`. |
| Dashboard & Theater controller | [bridge.cpp](../src/dashboard/vr/bridge.cpp), [pages.rs](../src/dashboard/vr/src/ui/home/pages.rs) | `/usr/local/lib/q1-panel` (`quest1-home.service`) | Watches `/tmp/q1-stream-overlay-key`, starts/stops/recenters `q1-cinema`, mounts the stream overlay onto `/tmp/q1-cinema-screen.pose`, and renders the **Remote PC & Theater** controls. |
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
  -l:libopenvr_api.so -lvulkan -lcairo -lgdk_pixbuf-2.0 -lgobject-2.0 -lglib-2.0 -lpthread -ldl -lm \
  -o /usr/local/lib/q1-panel.new
mv -f /usr/local/lib/q1-panel.new /usr/local/lib/q1-panel
chmod 0755 /usr/local/lib/q1-panel
sh /root/q1restart.sh user "update q1-panel" systemctl restart quest1-home.service
```

## 4. Troubleshooting

- **Audio plays, but no video screen appears:**
  - Verify `/usr/local/lib/quest1-streamclient/libopenvr_api.so` points to `../libquest1_streamovr.so`.
  - Check `/tmp/streaming_client.log` for `quest1_streamovr: redirected CreateDashboardOverlay` and confirm `/tmp/q1-stream-overlay-key` exists while streaming.
- **Screen appears in Passthrough, but the 3D cinema room does not load:**
  - Confirm **3D Cinema: ON** is enabled in the **Remote PC & Theater** tab.
  - Check `journalctl -u quest1-home.service -n 30` for `q1-cinema` startup logs and verify `/usr/local/bin/q1-cinema` and `/usr/local/share/q1-cinema/cinema.{vert,frag}.spv` exist.
- **Cinema or screen is off-center after sitting down or turning:**
  - Tap the right Oculus button → **Remote PC & Theater** → **Recenter**.
- **Reconnect fails after an unclean disconnect:**
  - Click **Disconnect** (or run `q1-ui stop-stream`) before starting a new stream; `libquest1_streamovr.so` also clears stale overlay keys automatically on the next launch.
