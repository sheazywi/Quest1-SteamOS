#include <openvr.h>
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <chrono>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <dirent.h>
#include <fcntl.h>
#include <signal.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include "../../monado/src/xrt/compositor/main/quest1_refresh.h"
using namespace vr;

struct Q1SysBtnShm {
    uint32_t magic;
    uint32_t right_down;
    uint32_t left_down;
    uint32_t seq;
};
static const Q1SysBtnShm *sysBtnShm;
static std::chrono::steady_clock::time_point nextShmTry;

static const Q1SysBtnShm *get_sysbtn_shm(std::chrono::steady_clock::time_point now)
{
    if (sysBtnShm) return sysBtnShm;
    if (now < nextShmTry) return nullptr;
    nextShmTry = now + std::chrono::seconds(1);
    int fd = open("/dev/shm/quest1-sysbtn", O_RDONLY);
    if (fd < 0) return nullptr;
    void *p = mmap(nullptr, sizeof(Q1SysBtnShm), PROT_READ, MAP_SHARED, fd, 0);
    close(fd);
    if (p == MAP_FAILED) return nullptr;
    auto *s = (const Q1SysBtnShm *)p;
    if (s->magic != 0x51315342u) {
        munmap(p, sizeof(Q1SysBtnShm));
        return nullptr;
    }
    sysBtnShm = s;
    return sysBtnShm;
}
static VROverlayHandle_t panel, icon, barPanel;
static bool barReady, barShown;
// Dragging the bar by the handle under it moves it in the room.
static HmdMatrix34_t barM;
static bool dragging;
static float dragX, dragY;
// Long press of the left menu button cycles the bar and then the full panel when
// the dashboard is closed: 0 off, 1 bar, 2 panel. Both are normal overlays, so the
// trigger does not depend on Steam's dashboard UI.
static VROverlayHandle_t quickPanel;
static int quickState;
static bool standalone;
static bool triggerDown;
static std::chrono::steady_clock::time_point triggerSince;
static bool sysDown;
static bool sysPendingTap;
static std::chrono::steady_clock::time_point sysDownSince, sysTapAt;
static uint32_t prevScenePid;
// Theater Mode & 3D Luxury Cinema state for Steam Remote Play / PC Desktop.
static VROverlayHandle_t streamOv = k_ulOverlayHandleInvalid;
static bool streamWasActive;
static bool theaterPlaced;
static bool cinemaEnabled = true;
static bool cinemaPoseApplied;
// The Touch controllers are the streamed game's gamepad (src/v4l2shim/quest1_streamovr.c) rather than a laser on its
// screen. SteamVR gives an app the controllers only while no overlay takes the laser, so the two exclude each other.
static bool theaterPad = true;
static pid_t cinemaPid;
static bool vrSessionWasActive;
static float theaterWidth = 3.0f;
static float theaterDist = 2.6f;
static float theaterCurv = 0.28f;
static float theaterDown = 0.04f;
static std::chrono::steady_clock::time_point nextStreamCheck;
static void place_overlay(VROverlayHandle_t o, float dist, float down);
// The panel in the room, the user's (Settings > Panel and screen): its width, its distance, how far under the eyes.
// With the PC's screen behind it, it comes a little closer and lower.
// 2026-12-17: the numbers of SteamVR's own dashboard, read from its scene graph (docs/vrdashboard-notes.md, section 7):
// a 1.09 m page (1.18 m with the gutter) 1.15 m away, its middle 0.17 m under the eyes, a radius of ~1.2 m. Before: 2.25 m,
// 1.8 m, 0.06 m, 0.24.
static float panelWidth = 1.18f, panelDist = 1.15f, panelDown = 0.21f, panelCurve = 0.14f;
static void place_panel();
// Rust supplies the three cuts in logical panel pixels. The clear gutter to the
// left lets the menu grow outwards while the page and dock stay under the laser.
struct Part { int32_t x, y, w, h; };
struct Layout { Part page, rail, dock, linkDock; uint32_t gutter; };
static Layout layoutPx;
static float texWidth, texHeight;
static bool railExpanded, linkLayout;
static constexpr float barWidth = 1.1f;
static float barPixels, barHandle;
static VROverlayHandle_t railPanel, dockPanel, grabBar;
static HmdMatrix34_t anchorM = {{{1, 0, 0, 0}, {0, 1, 0, 1.4f}, {0, 0, 1, -1.8f}}};
static bool partsDirty = true, partsLayout = true, partsShown, grabLit, grabShownLit;
// Where the hand will be at the display time of the frame being built (one panel period); see device_pose.
// Until the first tick: one period of the panels' nominal rate (frame_tick then uses the measured one).
static float poseAheadS = 1.f / q1_panel_rate();
static vr::TrackedDeviceIndex_t grabDevice = vr::k_unTrackedDeviceIndexInvalid;
static float grabLocal[3];
static bool grabPulled; // the trigger was seen down: seeing it up ends the drag
static std::chrono::steady_clock::time_point grabSince;
static void sync_parts();
static bool device_pose(vr::TrackedDeviceIndex_t d, HmdMatrix34_t *m, HmdVector3_t *head);
static bool make_part(VROverlayHandle_t *o, const char *key, const char *name);

static bool find_stream_overlay(IVROverlay *ov, VROverlayHandle_t *out)
{
    VROverlayHandle_t h = k_ulOverlayHandleInvalid;
    if (FILE *f = fopen("/tmp/q1-stream-overlay-key", "r")) {
        char key[160] = {0};
        if (fgets(key, sizeof(key), f)) {
            size_t len = strlen(key);
            while (len > 0 && (key[len - 1] == '\n' || key[len - 1] == '\r')) key[--len] = '\0';
            if (len > 0 && ov->FindOverlay(key, &h) == VROverlayError_None &&
                h != k_ulOverlayHandleInvalid) {
                fclose(f);
                *out = h;
                return true;
            }
        }
        fclose(f);
    }
    if (ov->FindOverlay("steamlink_openvr", &h) == VROverlayError_None &&
        h != k_ulOverlayHandleInvalid) {
        *out = h;
        return true;
    }
    return false;
}

static void reap_cinema()
{
    if (cinemaPid <= 0) return;
    int st = 0;
    if (waitpid(cinemaPid, &st, WNOHANG) > 0) {
        fprintf(stderr, "q1-panel: q1-cinema exited (pid=%d)\n", (int)cinemaPid);
        cinemaPid = 0;
        cinemaPoseApplied = false;
    }
}

static void start_cinema()
{
    if (!cinemaEnabled) return;
    reap_cinema();
    if (cinemaPid > 0) return;
    if (access("/usr/local/bin/q1-cinema", X_OK) != 0) return;
    unlink("/tmp/q1-cinema-screen.pose");
    pid_t pid = fork();
    if (pid == 0) {
        execl("/usr/local/bin/q1-cinema", "q1-cinema", (char *)nullptr);
        _exit(127);
    }
    if (pid > 0) {
        cinemaPid = pid;
        cinemaPoseApplied = false;
        fprintf(stderr, "q1-panel: started 3D Luxury Cinema (pid=%d)\n", (int)pid);
    }
}

static void stop_cinema()
{
    if (cinemaPid > 0) {
        kill(cinemaPid, SIGTERM);
        int st = 0;
        for (int i = 0; i < 20; ++i) {
            if (waitpid(cinemaPid, &st, WNOHANG) > 0) break;
            usleep(10000);
        }
        fprintf(stderr, "q1-panel: stopped 3D Luxury Cinema (pid=%d)\n", (int)cinemaPid);
        cinemaPid = 0;
    }
    cinemaPoseApplied = false;
    unlink("/tmp/q1-cinema-screen.pose");
}

static bool try_place_on_cinema_screen(IVROverlay *ov, VROverlayHandle_t h)
{
    FILE *f = fopen("/tmp/q1-cinema-screen.pose", "r");
    if (!f) return false;
    HmdMatrix34_t m{};
    float w = 6.0f, c = 0.16f;
    int n = fscanf(f, "%f %f %f %f %f %f %f %f %f %f %f %f %f %f",
                   &m.m[0][0], &m.m[0][1], &m.m[0][2], &m.m[0][3],
                   &m.m[1][0], &m.m[1][1], &m.m[1][2], &m.m[1][3],
                   &m.m[2][0], &m.m[2][1], &m.m[2][2], &m.m[2][3],
                   &w, &c);
    fclose(f);
    if (n != 14) return false;
    ov->SetOverlayWidthInMeters(h, w);
    ov->SetOverlayCurvature(h, c);
    ov->SetOverlayTransformAbsolute(h, vr::TrackingUniverseStanding, &m);
    return true;
}

static void apply_theater(IVROverlay *ov, bool reposition)
{
    VROverlayHandle_t h = k_ulOverlayHandleInvalid;
    if (!find_stream_overlay(ov, &h)) {
        streamOv = k_ulOverlayHandleInvalid;
        theaterPlaced = false;
        cinemaPoseApplied = false;
        return;
    }
    streamOv = h;
    ov->SetOverlayAlpha(streamOv, 1.0f);
    ov->SetOverlayInputMethod(streamOv, theaterPad ? VROverlayInputMethod_None : VROverlayInputMethod_Mouse);
    ov->SetOverlayFlag(streamOv, VROverlayFlags_MakeOverlaysInteractiveIfVisible, !theaterPad);
    ov->SetOverlayFlag(streamOv, VROverlayFlags_VisibleInDashboard, true);

    bool inCinema = false;
    if (cinemaEnabled && cinemaPid > 0) {
        if (try_place_on_cinema_screen(ov, streamOv)) {
            inCinema = true;
            cinemaPoseApplied = true;
            theaterPlaced = true;
        }
    }
    if (!inCinema) {
        ov->SetOverlayWidthInMeters(streamOv, theaterWidth);
        ov->SetOverlayCurvature(streamOv, theaterCurv);
        if (reposition || !theaterPlaced) {
            place_overlay(streamOv, theaterDist, theaterDown);
            theaterPlaced = true;
        }
    }
    auto se = ov->ShowOverlay(streamOv);
    if (reposition || inCinema) {
        fprintf(stderr,
                "q1-panel: theater placed stream overlay (show=%d, cinema=%d, w=%.2f, d=%.2f, c=%.2f)\n",
                (int)se, inCinema ? 1 : 0, theaterWidth, theaterDist, theaterCurv);
    }
}

static void toggle_quick(bool dashboardOpen)
{
    // Works in a Steam Link VR session too, over the PC's VR scene: the menu long press opens it there, while the
    // STEAM button is the PC's dashboard (steam_tap).
    quickState = dashboardOpen || quickState == 2 ? 0 : 2;
    if (quickPanel) {
        if (quickState == 2) {
            place_panel();
            auto err = VROverlay()->ShowOverlay(quickPanel);
            fprintf(stderr, "q1-panel: quickPanel shown (err=%d)\n", (int)err);
        } else {
            VROverlay()->HideOverlay(quickPanel);
            fprintf(stderr, "q1-panel: quickPanel hidden\n");
        }
    }
}

