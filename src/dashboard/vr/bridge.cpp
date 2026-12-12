#include <openvr.h>
#include <cstdint>
#include <cstdio>
using namespace vr;
static VROverlayHandle_t panel, icon;
static constexpr auto key = "quest1.native.panel";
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
    return VROverlay()->SetOverlayTexture(panel, &tex) == VROverlayError_None;
}

extern "C" bool show(uint32_t w, uint32_t h)
{
    HmdVector2_t scale = {(float)w, (float)h};
    auto ov = VROverlay();
    if (ov->SetOverlayWidthInMeters(panel, 2.25f) ||
        ov->SetOverlayInputMethod(panel, VROverlayInputMethod_Mouse) ||
        ov->SetOverlayMouseScale(panel, &scale))
        return false;
    ov->SetOverlayFlag(panel, VROverlayFlags_EnableClickStabilization, true);
    uint32_t pixels[32][32]{};
    for (int y = 5; y < 27; ++y)
        for (int x = 5; x < 27; ++x)
            if ((x < 14 || x > 17) && (y < 14 || y > 17))
                pixels[y][x] = 0xffcfe856;
    ov->SetOverlayRaw(icon, pixels, 32, 32, 4);
    ov->ShowDashboard(key);
    return true;
}

extern "C" bool visible() { return VROverlay()->IsOverlayVisible(panel); }
static bool closed;
extern "C" void detach_panel()
{
    auto ov = VROverlay();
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
    while (VROverlay()->PollNextOverlayEvent(panel, &ev, sizeof(ev))) {
        if (ev.eventType == VREvent_Quit || ev.eventType == VREvent_OverlayClosed)
            return -1;
        if (ev.eventType == VREvent_MouseMove || (ev.eventType == VREvent_MouseButtonDown &&
            ev.data.mouse.button == VRMouseButton_Left)) {
            *x = ev.data.mouse.x;
            *y = ev.data.mouse.y;
            return ev.eventType == VREvent_MouseMove ? 1 : 2;
        }
    }
    return 0;
}

int main()
{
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
