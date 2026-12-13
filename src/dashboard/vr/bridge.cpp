#include <openvr.h>
#include <cstdint>
#include <cstdio>
#include <chrono>
#include <cmath>
#include <cstdlib>
using namespace vr;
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
static bool triggerDown;
static std::chrono::steady_clock::time_point triggerSince;
static void place_overlay(VROverlayHandle_t o, float dist, float down);

static void poll_trigger(bool dashboardOpen)
{
    auto sys = VRSystem();
    auto idx = sys->GetTrackedDeviceIndexForControllerRole(TrackedControllerRole_LeftHand);
    if (idx == k_unTrackedDeviceIndexInvalid) return;
    VRControllerState_t state{};
    if (!sys->GetControllerState(idx, &state, sizeof(state))) return;
    bool down = (state.ulButtonPressed & ButtonMaskFromId(k_EButton_ApplicationMenu)) != 0;
    auto now = std::chrono::steady_clock::now();
    if (down && !triggerDown) triggerSince = now;
    if (!down && triggerDown &&
        now - triggerSince > std::chrono::milliseconds(700)) {
        // The dashboard bar is the only dock now; the long press toggles the panel.
        quickState = dashboardOpen || quickState == 2 ? 0 : 2;
        if (quickPanel) {
            if (quickState == 2) {
                place_overlay(quickPanel, 1.6f, 0.06f);
                VROverlay()->ShowOverlay(quickPanel);
            } else {
                VROverlay()->HideOverlay(quickPanel);
            }
        }
    }
    triggerDown = down;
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
static void set_bar(IVROverlay *ov, bool show)
{
    VROverlayHandle_t h;
    if (ov->FindOverlay(bar, &h) != VROverlayError_None) return;
    bool visible = ov->IsOverlayVisible(h);
    // Alpha as well as visibility: if Steam's dashboard re-shows its bar between two
    // checks, it stays invisible until we give it back.
    VROverlayError err = VROverlayError_None;
    if (show) {
        if (!visible) err = ov->ShowOverlay(h);
        ov->SetOverlayAlpha(h, 1.f);
    } else {
        if (visible) err = ov->HideOverlay(h);
        ov->SetOverlayAlpha(h, 0.f);
    }
    int state = show ? 1 : 0;
    if (state != barState) {
        fprintf(stderr, "q1-panel: Steam dashboard bar %s (was visible: %d, result: %d)\n",
                show ? "given back" : "removed", (int)visible, (int)err);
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
    bool ok = VROverlay()->SetOverlayTexture(panel, &tex) == VROverlayError_None;
    if (quickPanel)
        ok = VROverlay()->SetOverlayTexture(quickPanel, &tex) == VROverlayError_None && ok;
    return ok;
}

extern "C" bool show(uint32_t w, uint32_t h)
{
    HmdVector2_t scale = {(float)w, (float)h};
    auto ov = VROverlay();
    if (ov->SetOverlayWidthInMeters(panel, 2.25f) ||
        ov->SetOverlayInputMethod(panel, VROverlayInputMethod_Mouse) ||
        ov->SetOverlayMouseScale(panel, &scale))
        return false;
    ov->SetOverlayCurvature(panel, 0.24f);
    ov->SetOverlayFlag(panel, VROverlayFlags_EnableClickStabilization, true);
    // Thumbstick scrolling arrives only when the overlay asks for it.
    ov->SetOverlayFlag(panel, VROverlayFlags_SendVRDiscreteScrollEvents, true);
    uint32_t pixels[32][32]{};
    for (int y = 5; y < 27; ++y)
        for (int x = 5; x < 27; ++x)
            if ((x < 14 || x > 17) && (y < 14 || y > 17))
                pixels[y][x] = 0xffcfe856;
    ov->SetOverlayRaw(icon, pixels, 32, 32, 4);
    // The main panel as a normal overlay too: shown by the long press when the
    // dashboard is closed, so the UI is reachable without Steam's dashboard host.
    if (!quickPanel &&
        ov->CreateOverlay("quest1.native.quick", "Quest Quick Panel", &quickPanel) ==
            VROverlayError_None) {
        HmdMatrix34_t m = {{{1, 0, 0, 0}, {0, 1, 0, -0.06f}, {0, 0, 1, -1.8f}}};
        ov->SetOverlayTransformTrackedDeviceRelative(quickPanel, k_unTrackedDeviceIndex_Hmd, &m);
        ov->SetOverlayWidthInMeters(quickPanel, 2.25f);
        ov->SetOverlayInputMethod(quickPanel, VROverlayInputMethod_Mouse);
        HmdVector2_t scale = {(float)w, (float)h};
        ov->SetOverlayMouseScale(quickPanel, &scale);
        ov->SetOverlayCurvature(quickPanel, 0.24f);
        ov->SetOverlayFlag(quickPanel, VROverlayFlags_EnableClickStabilization, true);
        ov->SetOverlayFlag(quickPanel, VROverlayFlags_SendVRDiscreteScrollEvents, true);
    }
    if (!resident || !VRApplications()->GetCurrentSceneProcessId()) {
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
    if (ov->CreateOverlay("quest1.native.bar", "Quest Bar", &barPanel) != VROverlayError_None)
        return false;
    ov->SetOverlayWidthInMeters(barPanel, 1.1f);
    ov->SetOverlayInputMethod(barPanel, VROverlayInputMethod_Mouse);
    ov->SetOverlayCurvature(barPanel, 0.18f);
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
        fx = 0, fz = -1;
    } else {
        fx /= len, fz /= len;
    }
    HmdMatrix34_t t = {{{fz, 0, fx, m.m[0][3] - dist * fx},
                        {0, 1, 0, m.m[1][3] - down},
                        {-fx, 0, fz, m.m[2][3] - dist * fz}}};
    VROverlay()->SetOverlayTransformAbsolute(o, vr::TrackingUniverseStanding, &t);
    if (o == barPanel) barM = t;
}

extern "C" bool bar_submit(const uint8_t *pixels, uint32_t w, uint32_t h)
{
    if (!pixels || !w || !h || !init_bar()) return false;
    auto ov = VROverlay();
    if (!barReady) {
        HmdVector2_t scale = {(float)w, (float)h};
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

extern "C" bool visible()
{
    auto ov = VROverlay();
    bool open = ov->IsDashboardVisible();
    poll_trigger(open);
    auto now = std::chrono::steady_clock::now();
    if (open && quickState == 2) {
        quickState = 0;
        if (quickPanel) ov->HideOverlay(quickPanel);
    }
    bool mine = open && ov->IsActiveDashboardOverlay(panel);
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
    if (open && now >= nextBar) {
        set_bar(ov, allowed && !mine);
        nextBar = now + std::chrono::milliseconds(500);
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
        place_overlay(quickPanel, 1.6f, 0.06f);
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
    bool wasQuick = quickState != 0;
    quickState = 0;
    if (quickPanel) ov->HideOverlay(quickPanel);
    VROverlayHandle_t target;
    if (stock && ov->FindOverlay(steam, &target) != VROverlayError_None) return false;
    allowed = stock;
    entered = false;
    grantUntil = std::chrono::steady_clock::now() + std::chrono::seconds(2);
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
    if (quickPanel) {
        ov->ClearOverlayTexture(quickPanel);
        ov->DestroyOverlay(quickPanel);
        quickPanel = 0;
    }
    if (barPanel) {
        ov->DestroyOverlay(barPanel);
        barPanel = 0;
    }
    ov->ClearOverlayTexture(panel);
    ov->DestroyOverlay(panel);
    ov->DestroyOverlay(icon);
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
    // The quick panel shows the same 1024x608 texture as the dashboard overlay, so
    // its mouse coordinates are already panel coordinates: same event numbers.
    while (quickState == 2 && quickPanel &&
           VROverlay()->PollNextOverlayEvent(quickPanel, &ev, sizeof(ev))) {
        if (ev.eventType == VREvent_Quit || ev.eventType == VREvent_OverlayClosed)
            return -1;
        if (ev.eventType == VREvent_MouseMove || (ev.eventType == VREvent_MouseButtonDown &&
            ev.data.mouse.button == VRMouseButton_Left)) {
            *x = ev.data.mouse.x;
            *y = ev.data.mouse.y;
            // 7/8: the quick panel, so the panel knows Back came from there.
            return ev.eventType == VREvent_MouseMove ? 7 : 8;
        }
        if (ev.eventType == VREvent_ScrollDiscrete || ev.eventType == VREvent_ScrollSmooth) {
            *x = ev.data.scroll.xdelta;
            *y = ev.data.scroll.ydelta;
            return 3;
        }
    }
    while (barShown && VROverlay()->PollNextOverlayEvent(barPanel, &ev, sizeof(ev))) {
        if (ev.eventType == VREvent_Quit || ev.eventType == VREvent_OverlayClosed)
            return -1;
        // The grab handle is the bottom strip of the bar texture (drawn by Rust).
        if (ev.eventType == VREvent_MouseButtonUp && ev.data.mouse.button == VRMouseButton_Left) {
            dragging = false;
            continue;
        }
        if (ev.eventType == VREvent_MouseButtonDown &&
            ev.data.mouse.button == VRMouseButton_Left && ev.data.mouse.y < 12 &&
            ev.data.mouse.x > 330 && ev.data.mouse.x < 530) {
            dragging = true;
            dragX = ev.data.mouse.x;
            dragY = ev.data.mouse.y;
            continue;
        }
        if (ev.eventType == VREvent_MouseMove && dragging) {
            float mx = (ev.data.mouse.x - dragX) / 860.f * 1.1f;
            float my = (ev.data.mouse.y - dragY) / 56.f * (1.1f * 56 / 860);
            dragX = ev.data.mouse.x;
            dragY = ev.data.mouse.y;
            for (int i = 0; i < 3; i++)
                barM.m[i][3] += barM.m[i][0] * mx + barM.m[i][1] * my;
            VROverlay()->SetOverlayTransformAbsolute(barPanel, TrackingUniverseStanding, &barM);
            continue;
        }
        if (ev.eventType == VREvent_MouseMove || (ev.eventType == VREvent_MouseButtonDown &&
            ev.data.mouse.button == VRMouseButton_Left)) {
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
    while (VROverlay()->PollNextOverlayEvent(panel, &ev, sizeof(ev))) {
        if (ev.eventType == VREvent_Quit || ev.eventType == VREvent_OverlayClosed)
            return -1;
        if (ev.eventType == VREvent_MouseMove || (ev.eventType == VREvent_MouseButtonDown &&
            ev.data.mouse.button == VRMouseButton_Left)) {
            *x = ev.data.mouse.x;
            *y = ev.data.mouse.y;
            return ev.eventType == VREvent_MouseMove ? 1 : 2;
        }
        // Thumbstick / trackpad: page the lists like the SteamOS dashboard does.
        if (ev.eventType == VREvent_ScrollDiscrete || ev.eventType == VREvent_ScrollSmooth) {
            *x = ev.data.scroll.xdelta;
            *y = ev.data.scroll.ydelta;
            return 3;
        }
    }
    return 0;
}

int main()
{
    resident = std::getenv("Q1_HOME_SERVICE") != nullptr;
    EVRInitError err;
    VR_Init(&err, VRApplication_Overlay);
    if (err != VRInitError_None) return 1;
    int rc = 1;
    auto ov = VROverlay();
    auto result = ov->CreateDashboardOverlay(key, "Quest", &panel, &icon);
    if (result == VROverlayError_KeyInUse) {
        ov->ShowDashboard(key);
        rc = 0;
    } else if (result == VROverlayError_None) {
        rc = panel_run();
        if (!closed) detach_panel();
    }
    if (!closed) VR_Shutdown();
    return rc;
}