// The PC's own dashboard in a Steam Link VR session (2026-12-14). vrlink registers the SteamVR mailbox "svl/client" and
// turns this message into the event the PC's driver_vrlink opens or closes its dashboard with; it is what SteamVR's own
// dashboard sends in that mode (dashboard.disableUnifiedDashboard_2, device/holo-frame-mode.sh). IVRMailbox is not in
// openvr.h: the layout is the one vrlink calls (2.19.3). False when it could not be sent.
class IMailbox {
public:
    virtual int Register(const char *name, uint64_t *handle, char *fullName, uint32_t size) = 0;
    virtual int Unregister(uint64_t handle) = 0;
    virtual int Send(uint64_t handle, const char *to, const char *json) = 0;
    virtual int Read(uint64_t handle, char *out, uint32_t size, uint32_t *length) = 0;
};

static bool pc_dashboard(const char *type)
{
    static uint64_t handle;
    EVRInitError ie = VRInitError_None;
    auto box = static_cast<IMailbox *>(VR_GetGenericInterface("IVRMailbox_002", &ie));
    if (!box || ie != VRInitError_None) return false;
    char name[85] = {0}, json[64];
    if (!handle) {
        int err = box->Register("quest1/panel", &handle, name, sizeof(name));
        if (err || !handle) {
            handle = 0;
            fprintf(stderr, "q1-panel: no mailbox for the PC's dashboard (error %d)\n", err);
            return false;
        }
    }
    snprintf(json, sizeof(json), "{\"type\":\"%s\"}", type);
    int err = box->Send(handle, "svl/client", json);
    fprintf(stderr, "q1-panel: %s sent to the PC (error %d)\n", type, err);
    return err == 0;
}

// The STEAM button: our panel, but in a Steam Link VR session the PC's dashboard (ours only closes there, and opens
// when the PC's cannot be reached).
static bool steamHere; // Settings > Controls: this panel in a session too
// Settings > Controls > Dashboard: Steam's own dashboard instead of this panel, outside a PC session (2026-12-14).
// Its host (below, ~300 MB of web helpers) then runs all the time, SteamVR itself opens it on the STEAM button, and this
// panel comes only when asked for (left Menu held).
static bool stockChosen, hostOn;
static void steam_tap()
{
    if (stockChosen && !vrSessionWasActive && hostOn) {
        if (quickState == 2) toggle_quick(false); // SteamVR opens Steam's
        return;
    }
    if (!steamHere && vrSessionWasActive && quickState != 2 && pc_dashboard("remote_dashboard_toggle")) return;
    toggle_quick(false);
}

// The panel's "PC's dashboard" button: ours closes and the PC's opens in the picture.
extern "C" bool pc_dashboard_toggle()
{
    if (!pc_dashboard("remote_dashboard_toggle")) return false;
    if (quickState == 2) toggle_quick(false);
    return true;
}
extern "C" void steam_here(bool on) { steamHere = on; }
static void on_sys_button(bool down, std::chrono::steady_clock::time_point now)
{
    if (down && !sysDown) sysDownSince = now;
    if (!down && sysDown) {
        if (now - sysDownSince < std::chrono::milliseconds(700)) {
            if (sysPendingTap && now - sysTapAt < std::chrono::milliseconds(400)) {
                sysPendingTap = false; // double tap: passthrough
            } else {
                sysPendingTap = true;
                sysTapAt = now;
            }
        }
    }
    sysDown = down;
}

static void poll_trigger(bool dashboardOpen)
{
    auto sys = VRSystem();
    auto now = std::chrono::steady_clock::now();
    // Poll system events for dashboard requests, system button, and headset-worn transitions.
    VREvent_t sev{};
    while (sys->PollNextEvent(&sev, sizeof(sev))) {
        if (standalone) {
            // OpenVR 2.15.6 documents event 505 but omits the old enum name.
            constexpr uint32_t dashboardRequested = 505;
            if (sev.eventType == dashboardRequested) {
                fprintf(stderr, "q1-panel: VREvent_DashboardRequested\n");
                steam_tap();
            } else if (sev.eventType == VREvent_ButtonPress &&
                       sev.data.controller.button == k_EButton_System) {
                on_sys_button(true, now);
            } else if (sev.eventType == VREvent_ButtonUnpress &&
                       sev.data.controller.button == k_EButton_System) {
                on_sys_button(false, now);
            } else if (sev.eventType == VREvent_TrackedDeviceUserInteractionStarted &&
                       sev.trackedDeviceIndex == k_unTrackedDeviceIndex_Hmd) {
                if (VRApplications()->GetCurrentSceneProcessId() == 0 && !vrSessionWasActive && !stockChosen) {
                    quickState = 2;
                    place_panel();
                    VROverlay()->ShowOverlay(quickPanel);
                    fprintf(stderr, "q1-panel: headset worn, quickPanel shown\n");
                }
            }
        }
    }
    const Q1SysBtnShm *shm = get_sysbtn_shm(now);
    // Left Menu long press (>700 ms): fallback toggle in both dashboard and standalone modes.
    {
        bool down = shm ? (__atomic_load_n(&shm->left_down, __ATOMIC_ACQUIRE) != 0) : false;
        if (!shm) {
            auto leftIdx = sys->GetTrackedDeviceIndexForControllerRole(TrackedControllerRole_LeftHand);
            if (leftIdx != k_unTrackedDeviceIndexInvalid) {
                VRControllerState_t state{};
                if (sys->GetControllerState(leftIdx, &state, sizeof(state)))
                    down = (state.ulButtonPressed & ButtonMaskFromId(k_EButton_ApplicationMenu)) != 0;
            }
        }
        if (down && !triggerDown) triggerSince = now;
        if (!down && triggerDown &&
            now - triggerSince > std::chrono::milliseconds(700)) {
            // held for the gamepad's D-pad, Back or Guide: not for the panel
            bool pad = unlink("/tmp/q1-pad-chord") == 0 && streamWasActive && theaterPad;
            if (!pad) toggle_quick(dashboardOpen);
        }
        triggerDown = down;
    }
    // Right Oculus button single tap toggles the standalone overlay while preserving
    // double-tap passthrough (<=400 ms) and 1 s hold recenter.
    if (standalone) {
        if (shm) {
            bool down = __atomic_load_n(&shm->right_down, __ATOMIC_ACQUIRE) != 0;
            if (down != sysDown) on_sys_button(down, now);
        } else {
            auto rightIdx = sys->GetTrackedDeviceIndexForControllerRole(TrackedControllerRole_RightHand);
            if (rightIdx != k_unTrackedDeviceIndexInvalid) {
                VRControllerState_t state{};
                if (sys->GetControllerState(rightIdx, &state, sizeof(state))) {
                    bool down = (state.ulButtonPressed & ButtonMaskFromId(k_EButton_System)) != 0;
                    if (down != sysDown) on_sys_button(down, now);
                }
            }
        }
        if (sysPendingTap && now - sysTapAt >= std::chrono::milliseconds(400)) {
            sysPendingTap = false;
            steam_tap();
        }
    }
}
// The wait between two polls while nothing of ours is shown (250 ms). A tap of the STEAM button is ~100 ms long, so
// polling alone missed most of them (2026-12-14): the buttons' word in shared memory is looked at every 10 ms, and a
// change ends the wait. A tap waiting for its double-tap time is not held up either.
extern "C" void panel_wait(uint32_t ms)
{
    static uint32_t seen;
    const auto end = std::chrono::steady_clock::now() + std::chrono::milliseconds(sysPendingTap ? 50 : ms);
    while (std::chrono::steady_clock::now() < end) {
        if (sysBtnShm) {
            uint32_t seq = __atomic_load_n(&sysBtnShm->seq, __ATOMIC_ACQUIRE);
            if (seq != seen) {
                seen = seq;
                return;
            }
        }
        usleep(sysBtnShm ? 10000 : 50000);
    }
}

// The panels' real vsync, as Monado publishes it (quest1_direct_proto.h, /run/monado/quest1_vsync). The display scans
// at ~71.82 Hz (13.924 ms), not 72: a dashboard loop on its own 13.9 ms clock drifts against it, and about every
// 0.6 s one vsync shows the old pose again while the next shows two updates at once: the small steps the hand saw
// while the grab bar moved the windows (2026-12-15). Ticking just after each of the panels' vsyncs gives every
// displayed frame exactly one update. The same page feeds driver_quest1 and the Vulkan layer.
struct Q1VsyncPage {
    uint32_t seq, reserved;
    int64_t vsync_ns, period_ns;
    uint64_t count;
};
static const Q1VsyncPage *vsyncPage;
static int64_t vsyncRetry, tickNext, tickPeriod;
static int64_t mono_ns()
{
    timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (int64_t)ts.tv_sec * 1000000000ll + ts.tv_nsec;
}
static bool real_vsync(int64_t *vsync, int64_t *period)
{
    if (!vsyncPage) {
        int64_t t = mono_ns();
        if (vsyncRetry > t) return false;
        int fd = open("/run/monado/quest1_vsync", O_RDONLY | O_CLOEXEC);
        struct stat st;
        void *m = MAP_FAILED;
        if (fd >= 0) {
            if (fstat(fd, &st) == 0 && st.st_size >= (off_t)sizeof(Q1VsyncPage)) // smaller: SIGBUS on read
                m = mmap(nullptr, sizeof(Q1VsyncPage), PROT_READ, MAP_SHARED, fd, 0);
            close(fd);
        }
        if (m == MAP_FAILED) {
            vsyncRetry = t + 1000000000ll;
            return false;
        }
        vsyncPage = (const Q1VsyncPage *)m;
    }
    // Monado writes the page right at each vsync, possibly while it is read: retry until two equal even seqs
    for (int i = 0; i < 200; i++) {
        if (i >= 20) usleep(10);
        uint32_t s0 = __atomic_load_n(&vsyncPage->seq, __ATOMIC_ACQUIRE);
        if (s0 & 1) continue;
        int64_t v = __atomic_load_n(&vsyncPage->vsync_ns, __ATOMIC_RELAXED);
        int64_t p = __atomic_load_n(&vsyncPage->period_ns, __ATOMIC_RELAXED);
        __atomic_thread_fence(__ATOMIC_ACQUIRE);
        if (__atomic_load_n(&vsyncPage->seq, __ATOMIC_RELAXED) != s0) continue;
        if (v <= 0 || !q1_valid_period(p) || mono_ns() - v > 500000000ll) return false;
        *vsync = v;
        *period = p;
        return true;
    }
    return false;
}
// CLOCK_MONOTONIC nanoseconds of the next tick: 1 ms after the panels' next vsync, or on a free-running grid of the
// panels' period when Monado publishes none (no headset, panels off). Called once per loop before frame_wait.
extern "C" int64_t frame_tick(int64_t *period_ns)
{
    const int64_t lead = 1000000;
    int64_t now = mono_ns(), vs, per;
    if (real_vsync(&vs, &per)) {
        tickPeriod = per;
        int64_t from = now + lead;
        tickNext = vs + (from > vs ? (from - vs + per - 1) / per : 0) * per;
    } else {
        if (tickPeriod == 0) // no vsync published: the 72 Hz panels run at 71.82, the other rates at their nominal period
            tickPeriod = q1_panel_rate() == 72 ? 13924000 : 1000000000 / q1_panel_rate();
        if (tickNext == 0) tickNext = now;
        while (tickNext <= now + lead) tickNext += tickPeriod;
    }
    poseAheadS = (float)(tickPeriod * 1e-9);
    if (period_ns) *period_ns = tickPeriod;
    return tickNext;
}
// Absolute CLOCK_MONOTONIC sleep: thread::sleep wakes a millisecond or more late under SteamVR's load, which jittered
// the tick against the vsync; clock_nanosleep(TIMER_ABSTIME) waits for an instant on the clock.
extern "C" void frame_wait(int64_t deadline_ns)
{
    timespec ts = {(time_t)(deadline_ns / 1000000000ll), (long)(deadline_ns % 1000000000ll)};
    while (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &ts, nullptr) == EINTR) {}
}

static constexpr auto key = "quest1.native.panel";
static constexpr auto steam = "valve.steam.gamepadui.main";
// Steam's dashboard is several overlays, not one: the main panel, its bottom bar and a
// fallback used when the native VR UI cannot present (reframed-vr's docs/pico-steamvr-ui.md
// lists the three). Any of them being active means the stock dashboard is what the user sees.
static constexpr auto bar = "valve.steam.gamepadui.bar";
static constexpr const char *steam_keys[] = {steam, bar, "valve.steam.gamepadui.fallback"};
// Steam's dashboard bar is a separate overlay drawn along the bottom, over ours: the
// headset showed both docks. While our panel is the dashboard, the bar is hidden; it
// comes back only when the user chooses Steam's dashboard.
static std::chrono::steady_clock::time_point nextBar;
static int barState = -1;
static int barBack;
static float savedBarWidth = 1.f; // Steam's own (2026-12-13), until read: a restarted panel finds it at 1 mm
static VROverlayInputMethod savedBarInput = VROverlayInputMethod_Mouse;
static bool savedBarProps;
static void set_bar(IVROverlay *ov, bool show)
{
    VROverlayHandle_t h;
    if (ov->FindOverlay(bar, &h) != VROverlayError_None) return;
    bool visible = ov->IsOverlayVisible(h);
    // Capture the bar's original width and input method before suppressing it so
    // switching to Steam's dashboard (or exiting q1-panel) restores it cleanly.
    if (!show && !savedBarProps) {
        float w = 0.f;
        if (ov->GetOverlayWidthInMeters(h, &w) == VROverlayError_None && w > 0.01f)
            savedBarWidth = w;
        VROverlayInputMethod im = VROverlayInputMethod_Mouse;
        if (ov->GetOverlayInputMethod(h, &im) == VROverlayError_None &&
            im != VROverlayInputMethod_None)
            savedBarInput = im;
        savedBarProps = true;
    }
    // Alpha alone only stops rendering: vrcompositor still raycasts the invisible
    // bar and spawns valve.steam.gamepadui.barpopup.* on hover/click. Disable its
    // input method, hide laser intersection, and shrink its width to 1 mm as well.
    VROverlayError err = VROverlayError_None;
    VROverlayError errAlpha = VROverlayError_None;
    VROverlayError errInput = VROverlayError_None;
    VROverlayError errWidth = VROverlayError_None;
    if (show) {
        errWidth = ov->SetOverlayWidthInMeters(h, savedBarWidth);
        errInput = ov->SetOverlayInputMethod(h, savedBarInput);
        ov->SetOverlayFlag(h, VROverlayFlags_HideLaserIntersection, false);
        errAlpha = ov->SetOverlayAlpha(h, 1.f);
        // Not shown here: Steam shows and hides its bar with its dashboard, and a bar we show stays in the room
        // with the dashboard closed.
    } else {
        err = ov->HideOverlay(h);
        errAlpha = ov->SetOverlayAlpha(h, 0.f);
        errInput = ov->SetOverlayInputMethod(h, VROverlayInputMethod_None);
        errWidth = ov->SetOverlayWidthInMeters(h, 0.001f);
        ov->SetOverlayFlag(h, VROverlayFlags_HideLaserIntersection, true);
        ov->SetOverlayFlag(h, VROverlayFlags_MakeOverlaysInteractiveIfVisible, false);
    }
    VROverlayHandle_t footer;
    if (ov->FindOverlay("valve.steam.gamepadui.floatingfooter", &footer) == VROverlayError_None) {
        if (show) {
            ov->SetOverlayAlpha(footer, 1.f);
            ov->SetOverlayInputMethod(footer, VROverlayInputMethod_Mouse);
        } else {
            ov->HideOverlay(footer);
            ov->SetOverlayAlpha(footer, 0.f);
            ov->SetOverlayInputMethod(footer, VROverlayInputMethod_None);
        }
    }
    int state = show ? 1 : 0;
    if (state != barState) {
        fprintf(stderr,
                "q1-panel: Steam dashboard bar %s (was visible: %d, hide: %d, alpha: %d, "
                "input: %d, width: %d, savedW: %.3f)\n",
                show ? "given back" : "removed", (int)visible, (int)err, (int)errAlpha,
                (int)errInput, (int)errWidth, savedBarWidth);
        barState = state;
    } else if (!show && visible && barBack++ % 10 == 0) {
        fprintf(stderr, "q1-panel: Steam dashboard bar came back, hiding it again\n");
    }
}
static bool stock_dashboard(IVROverlay *ov)
{
    for (auto name : steam_keys) {
        VROverlayHandle_t h;
        if (ov->FindOverlay(name, &h) == VROverlayError_None && ov->IsActiveDashboardOverlay(h))
            return true;
    }
    return false;
}
// Two things Steam's dashboard does not do by itself when its host starts in the middle of a session (2026-12-13,
// seen with the STEAM button): it opens with no page chosen, so empty, and Steam does not show the bar again that
// this panel had hidden. Its page is chosen at the session's first opening only: the user may pick another one.
static bool pageChosen, barHelped;
static std::chrono::steady_clock::time_point openSince;
static void help_steam_dashboard(IVROverlay *ov, bool open, std::chrono::steady_clock::time_point now)
{
    VROverlayHandle_t h;
    if (!open) {
        openSince = {};
        if (barHelped && ov->FindOverlay(bar, &h) == VROverlayError_None) ov->HideOverlay(h);
        barHelped = false;
        return;
    }
    if (openSince == std::chrono::steady_clock::time_point{}) openSince = now;
    if (!pageChosen && now - openSince >= std::chrono::milliseconds(400)) {
        pageChosen = true;
        if (!stock_dashboard(ov)) ov->ShowDashboard(steam);
    }
    if (ov->FindOverlay(bar, &h) == VROverlayError_None && !ov->IsOverlayVisible(h)) {
        ov->ShowOverlay(h);
        barHelped = true;
    }
}
static bool resident, wasOpen;
static bool allowed, selected, prompt, entered;
static std::chrono::steady_clock::time_point grantUntil;
static std::chrono::steady_clock::time_point retryUntil, nextTry;
extern "C" int panel_run();

extern "C" uint32_t extensions(uint64_t gpu, char *out, uint32_t size)
{
    return gpu ? VRCompositor()->GetVulkanDeviceExtensionsRequired((VkPhysicalDevice_T *)gpu, out, size)
               : VRCompositor()->GetVulkanInstanceExtensionsRequired(out, size);
}

extern "C" uint64_t output_device(uint64_t instance)
{
    uint64_t device = 0;
    VRSystem()->GetOutputDevice(&device, TextureType_Vulkan, (VkInstance_T *)instance);
    return device;
}

extern "C" bool submit(uint64_t instance, uint64_t gpu, uint64_t device, uint64_t queue,
                       uint32_t family, uint64_t image, uint32_t format, uint32_t w, uint32_t h)
{
    VRVulkanTextureData_t vk{};
    vk.m_nImage = image;
    vk.m_pDevice = (VkDevice_T *)device;
    vk.m_pPhysicalDevice = (VkPhysicalDevice_T *)gpu;
    vk.m_pInstance = (VkInstance_T *)instance;
    vk.m_pQueue = (VkQueue_T *)queue;
    vk.m_nQueueFamilyIndex = family;
    vk.m_nWidth = w;
    vk.m_nHeight = h;
    vk.m_nFormat = format;
    vk.m_nSampleCount = 1;
    Texture_t tex{&vk, TextureType_Vulkan, ColorSpace_Auto};
    bool ok = false;
    if (panel)
        ok = VROverlay()->SetOverlayTexture(panel, &tex) == VROverlayError_None || ok;
    if (quickPanel)
        ok = VROverlay()->SetOverlayTexture(quickPanel, &tex) == VROverlayError_None || ok;
    // the side menu and the dock are cuts of the same picture (without this they stay empty)
    for (auto o : {railPanel, dockPanel})
        if (o) {
            static int failures;
            const auto err = VROverlay()->SetOverlayTexture(o, &tex);
            if (err != VROverlayError_None && failures++ < 4) fprintf(stderr, "q1-panel: window texture (err=%d)\n", (int)err);
        }
    return ok;
}

extern "C" bool show(uint32_t w, uint32_t h, const Layout *layout)
{
    layoutPx = *layout;
    texWidth = (float)w;
    texHeight = (float)h;
    HmdVector2_t scale = {(float)w, (float)h};
    auto ov = VROverlay();
    // cairo's pixels are premultiplied by their alpha: the see-through backgrounds need it said (2026-12-14).
    if (panel) ov->SetOverlayFlag(panel, VROverlayFlags_IsPremultiplied, true);
    if (quickPanel) ov->SetOverlayFlag(quickPanel, VROverlayFlags_IsPremultiplied, true);
    if (panel) {
        if (ov->SetOverlayWidthInMeters(panel, 2.25f * texWidth / (texWidth - layoutPx.gutter)) ||
            ov->SetOverlayInputMethod(panel, VROverlayInputMethod_Mouse) ||
            ov->SetOverlayMouseScale(panel, &scale))
            return false;
        ov->SetOverlayCurvature(panel, 0.24f);
        ov->SetOverlayFlag(panel, VROverlayFlags_EnableClickStabilization, true);
        // Thumbstick scrolling arrives only when the overlay asks for it.
        ov->SetOverlayFlag(panel, VROverlayFlags_SendVRSmoothScrollEvents, true);
    }
    if (icon) {
        uint32_t pixels[32][32]{};
        for (int y = 5; y < 27; ++y)
            for (int x = 5; x < 27; ++x)
                if ((x < 14 || x > 17) && (y < 14 || y > 17))
                    pixels[y][x] = 0xffcfe856;
        ov->SetOverlayRaw(icon, pixels, 32, 32, 4);
    }
    // The main panel as a normal overlay too: primary UI when SteamVR's dashboard
    // host is disabled (standalone), or shown by long press when it is enabled.
    if (!quickPanel)
        ov->CreateOverlay("quest1.native.quick", "Orbit", &quickPanel);
    if (quickPanel) {
        HmdMatrix34_t m = {{{1, 0, 0, 0}, {0, 1, 0, -panelDown}, {0, 0, 1, -panelDist}}};
        ov->SetOverlayTransformTrackedDeviceRelative(quickPanel, k_unTrackedDeviceIndex_Hmd, &m);
        ov->SetOverlayWidthInMeters(quickPanel, panelWidth);
        ov->SetOverlayInputMethod(quickPanel, VROverlayInputMethod_Mouse);
        ov->SetOverlayMouseScale(quickPanel, &scale);
        ov->SetOverlayCurvature(quickPanel, panelCurve);
        ov->SetOverlayFlag(quickPanel, VROverlayFlags_EnableClickStabilization, true);
        ov->SetOverlayFlag(quickPanel, VROverlayFlags_SendVRSmoothScrollEvents, true);
        ov->SetOverlayFlag(quickPanel, VROverlayFlags_MakeOverlaysInteractiveIfVisible, true);
        ov->SetOverlayFlag(quickPanel, VROverlayFlags_VisibleInDashboard, true);
        // made now, so that the first picture submitted reaches them too
        make_part(&railPanel, "quest1.native.rail", "Orbit Menu");
        make_part(&dockPanel, "quest1.native.dock", "Orbit Dock");
        make_part(&grabBar, "quest1.native.grab", "Orbit Handle");
    }
    if (standalone) {
        if (!quickPanel) return false;
        prevScenePid = VRApplications()->GetCurrentSceneProcessId();
        if (!resident || (!prevScenePid && !stockChosen)) {
            quickState = 2;
            place_panel();
            auto err = ov->ShowOverlay(quickPanel);
            fprintf(stderr, "q1-panel: standalone show quickPanel (err=%d, scene=%u)\n",
                    (int)err, prevScenePid);
        }
    } else if (panel && !vrSessionWasActive &&
               (!resident || !VRApplications()->GetCurrentSceneProcessId())) {
        ov->ShowDashboard(key);
        retryUntil = std::chrono::steady_clock::now() + std::chrono::seconds(40);
    }
    return true;
}

// The bar is a normal overlay of its own (not a dashboard overlay), so it does not
// depend on Steam's dashboard UI. It is head-locked under the view, the placement
// q1perfhud uses for its HUD. It is only shown while our dashboard is the active
// one; the dashboard's own dock stays as the fallback until input is checked worn.
static bool init_bar()
{
    if (barPanel) return true;
    auto ov = VROverlay();
    if (ov->CreateOverlay("quest1.native.bar", "Orbit Bar", &barPanel) != VROverlayError_None)
        return false;
    ov->SetOverlayWidthInMeters(barPanel, barWidth);
    ov->SetOverlayInputMethod(barPanel, VROverlayInputMethod_Mouse);
    ov->SetOverlayCurvature(barPanel, 0.18f);
    ov->SetOverlayFlag(barPanel, VROverlayFlags_IsPremultiplied, true);
    ov->SetOverlayFlag(barPanel, VROverlayFlags_EnableClickStabilization, true);
    return true;
}

// Put an overlay in front of the user where they stand now, facing them, and leave it
// there in the room: it must not turn with the headset.
static void place_overlay(VROverlayHandle_t o, float dist, float down)
{
    if (!o) return;
    vr::TrackedDevicePose_t poses[vr::k_unMaxTrackedDeviceCount]{};
    VRSystem()->GetDeviceToAbsoluteTrackingPose(vr::TrackingUniverseStanding, 0, poses,
                                                vr::k_unMaxTrackedDeviceCount);
    auto m = poses[vr::k_unTrackedDeviceIndex_Hmd].mDeviceToAbsoluteTracking;
    // The headset's +Z in world points behind the user; the overlay's +Z must face them.
    float fx = m.m[0][2], fz = m.m[2][2];
    float len = std::sqrt(fx * fx + fz * fz);
    if (len < 0.001f) {
        fx = 0, fz = 1;
    } else {
        fx /= len, fz /= len;
    }
    HmdMatrix34_t t = {{{fz, 0, fx, m.m[0][3] - dist * fx},
                        {0, 1, 0, m.m[1][3] - down},
                        {-fx, 0, fz, m.m[2][3] - dist * fz}}};
    VROverlay()->SetOverlayTransformAbsolute(o, vr::TrackingUniverseStanding, &t);
    if (o == barPanel) barM = t;
    if (o == quickPanel) anchorM = t, partsDirty = true;
}

// a then b, both rigid: a's frame holds b.
static HmdMatrix34_t mul(const HmdMatrix34_t &a, const HmdMatrix34_t &b)
{
    HmdMatrix34_t r{};
    for (int i = 0; i < 3; i++)
        for (int j = 0; j < 4; j++)
            r.m[i][j] = a.m[i][0] * b.m[0][j] + a.m[i][1] * b.m[1][j] + a.m[i][2] * b.m[2][j] +
                        (j == 3 ? a.m[i][3] : 0);
    return r;
}
// A place in the dashboard's own frame: turned by `yaw` to face the middle, tipped by `pitch` (negative: the top away).
static HmdMatrix34_t pose(float x, float y, float z, float yaw, float pitch)
{
    const float cy = std::cos(yaw), sy = std::sin(yaw), cp = std::cos(pitch), sp = std::sin(pitch);
    return {{{cy, sy * sp, sy * cp, x}, {0, cp, -sp, y}, {-sy, cy * sp, cy * cp, z}}};
}

// `layout` sets the window's cut, size and curvature; without it only the place in the room moves. While the grab
// bar drags the dashboard the anchor changes every tick and nothing else does: each SetOverlay* call is an IPC round
// trip to vrserver, and the 16 extra ones per tick made the windows follow the hand in small lumps (2026-12-15).
static void cut(VROverlayHandle_t o, const Part &p, float metres, float curve, const HmdMatrix34_t &local, bool layout)
{
    auto ov = VROverlay();
    if (layout) {
        const float x = (float)p.x + layoutPx.gutter;
        VRTextureBounds_t bounds = {x / texWidth, p.y / texHeight, (x + p.w) / texWidth, (p.y + p.h) / texHeight};
        // SteamVR's laser coordinates run over the whole texture, bounds or not (ComputeOverlayIntersection, probed on the
        // headset 2026-12-15): with the texture's size as the scale they are the panel's own, in every window.
        HmdVector2_t scale = {texWidth, texHeight};
        ov->SetOverlayTextureBounds(o, &bounds);
        ov->SetOverlayMouseScale(o, &scale);
        ov->SetOverlayWidthInMeters(o, metres);
        ov->SetOverlayCurvature(o, curve);
    }
    HmdMatrix34_t m = mul(anchorM, local);
    ov->SetOverlayTransformAbsolute(o, vr::TrackingUniverseStanding, &m);
}

// The grab bar: a thin pill, grey, white and a tenth longer under the laser. The clear rows above and
// below it are what the laser can hit.
static void grab_look(bool lit)
{
    auto ov = VROverlay();
    static uint8_t px[440 * 40 * 4];
    static bool drawn;
    if (!drawn) {
        for (int y = 0; y < 40; y++)
            for (int x = 0; x < 440; x++) {
                float nx = x + 0.5f < 6 ? 6 : x + 0.5f > 434 ? 434 : x + 0.5f;
                float cover = 2.5f - std::hypot(x + 0.5f - nx, y + 0.5f - 20);
                uint8_t *p = px + (y * 440 + x) * 4;
                p[0] = p[1] = p[2] = 255;
                p[3] = (uint8_t)(255 * (cover < 0 ? 0 : cover > 1 ? 1 : cover));
            }
        const auto err = ov->SetOverlayRaw(grabBar, px, 440, 40, 4);
        static int failures;
        if (err != VROverlayError_None && failures++ < 4) fprintf(stderr, "q1-panel: grab bar picture (err=%d)\n", (int)err);
        drawn = err == VROverlayError_None;
    }
    ov->SetOverlayColor(grabBar, lit ? 1.f : 0.2f, lit ? 1.f : 0.22f, lit ? 1.f : 0.26f);
    ov->SetOverlayWidthInMeters(grabBar, lit ? 0.3f : 0.27f); // SteamVR's own handle is 0.27 m
}

static bool make_part(VROverlayHandle_t *o, const char *key, const char *name)
{
    auto ov = VROverlay();
    if (*o) return true;
    if (ov->CreateOverlay(key, name, o) != VROverlayError_None) return false;
    ov->SetOverlayInputMethod(*o, VROverlayInputMethod_Mouse);
    ov->SetOverlayFlag(*o, VROverlayFlags_EnableClickStabilization, true);
    ov->SetOverlayFlag(*o, VROverlayFlags_SendVRSmoothScrollEvents, true);
    ov->SetOverlayFlag(*o, VROverlayFlags_MakeOverlaysInteractiveIfVisible, true);
    ov->SetOverlayFlag(*o, VROverlayFlags_VisibleInDashboard, true);
    if (o != &grabBar) ov->SetOverlayFlag(*o, VROverlayFlags_IsPremultiplied, true);
    partsDirty = partsLayout = true;
    return true;
}

// Puts the windows round the dashboard's place, and shows or hides them with the page.
static void sync_parts()
{
    auto ov = VROverlay();
    const bool show = quickState == 2 && quickPanel && ov->IsOverlayVisible(quickPanel);
    if (!show) {
        if (partsShown)
            for (auto o : {railPanel, dockPanel, grabBar})
                if (o) ov->HideOverlay(o);
        partsShown = false;
        grabDevice = vr::k_unTrackedDeviceIndexInvalid;
        return;
    }
    if (!make_part(&railPanel, "quest1.native.rail", "Orbit Menu") ||
        !make_part(&dockPanel, "quest1.native.dock", "Orbit Dock") ||
        !make_part(&grabBar, "quest1.native.grab", "Orbit Handle"))
        return;
    if (!partsDirty && !partsLayout && partsShown) return;
    const bool layout = partsLayout || !partsShown;
    const Part &page = layoutPx.page;
    const Part &dock = linkLayout ? layoutPx.linkDock : layoutPx.dock;
    Part rail = layoutPx.rail;
    if (railExpanded) {
        rail.x -= (int)layoutPx.gutter;
        rail.w += (int)layoutPx.gutter;
    }
    const float panelPixels = texWidth - layoutPx.gutter;
    const float mpp = panelWidth / panelPixels;
    const float wide = page.w * mpp;
    // The page's own cylinder: its radius from the curvature (width / 2 pi r), its left edge `half` round from the middle.
    const float radius = panelCurve > 0.01f ? wide / (6.2832f * panelCurve) : 50.f;
    const float half = wide / 2 / radius;
    const float cx = (page.x + page.w * 0.5f - panelPixels * 0.5f) * mpp, cy = (texHeight * 0.5f - page.h * 0.5f) * mpp;
    cut(quickPanel, page, wide, panelCurve, pose(cx, cy, 0, 0, 0), layout);
    // Anchor the menu at its right edge so opening it never moves the page.
    // Steam's side menu is flush on the page's curve: 6 mm out, 4 mm forward (was 3 cm forward).
    const float near = radius - 0.004f, railWide = rail.w * mpp;
    const float round = half + ((page.x - rail.x - rail.w) * mpp + railWide / 2) / near;
    cut(railPanel, rail, railWide, railWide / (6.2832f * near),
        pose(cx - near * std::sin(round), (texHeight * 0.5f - rail.y - rail.h * 0.5f) * mpp,
             radius - near * std::cos(round), round, 0),
        layout);
    // Local SteamVR has a wide taskbar on its own closer cylinder. The
    // Steam Link control strip sits just below the page, at nearly its depth.
    const float bottom = (texHeight * 0.5f - page.h) * mpp;
    // The bar of SteamVR's dashboard (2026-12-17): its top edge 0.10 m under the page, 0.13 m nearer, tipped back 40
    // degrees, as wide as the page, on a flatter curve (radius ~2.8 m) than the page (~1.2 m).
    const float lift = linkLayout ? 0.03f : 0.15f;
    const float tilt = linkLayout ? -0.18f : -0.698f;
    const float dockWide = linkLayout ? dock.w * mpp : wide * 1.037f;
    const float dockFar = std::max(0.5f, panelDist - lift);
    const float dockRadius = linkLayout ? dockFar : dockFar + 1.8f;
    const float dockY = bottom - (linkLayout ? (dock.y - page.h + dock.h / 2) * mpp : 0.126f);
    cut(dockPanel, dock, dockWide, dockWide / (6.2832f * dockRadius),
        pose(cx, dockY, lift, 0, tilt), layout);
    HmdMatrix34_t bar = mul(anchorM, pose(cx, dockY - 0.084f, lift + 0.01f, 0, tilt));
    ov->SetOverlayTransformAbsolute(grabBar, vr::TrackingUniverseStanding, &bar);
    if (layout || grabLit != grabShownLit) {
        if (layout) ov->SetOverlayCurvature(grabBar, 0.27f / (6.2832f * dockRadius));
        grab_look(grabLit);
        grabShownLit = grabLit;
    }
    if (!partsShown)
        for (auto o : {railPanel, dockPanel, grabBar}) ov->ShowOverlay(o);
    partsShown = true;
    partsDirty = partsLayout = false;
}

static bool device_pose(vr::TrackedDeviceIndex_t d, HmdMatrix34_t *m, HmdVector3_t *head)
{
    vr::TrackedDevicePose_t poses[vr::k_unMaxTrackedDeviceCount]{};
    // Predicted one panel period ahead (where the hand and the head will be when this update is scanned out): at
    // time 0 the controller pose is the last sample, so a hand moving at 0.5 m/s moved 7 mm a frame and the dashboard
    // followed in steps of one sample per panel frame (2026-12-15).
    VRSystem()->GetDeviceToAbsoluteTrackingPose(vr::TrackingUniverseStanding, poseAheadS, poses,
                                                vr::k_unMaxTrackedDeviceCount);
    if (d >= vr::k_unMaxTrackedDeviceCount || !poses[d].bPoseIsValid) return false;
    *m = poses[d].mDeviceToAbsoluteTracking;
    const auto &h = poses[vr::k_unTrackedDeviceIndex_Hmd].mDeviceToAbsoluteTracking;
    *head = {{h.m[0][3], h.m[1][3], h.m[2][3]}};
    return true;
}

static void grab_end()
{
    if (grabDevice == vr::k_unTrackedDeviceIndexInvalid) return;
    VROverlay()->TriggerLaserMouseHapticVibration(grabBar, 0.01f, 150.f, 0.5f);
    grabDevice = vr::k_unTrackedDeviceIndexInvalid;
}

// The dashboard's place is kept in the controller's frame while the bar is held, so it goes where the hand points.
static void grab_start(vr::TrackedDeviceIndex_t d)
{
    auto sys = VRSystem();
    if (sys->GetTrackedDeviceClass(d) != TrackedDeviceClass_Controller)
        d = sys->GetTrackedDeviceIndexForControllerRole(TrackedControllerRole_RightHand);
    HmdMatrix34_t c;
    HmdVector3_t head;
    if (!device_pose(d, &c, &head)) return;
    for (int j = 0; j < 3; j++) {
        grabLocal[j] = 0;
        for (int i = 0; i < 3; i++) grabLocal[j] += c.m[i][j] * (anchorM.m[i][3] - c.m[i][3]);
    }
    grabDevice = d;
    grabPulled = false;
    grabSince = std::chrono::steady_clock::now();
    VROverlay()->TriggerLaserMouseHapticVibration(grabBar, 0.03f, 150.f, 1.f);
}

// Each tick of a drag: the place follows the hand, and always faces the head.
static void grab_step()
{
    if (grabDevice == vr::k_unTrackedDeviceIndexInvalid) return;
    VRControllerState_t state{};
    if (VRSystem()->GetControllerState(grabDevice, &state, sizeof(state))) {
        const bool down = (state.ulButtonPressed & ButtonMaskFromId(k_EButton_SteamVR_Trigger)) != 0 ||
                          state.rAxis[1].x > 0.5f;
        if (down) grabPulled = true;
        else if (grabPulled) return grab_end();
    }
    HmdMatrix34_t c;
    HmdVector3_t head;
    if (!device_pose(grabDevice, &c, &head)) return;
    float at[3];
    for (int i = 0; i < 3; i++)
        at[i] = c.m[i][3] + c.m[i][0] * grabLocal[0] + c.m[i][1] * grabLocal[1] + c.m[i][2] * grabLocal[2];
    float nx = head.v[0] - at[0], nz = head.v[2] - at[2];
    float len = std::hypot(nx, nz);
    if (len < 0.001f) return;
    nx /= len, nz /= len;
    // neither in the face nor out of the room
    const float far = len < 0.8f ? 0.8f : len > 4.f ? 4.f : len;
    anchorM = {{{nz, 0, nx, head.v[0] - far * nx}, {0, 1, 0, at[1]}, {-nx, 0, nz, head.v[2] - far * nz}}};
    partsDirty = true;
}

// The bar's own events: hover lights it, the trigger takes hold of it.
static void grab_events()
{
    VREvent_t ev{};
    while (partsShown && grabBar && VROverlay()->PollNextOverlayEvent(grabBar, &ev, sizeof(ev))) {
        if (ev.eventType == VREvent_FocusEnter) {
            grabLit = true, partsDirty = true;
            VROverlay()->TriggerLaserMouseHapticVibration(grabBar, 0.005f, 150.f, 0.3f);
        } else if (ev.eventType == VREvent_FocusLeave) {
            grabLit = false, partsDirty = true;
            // no trigger to be read: the laser leaving the bar lets go, or the dashboard would stay on the hand
            if (!grabPulled && std::chrono::steady_clock::now() - grabSince > std::chrono::milliseconds(300)) grab_end();
        } else if (ev.eventType == VREvent_MouseButtonDown && ev.data.mouse.button == VRMouseButton_Left) {
            grab_start(ev.trackedDeviceIndex);
        } else if (ev.eventType == VREvent_MouseButtonUp && ev.data.mouse.button == VRMouseButton_Left) {
            grab_end();
        }
    }
}

static void place_panel()
{
    place_overlay(quickPanel, streamWasActive ? panelDist - 0.15f : panelDist,
                  streamWasActive ? panelDown + 0.04f : panelDown);
}

extern "C" void panel_eye_size(uint32_t *width, uint32_t *height)
{
    if (auto sys = VRSystem())
        sys->GetRecommendedRenderTargetSize(width, height);
}

extern "C" void panel_config(float width, float dist, float height, float curve, bool place)
{
    panelWidth = width, panelDist = dist, panelDown = -height, panelCurve = curve;
    if (!quickPanel) return;
    auto ov = VROverlay();
    (void)ov;
    partsDirty = partsLayout = true;
    if (place && quickState == 2) place_panel();
}

// SteamVR's settings for the settings pages (options.rs): kind 0 bool, 1 int, 2 float. False: no such key.
extern "C" bool setting_get(const char *section, const char *name, int kind, float *value)
{
    EVRSettingsError err = VRSettingsError_None;
    auto s = VRSettings();
    *value = kind == 0   ? (s->GetBool(section, name, &err) ? 1.f : 0.f)
             : kind == 1 ? (float)s->GetInt32(section, name, &err)
                         : s->GetFloat(section, name, &err);
    return err == VRSettingsError_None;
}

extern "C" bool setting_set(const char *section, const char *name, int kind, float value)
{
    EVRSettingsError err = VRSettingsError_None;
    auto s = VRSettings();
    if (kind == 0) s->SetBool(section, name, value > 0.5f, &err);
    else if (kind == 1) s->SetInt32(section, name, (int32_t)std::lround(value), &err);
    else s->SetFloat(section, name, value, &err);
    if (err != VRSettingsError_None)
        fprintf(stderr, "q1-panel: setting %s/%s: error %d\n", section, name, (int)err);
    return err == VRSettingsError_None;
}

extern "C" void panel_layout(bool open, bool link)
{
    if (railExpanded == open && linkLayout == link) return;
    railExpanded = open;
    linkLayout = link;
    partsLayout = true;
    sync_parts();
}

extern "C" bool bar_submit(const uint8_t *pixels, uint32_t w, uint32_t h)
{
    if (!pixels || !w || !h || !init_bar()) return false;
    auto ov = VROverlay();
    if (!barReady) {
        HmdVector2_t scale = {(float)w, (float)h};
        barPixels = (float)w;
        barHandle = h - layoutPx.dock.h;
        ov->SetOverlayMouseScale(barPanel, &scale);
    }
    if (ov->SetOverlayRaw(barPanel, (void *)pixels, w, h, 4) != VROverlayError_None) return false;
    barReady = true;
    return true;
}

extern "C" void controller_batteries(float *left, float *right)
{
    auto sys = VRSystem();
    auto read = [&](ETrackedControllerRole role) -> float {
        auto idx = sys->GetTrackedDeviceIndexForControllerRole(role);
        if (idx == k_unTrackedDeviceIndexInvalid) return -1.f;
        ETrackedPropertyError err = TrackedProp_Success;
        float v = sys->GetFloatTrackedDeviceProperty(idx, Prop_DeviceBatteryPercentage_Float, &err);
        return (err == TrackedProp_Success && v >= 0.f && v <= 1.f) ? v : -1.f;
    };
    *left = read(TrackedControllerRole_LeftHand);
    *right = read(TrackedControllerRole_RightHand);
}

// Steam's dashboard during Steam Link VR (2026-12-13). dashboard.enableDashboard is false so that the dashboard's web
// helpers (8 processes, ~300 MB) do not run beside our panel, but then the STEAM button opens nothing in a Steam Link
// VR session, where Steam's dashboard is the UI. The setting needs no restart: vrclient reads it each time an OpenVR
// app connects, and that app then starts the dashboard's vrwebhelper. So for the length of a session the setting is
// switched on in vrserver and a short-lived client of ours (--dashboard-host) connects; afterwards it is switched off
// and the web helpers are ended. quest1-frame-settings writes false again at every SteamVR start.
static constexpr auto kHostMarker = "/run/user/1000/q1-steam-dashboard"; // the setting is on because of us
// The dashboard of a Steam Link VR session is the PC's (pc_dashboard, 2026-12-14); the headset's own Steam dashboard is
// the fallback, and its web helpers (~300-500 MB of the headset's 4 GB) only start when neither the PC's nor ours opens.
static bool hostWanted;
static pid_t hostPid;
static std::chrono::steady_clock::time_point hostNext;

// What tells Steam Link VR from a local game or our own cinema (both are scene apps too): vrlink's process name.
static bool is_vrlink(uint32_t pid)
{
    if (!pid) return false;
    char path[32], comm[32] = {0};
    snprintf(path, sizeof(path), "/proc/%u/comm", pid);
    if (FILE *f = fopen(path, "r")) {
        if (!fgets(comm, sizeof(comm), f)) comm[0] = 0;
        fclose(f);
    }
    return strncmp(comm, "vrlink", 6) == 0;
}

// The dashboard's web helpers (only SteamVR's vrwebhelper: Steam's own is steamwebhelper); sig 0 counts them.
static int signal_webhelpers(int sig)
{
    int n = 0;
    DIR *d = opendir("/proc");
    if (!d) return 0;
    while (dirent *e = readdir(d)) {
        int pid = atoi(e->d_name);
        if (pid <= 0) continue;
        char path[300], exe[256];
        snprintf(path, sizeof(path), "/proc/%d/exe", pid);
        ssize_t len = readlink(path, exe, sizeof(exe) - 1);
        if (len <= 0) continue;
        exe[len] = 0;
        const char *base = strrchr(exe, '/');
        if (!base || strcmp(base, "/vrwebhelper") != 0) continue;
        n++;
        if (sig) kill(pid, sig);
    }
    closedir(d);
    return n;
}

static long mem_available_mb()
{
    long kb = -1;
    char line[128];
    if (FILE *f = fopen("/proc/meminfo", "r")) {
        while (fgets(line, sizeof(line), f))
            if (sscanf(line, "MemAvailable: %ld kB", &kb) == 1) break;
        fclose(f);
    }
    return kb < 0 ? -1 : kb / 1024;
}

static void host_stop();

static bool set_host_setting(bool on)
{
    EVRSettingsError err = VRSettingsError_None;
    VRSettings()->SetBool(k_pch_Dashboard_Section, k_pch_Dashboard_EnableDashboard_Bool, on, &err);
    if (err != VRSettingsError_None)
        fprintf(stderr, "q1-panel: dashboard setting %d: error %d\n", on, (int)err);
    return err == VRSettingsError_None;
}

// Called at the session's polls: starts the host once memory has settled, and again if its web helpers died.
static void host_poll(std::chrono::steady_clock::time_point now)
{
    if (hostPid > 0 && waitpid(hostPid, nullptr, WNOHANG) != 0) hostPid = 0;
    // Fallback only: nothing of Steam's dashboard runs until something asks for it (hostWanted).
    if (!hostWanted) {
        if (hostOn) host_stop();
        return;
    }
    if (now < hostNext) return;
    hostNext = now + std::chrono::seconds(10);
    if (hostPid > 0) return;
    const bool running = signal_webhelpers(0) > 0;
    if (running && hostOn) return;
    // ~300 MB more; q1-memguard ends apps under 80-200 MB, and a stream's start dips on its own
    long mb = mem_available_mb();
    if (!running && mb >= 0 && mb < 450) {
        fprintf(stderr, "q1-panel: Steam's dashboard waits for memory (%ld MB available)\n", mb);
        return;
    }
    if (FILE *f = fopen(kHostMarker, "w")) fclose(f);
    if (!set_host_setting(true)) return;
    hostOn = true;
    if (running) return; // started by an app that connected with STEAMVR_WEBHELPER=1: only the setting was missing
    pid_t pid = fork();
    if (pid == 0) {
        // the web helpers inherit this environment: not the panel's Vulkan shim, and STEAMVR_WEBHELPER=0 (the
        // system's default, device/holo-frame-mode.sh) would keep them from starting
        unsetenv("LD_PRELOAD");
        unsetenv("LD_LIBRARY_PATH");
        unsetenv("Q1_HOME_SERVICE");
        unsetenv("QUEST1_STEAMVR_COMPAT");
        setenv("STEAMVR_WEBHELPER", "1", 1);
        execl("/proc/self/exe", "q1-panel", "--dashboard-host", (char *)nullptr);
        _exit(127);
    }
    if (pid > 0) hostPid = pid;
    fprintf(stderr, "q1-panel: Steam's dashboard started (%ld MB available)\n", mb);
}

static void host_stop()
{
    if (!hostOn) return;
    set_host_setting(false); // first, or the next app to connect starts them again
    int n = signal_webhelpers(SIGTERM);
    unlink(kHostMarker);
    hostOn = false;
    fprintf(stderr, "q1-panel: Steam's dashboard stopped (%d web helpers ended)\n", n);
}

extern "C" void stock_dashboard_mode(bool on)
{
    if (on == stockChosen) return;
    stockChosen = on;
    fprintf(stderr, "q1-panel: the dashboard is %s\n", on ? "Steam's own" : "this panel");
    if (vrSessionWasActive) return; // counts when the session ends
    hostWanted = on;
    hostNext = {};
    if (!on) host_stop();
    // Steam's bar is given back by visible(); hidden by it when this panel is the dashboard again
}

static void poll_stream_overlay(IVROverlay *ov, std::chrono::steady_clock::time_point now)
{
    if (now < nextStreamCheck) return;
    nextStreamCheck = now + std::chrono::milliseconds(250);
    reap_cinema();
    // Steam Link VR (vrlink) is a full OpenVR scene app, not the flat
    // streaming_client overlay Theater mounts. While it runs, the
    // session is active in its own right: never start cinema over it, never
    // treat "no flat overlay" as "stream ended", and keep the quick panel
    // hidden until the VR session actually ends.
    // Only vrlink: q1-cinema is a scene app too, and taking any scene for a session made Theater start and stop
    // its cinema several times a second (2026-12-13); local games keep the panel's usual behaviour (visible()).
    const uint32_t scenePid = VRApplications()->GetCurrentSceneProcessId();
    const bool vrActive = is_vrlink(scenePid);
    if (vrActive && !vrSessionWasActive) {
        vrSessionWasActive = true;
        // The PC's dashboard is the one here; the headset's Steam host waits to be asked for (hostWanted), so the
        // stream's own start gets the memory first.
        hostWanted = false;
        hostNext = now + std::chrono::seconds(5);
        stop_cinema();
        streamWasActive = false;
        streamOv = k_ulOverlayHandleInvalid;
        theaterPlaced = false;
        if (standalone && quickState == 2 && quickPanel) {
            quickState = 0;
            ov->HideOverlay(quickPanel);
            fprintf(stderr, "q1-panel: VR scene started, quickPanel hidden (Steam Link VR)\n");
        }
        set_bar(ov, true);
        pageChosen = false;
        fprintf(stderr, "q1-panel: VR scene active (pid=%u), Theater stands down\n", scenePid);
    } else if (!vrActive && vrSessionWasActive) {
        vrSessionWasActive = false;
        hostWanted = stockChosen;
        hostNext = now + std::chrono::seconds(5);
        if (!stockChosen) host_stop();
        fprintf(stderr, "q1-panel: VR scene ended\n");
        if (standalone && !stockChosen && quickState == 0 && quickPanel) {
            quickState = 2;
            place_panel();
            ov->ShowOverlay(quickPanel);
            fprintf(stderr, "q1-panel: VR ended, quickPanel shown\n");
        }
    }
    if (vrSessionWasActive) {
        host_poll(now);
        return;
    }
    VROverlayHandle_t h = k_ulOverlayHandleInvalid;
    bool activeNow = find_stream_overlay(ov, &h);
    if (activeNow) {
        if (!streamWasActive || h != streamOv) {
            streamWasActive = true;
            streamOv = h;
            theaterPlaced = false;
            cinemaPoseApplied = false;
            if (cinemaEnabled) start_cinema();
            apply_theater(ov, true);
            if (standalone && quickState == 2 && quickPanel) {
                quickState = 0;
                ov->HideOverlay(quickPanel);
                fprintf(stderr, "q1-panel: stream started, hiding quickPanel for Theater Mode\n");
            }
        } else if (cinemaEnabled && cinemaPid > 0 && !cinemaPoseApplied) {
            apply_theater(ov, false);
        } else if (!ov->IsOverlayVisible(streamOv)) {
            apply_theater(ov, false);
        }
    } else if (streamWasActive) {
        streamWasActive = false;
        streamOv = k_ulOverlayHandleInvalid;
        theaterPlaced = false;
        cinemaPoseApplied = false;
        stop_cinema();
        unlink("/tmp/q1-stream-overlay-key");
        fprintf(stderr, "q1-panel: stream ended (stream overlay gone)\n");
        if (standalone && VRApplications()->GetCurrentSceneProcessId() == 0 && quickState == 0 &&
            quickPanel) {
            quickState = 2;
            place_panel();
            ov->ShowOverlay(quickPanel);
        }
    }
}

extern "C" bool stream_active()
{
    // A flat Remote Play overlay OR a running VR scene (Steam Link VR) both
    // mean "the PC session is live"; the Rust UI uses this to avoid offering
    // Theater controls/dead Disconnect over a VR session.
    return streamWasActive || vrSessionWasActive;
}

// SteamVR's cumulative compositor counters, the numbers q1-perfhud shows (src/q1perfhud): fps, the application's and
// the compositor's GPU milliseconds per frame, the reprojected share (%) and the frames dropped since the last call.
// False when there is no compositor yet or no short window to measure over.
extern "C" bool perf_stats(float *out)
{
    if (!VRCompositor()) return false;
    static bool havePrev = false;
    static Compositor_CumulativeStats prev = {};
    static std::chrono::steady_clock::time_point prevT;
    Compositor_CumulativeStats st = {};
    VRCompositor()->GetCumulativeStats(&st, sizeof(st));
    auto t = std::chrono::steady_clock::now();
    double dt = std::chrono::duration<double>(t - prevT).count();
    // The panel samples every 2 s while the Performance page is open; a longer gap means nobody was looking.
    bool ok = havePrev && dt > 0 && dt <= 10. && st.m_nPid == prev.m_nPid;
    double fps = 0, app = 0, cmp = 0, reproj = 0, drops = 0;
    if (ok) {
        double sub = double(st.m_nNumFrameSubmits) - double(prev.m_nNumFrameSubmits);
        double pres = double(st.m_nNumFramePresents) - double(prev.m_nNumFramePresents);
        fps = sub / dt;
        if (sub > 0) {
            app = (double(st.m_flSumApplicationGPUTimeMS) - double(prev.m_flSumApplicationGPUTimeMS)) / sub;
            cmp = (double(st.m_flSumCompositorGPUTimeMS) - double(prev.m_flSumCompositorGPUTimeMS)) / sub;
        }
        if (pres > 0) reproj = 100.0 * (double(st.m_nNumReprojectedFrames) - double(prev.m_nNumReprojectedFrames)) / pres;
        drops = double(st.m_nNumDroppedFrames) - double(prev.m_nNumDroppedFrames);
    }
    prev = st;
    prevT = t;
    havePrev = true;
    if (!ok) return false;
    out[0] = (float)fps;
    out[1] = (float)app;
    out[2] = (float)cmp;
    out[3] = (float)reproj;
    out[4] = (float)drops;
    return true;
}

// Steam's own dashboard can only be opened from here in a Steam Link VR session (the PC's, or the headset's as the
// fallback) and when SteamVR runs its dashboard; in the standalone setup nothing hosts it, and its buttons are hidden.
extern "C" bool steam_available()
{
    return !standalone || vrSessionWasActive || stockChosen;
}

extern "C" bool vr_stream_active()
{
    return vrSessionWasActive;
}

extern "C" void quick_reset()
{
    auto ov = VROverlay();
    // Put our panel back in front of where the user stands now (they may have moved or turned since it opened), and
    // forget the dragged bar's placement. In a Steam Link VR session the panel is the dashboard, so this is how the
    // user gets it back in view without closing and reopening it.
    if (quickPanel && quickState == 2) {
        place_panel();
        ov->ShowOverlay(quickPanel);
    }
    if (cinemaEnabled && cinemaPid > 0) {
        unlink("/tmp/q1-cinema-screen.pose");
        kill(cinemaPid, SIGUSR1);
        cinemaPoseApplied = false;
    }
    theaterPlaced = false;
    if (streamWasActive) apply_theater(ov, true);
    fprintf(stderr, "q1-panel: panel position reset\n");
}

extern "C" void theater_recenter()
{
    if (cinemaEnabled && cinemaPid > 0) {
        unlink("/tmp/q1-cinema-screen.pose");
        kill(cinemaPid, SIGUSR1);
        cinemaPoseApplied = false;
    }
    apply_theater(VROverlay(), true);
}

extern "C" void theater_cinema(bool enable)
{
    cinemaEnabled = enable;
    if (streamWasActive) {
        if (enable) {
            start_cinema();
            cinemaPoseApplied = false;
        } else {
            stop_cinema();
            theaterPlaced = false;
        }
        apply_theater(VROverlay(), true);
    }
}

extern "C" void theater_pad(bool on)
{
    theaterPad = on;
    if (streamWasActive) apply_theater(VROverlay(), false);
}

extern "C" void theater_config(float width, float dist, float curv)
{
    if (width >= 1.5f && width <= 5.0f) theaterWidth = width;
    if (dist >= 1.4f && dist <= 4.5f) theaterDist = dist;
    if (curv >= 0.0f && curv <= 0.65f) theaterCurv = curv;
    apply_theater(VROverlay(), true);
}

extern "C" void theater_focus()
{
    auto ov = VROverlay();
    if (standalone && quickState == 2 && quickPanel) {
        quickState = 0;
        ov->HideOverlay(quickPanel);
    }
    apply_theater(ov, false);
}

// Held by the grab bar: the loop keeps to the display's pace.
extern "C" bool grabbing() { return grabDevice != vr::k_unTrackedDeviceIndexInvalid; }
// Laser on the bar or holding it: the loop should already be ticking on the vsync, so the press and the first
// move of a drag are not held up by the 25 ms idle wait.
extern "C" bool grab_hot() { return grabDevice != vr::k_unTrackedDeviceIndexInvalid || (partsShown && grabLit); }

static bool visible_state();
extern "C" bool visible()
{
    const bool shown = visible_state();
    grab_events();
    grab_step();
    sync_parts();
    return shown;
}

static bool visible_state()
{
    auto ov = VROverlay();
    auto now = std::chrono::steady_clock::now();
    poll_stream_overlay(ov, now);
    if (vrSessionWasActive) {
        // Steam Link VR session (SteamVR on the PC). The STEAM button opens the PC's dashboard, drawn by the PC into
        // its picture (steam_tap, 2026-12-14); the menu long press opens our panel over it. The headset's own Steam
        // dashboard is only the fallback (hostWanted), because its web helpers take ~300-500 MB.
        poll_trigger(ov->IsDashboardVisible());
        if (!quickPanel) hostWanted = true; // ours cannot present: Steam's dashboard is the way in
        if (quickState == 2) {
            help_steam_dashboard(ov, false, now);
            if (now >= nextBar) {
                set_bar(ov, false);
                nextBar = now + std::chrono::milliseconds(500);
            }
        } else if (hostWanted) {
            // Steam's dashboard is the fallback and was asked for: open it as soon as its host is up.
            const bool open = ov->IsDashboardVisible();
            help_steam_dashboard(ov, open, now);
            if (!open && hostOn && now >= nextTry) {
                ov->ShowDashboard(steam);
                nextTry = now + std::chrono::seconds(1);
            }
        } else if (hostOn) {
            help_steam_dashboard(ov, ov->IsDashboardVisible(), now);
        }
        host_poll(now);
        wasOpen = ov->IsDashboardVisible();
        retryUntil = {};
        return quickState != 0;
    }
    if (standalone && stockChosen) {
        hostWanted = true;
        host_poll(now);
        const bool open = ov->IsDashboardVisible();
        poll_trigger(open);
        if (open && quickState == 2) { // one dashboard at a time
            quickState = 0;
            if (quickPanel) ov->HideOverlay(quickPanel);
        }
        if (barState == 0) set_bar(ov, true);
        help_steam_dashboard(ov, open, now);
        // Closed: a few seconds later its pages drop their caches (q1-ui trim; they rebuild them when opened).
        static std::chrono::steady_clock::time_point trimAt;
        if (open) trimAt = {};
        else if (wasOpen) trimAt = now + std::chrono::seconds(5);
        else if (trimAt.time_since_epoch().count() && now >= trimAt) {
            trimAt = {};
            if (system("timeout -k 1 30 /usr/local/bin/q1-ui trim >/dev/null 2>&1 &") != 0)
                fprintf(stderr, "q1-panel: could not trim Steam's pages\n");
        }
        wasOpen = open;
        prevScenePid = VRApplications()->GetCurrentSceneProcessId();
        return quickState != 0;
    }
    if (standalone) {
        poll_trigger(false);
        uint32_t pid = VRApplications()->GetCurrentSceneProcessId();
        if (pid != 0 && prevScenePid == 0 && quickState == 2) {
            quickState = 0;
            if (quickPanel) ov->HideOverlay(quickPanel);
        } else if (pid == 0 && prevScenePid != 0 && quickState == 0 && !streamWasActive) {
            quickState = 2;
            place_panel();
            if (quickPanel) ov->ShowOverlay(quickPanel);
            fprintf(stderr, "q1-panel: scene exited, quickPanel shown\n");
        }
        prevScenePid = pid;
        if (now >= nextBar) {
            set_bar(ov, false);
            nextBar = now + std::chrono::milliseconds(500);
        }
        return quickState != 0;
    }
    bool open = ov->IsDashboardVisible();
    poll_trigger(open);
    if (open && quickState == 2) {
        quickState = 0;
        if (quickPanel) ov->HideOverlay(quickPanel);
    }
    bool mine = open && panel && ov->IsActiveDashboardOverlay(panel);
    if (allowed && open && !mine) entered = true;
    if (!open || (mine && (entered || now >= grantUntil))) allowed = false;
    if (!open) selected = false;
    if (mine) selected = true;
    // One dock only: the dashboard's, in its workspace. The separate bar overlay is
    // no longer shown (it landed under the dashboard's dock and could not take input).
    bool wantBar = false;
    if (wantBar != barShown) {
        barShown = wantBar;
        if (wantBar) {
            place_overlay(barPanel, 0.9f, 0.34f);
            ov->ShowOverlay(barPanel);
        } else {
            ov->HideOverlay(barPanel);
        }
    }
    if (open && (!wasOpen || now >= nextBar)) {
        set_bar(ov, allowed && !mine);
        nextBar = now + std::chrono::milliseconds(200);
    }
    if (resident && open && !mine && !allowed && now >= nextTry) {
        bool stock = stock_dashboard(ov);
        if (!wasOpen || stock) {
            prompt = stock && selected;
            selected = false;
            ov->ShowDashboard(key);
            nextTry = now + std::chrono::milliseconds(350);
        }
    }
    if (open || (now < retryUntil && VRApplications()->GetCurrentSceneProcessId()))
        retryUntil = {};
    else if (now < retryUntil && now >= nextTry) {
        ov->ShowDashboard(key);
        nextTry = now + std::chrono::seconds(1);
    }
    wasOpen = open;
    // The quick overlays are our UI too: stay active (50 Hz, event polling) while
    // they are shown, or laser input would be handled at the 4 Hz idle rate.
    return (open && ov->IsOverlayVisible(panel)) || quickState != 0;
}

extern "C" bool bar_active()
{
    return barShown;
}

extern "C" bool game_running()
{
    return VRApplications()->GetCurrentSceneProcessId() != 0;
}

// A bar entry was chosen: the bar is too small for the menu or a page, so the full
// quick panel takes over (unless the dashboard is already showing it).
extern "C" void quick_show()
{
    if (VROverlay()->IsDashboardVisible()) return;
    quickState = 2;
    if (quickPanel) {
        place_panel();
        VROverlay()->ShowOverlay(quickPanel);
    }
}

extern "C" bool steam_requested()
{
    bool value = prompt;
    prompt = false;
    return value;
}

extern "C" bool dashboard_action(bool stock)
{
    auto ov = VROverlay();
    if (vrSessionWasActive) {
        // "Open Steam dashboard" is the PC's here too; the headset's own only when that can't be asked for (its web
        // helpers cost ~300-500 MB, so they never run unasked). Closing ours closes ours only.
        quickState = 0;
        if (quickPanel) ov->HideOverlay(quickPanel);
        if (!stock || pc_dashboard("remote_dashboard_open")) return true;
        VROverlayHandle_t target;
        if (ov->FindOverlay(steam, &target) != VROverlayError_None) return false;
        hostWanted = true;
        hostNext = {};
        host_poll(std::chrono::steady_clock::now());
        ov->ShowDashboard(steam);
        return true;
    }
    bool wasQuick = quickState != 0;
    quickState = 0;
    if (quickPanel) ov->HideOverlay(quickPanel);
    if (standalone && stock && stockChosen) {
        if (!hostOn) return false;
        ov->ShowDashboard(steam);
        return true;
    }
    if (standalone) return !stock;
    VROverlayHandle_t target;
    if (stock && ov->FindOverlay(steam, &target) != VROverlayError_None) return false;
    allowed = stock;
    entered = false;
    grantUntil = std::chrono::steady_clock::now() + std::chrono::seconds(2);
    if (stock) set_bar(ov, true);
    if (stock || ov->IsDashboardVisible())
        ov->ShowDashboard(stock ? steam : nullptr);
    else if (wasQuick)
        ov->ShowDashboard(key); // closing the quick panel goes back to the Rust dashboard
    return true;
}
static bool closed;
extern "C" void detach_panel()
{
    auto ov = VROverlay();
    if (barState == 0) set_bar(ov, true);
    host_stop();
    if (quickPanel) {
        ov->ClearOverlayTexture(quickPanel);
        ov->DestroyOverlay(quickPanel);
        quickPanel = 0;
    }
    for (auto o : {&railPanel, &dockPanel, &grabBar})
        if (*o) {
            ov->DestroyOverlay(*o);
            *o = 0;
        }
    partsShown = false;
    if (barPanel) {
        ov->DestroyOverlay(barPanel);
        barPanel = 0;
    }
    if (panel) {
        ov->ClearOverlayTexture(panel);
        ov->DestroyOverlay(panel);
        panel = k_ulOverlayHandleInvalid;
    }
    if (icon) {
        ov->DestroyOverlay(icon);
        icon = k_ulOverlayHandleInvalid;
    }
    VR_Shutdown();
    closed = true;
}

extern "C" int next_event(float *x, float *y)
{
    VREvent_t ev{};
    while (VRSystem()->PollNextEvent(&ev, sizeof(ev)))
        if (ev.eventType == VREvent_Quit) {
            VRSystem()->AcknowledgeQuit_Exiting();
            return -1;
        }
    // A queued leave from the previous window can arrive after the new focus.
    static VROverlayHandle_t pointerWindow;
    auto left = [&](VROverlayHandle_t o) {
        if (ev.eventType != VREvent_FocusLeave || pointerWindow != o) return false;
        pointerWindow = 0;
        return true;
    };
    for (auto o : {quickPanel, railPanel, dockPanel})
        while (quickState == 2 && o && VROverlay()->PollNextOverlayEvent(o, &ev, sizeof(ev))) {
            if (ev.eventType == VREvent_Quit || ev.eventType == VREvent_OverlayClosed)
                return -1;
            if (ev.eventType == VREvent_MouseButtonUp) grab_end();
            if (ev.eventType == VREvent_MouseMove || (ev.eventType == VREvent_MouseButtonDown &&
                ev.data.mouse.button == VRMouseButton_Left)) {
                pointerWindow = o;
                *x = ev.data.mouse.x - layoutPx.gutter;
                *y = ev.data.mouse.y;
                // In standalone mode quickPanel is the main panel (1/2); otherwise 7/8 so
                // Back returns to the dashboard.
                if (standalone)
                    return ev.eventType == VREvent_MouseMove ? 1 : 2;
                return ev.eventType == VREvent_MouseMove ? 7 : 8;
            }
            // the trigger let go, or the laser off the panel: a slider held is let go
            if (left(o)) return 10;
            if (ev.eventType == VREvent_MouseButtonUp && ev.data.mouse.button == VRMouseButton_Left)
                return 9;
            if (ev.eventType == VREvent_ScrollDiscrete || ev.eventType == VREvent_ScrollSmooth) {
                *x = ev.data.scroll.xdelta;
                *y = ev.data.scroll.ydelta;
                return 3;
            }
        }
    while (barShown && VROverlay()->PollNextOverlayEvent(barPanel, &ev, sizeof(ev))) {
        if (ev.eventType == VREvent_Quit || ev.eventType == VREvent_OverlayClosed)
            return -1;
        if (left(barPanel)) {
            dragging = false;
            return 10;
        }
        // The grab handle is the bottom strip of the bar texture (drawn by Rust).
        if (ev.eventType == VREvent_MouseButtonUp && ev.data.mouse.button == VRMouseButton_Left) {
            dragging = false;
            continue;
        }
        if (ev.eventType == VREvent_MouseButtonDown &&
            ev.data.mouse.button == VRMouseButton_Left && ev.data.mouse.y < barHandle &&
            std::abs(ev.data.mouse.x - barPixels / 2) < barPixels / 8) {
            dragging = true;
            dragX = ev.data.mouse.x;
            dragY = ev.data.mouse.y;
            continue;
        }
        if (ev.eventType == VREvent_MouseMove && dragging) {
            float mx = (ev.data.mouse.x - dragX) * barWidth / barPixels;
            float my = (ev.data.mouse.y - dragY) * barWidth / barPixels;
            dragX = ev.data.mouse.x;
            dragY = ev.data.mouse.y;
            for (int i = 0; i < 3; i++)
                barM.m[i][3] += barM.m[i][0] * mx + barM.m[i][1] * my;
            VROverlay()->SetOverlayTransformAbsolute(barPanel, TrackingUniverseStanding, &barM);
            continue;
        }
        if (ev.eventType == VREvent_MouseMove || (ev.eventType == VREvent_MouseButtonDown &&
            ev.data.mouse.button == VRMouseButton_Left)) {
            pointerWindow = barPanel;
            *x = ev.data.mouse.x;
            *y = ev.data.mouse.y;
            return ev.eventType == VREvent_MouseMove ? 4 : 5;
        }
        if (ev.eventType == VREvent_ScrollDiscrete || ev.eventType == VREvent_ScrollSmooth) {
            *x = ev.data.scroll.xdelta;
            *y = ev.data.scroll.ydelta;
            return 6;
        }
    }
    while (panel && VROverlay()->PollNextOverlayEvent(panel, &ev, sizeof(ev))) {
        if (ev.eventType == VREvent_Quit || ev.eventType == VREvent_OverlayClosed)
            return -1;
        if (ev.eventType == VREvent_MouseMove || (ev.eventType == VREvent_MouseButtonDown &&
            ev.data.mouse.button == VRMouseButton_Left)) {
            pointerWindow = panel;
            *x = ev.data.mouse.x - layoutPx.gutter;
            *y = ev.data.mouse.y;
            return ev.eventType == VREvent_MouseMove ? 1 : 2;
        }
        // the trigger let go, or the laser off the panel: a slider held is let go
        if (left(panel)) return 10;
        if (ev.eventType == VREvent_MouseButtonUp && ev.data.mouse.button == VRMouseButton_Left)
            return 9;
        // Thumbstick / trackpad: page the lists like the SteamOS dashboard does.
        if (ev.eventType == VREvent_ScrollDiscrete || ev.eventType == VREvent_ScrollSmooth) {
            *x = ev.data.scroll.xdelta;
            *y = ev.data.scroll.ydelta;
            return 3;
        }
    }
    return 0;
}

int main(int argc, char **argv)
{
    if (argc > 1 && strcmp(argv[1], "--dashboard-host") == 0) {
        EVRInitError e;
        VR_Init(&e, VRApplication_Overlay); // vrclient starts the dashboard's web helpers here
        if (e == VRInitError_None) VR_Shutdown();
        return e == VRInitError_None ? 0 : 1;
    }
    resident = std::getenv("Q1_HOME_SERVICE") != nullptr;
    EVRInitError err;
    VR_Init(&err, VRApplication_Overlay);
    if (err != VRInitError_None) return 1;
    int rc = 1;
    auto ov = VROverlay();
    EVRSettingsError serr = VRSettingsError_None;
    bool dashEnabled = VRSettings()->GetBool(k_pch_Dashboard_Section,
                                             k_pch_Dashboard_EnableDashboard_Bool, &serr);
    // A setting left on by a panel that was killed during a Steam Link VR session is ours, not the user's choice of
    // the dashboard-overlay mode: the web helpers it started are kept if the session still runs, ended otherwise.
    if (serr == VRSettingsError_None && dashEnabled && access(kHostMarker, F_OK) == 0) {
        hostOn = true;
        dashEnabled = false;
        if (!is_vrlink(VRApplications()->GetCurrentSceneProcessId())) host_stop();
    } else {
        unlink(kHostMarker);
    }
    if (serr == VRSettingsError_None && !dashEnabled) standalone = true;
    auto result = standalone
        ? VROverlayError_InvalidHandle
        : ov->CreateDashboardOverlay(key, "Orbit", &panel, &icon);
    if (result == VROverlayError_KeyInUse) {
        ov->ShowDashboard(key);
        rc = 0;
    } else {
        if (result != VROverlayError_None) {
            panel = k_ulOverlayHandleInvalid;
            icon = k_ulOverlayHandleInvalid;
            standalone = true;
            fprintf(stderr, "q1-panel: running standalone overlay (dashboard disabled)\n");
        }
        if (!quickPanel)
            ov->CreateOverlay("quest1.native.quick", "Orbit", &quickPanel);
        rc = panel_run();
        if (!closed) detach_panel();
    }
    stop_cinema();
    if (!closed) VR_Shutdown();
    return rc;
}
