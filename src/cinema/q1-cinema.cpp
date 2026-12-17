// q1-cinema: lightweight 72 fps Vulkan 3D Luxury Cinema VR scene for Quest1-SteamOS Theater Mode.
//
// Renders a full stereo 3D luxury cinema room (tiered burgundy carpet, 3 rows of plush red velvet
// couches with leather armrests and cupholders, front tower & side-wall surround speakers,
// pleated crimson stage curtains, warm art-deco sconces, recessed carpeted exit hallways with
// double panic-bar doors and glowing EXIT signs, coffered ceiling, rear projection booth).
//
// Anchors around the user's HMD position/yaw at startup (and on SIGUSR1 recenter) and publishes
// the exact 3D world pose of the front movie screen to /tmp/q1-cinema-screen.pose so q1-panel
// mounts streaming_client's OpenVR world overlay flush on the cinema screen.

#define VK_NO_PROTOTYPES
#include <openvr.h>
#include <vulkan/vulkan.h>

#include <algorithm>
#include <cmath>
#include <csignal>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <dlfcn.h>
#include <fstream>
#include <sstream>
#include <string>
#include <unistd.h>
#include <vector>

// Dynamic Vulkan function table (quest1_vkshim exports vkGetInstanceProcAddr / vkGetDeviceProcAddr).
#define VK_GLOBAL_FUNCS(X) \
    X(vkCreateInstance)
#define VK_INST_FUNCS(X) \
    X(vkDestroyInstance) \
    X(vkEnumeratePhysicalDevices) \
    X(vkGetPhysicalDeviceQueueFamilyProperties) \
    X(vkGetPhysicalDeviceMemoryProperties) \
    X(vkCreateDevice) \
    X(vkGetDeviceProcAddr)
#define VK_DEV_FUNCS(X) \
    X(vkGetDeviceQueue) \
    X(vkCreateRenderPass) \
    X(vkCreateImage) \
    X(vkGetImageMemoryRequirements) \
    X(vkAllocateMemory) \
    X(vkBindImageMemory) \
    X(vkCreateImageView) \
    X(vkCreateFramebuffer) \
    X(vkCreateShaderModule) \
    X(vkCreatePipelineLayout) \
    X(vkCreateGraphicsPipelines) \
    X(vkCreateBuffer) \
    X(vkGetBufferMemoryRequirements) \
    X(vkBindBufferMemory) \
    X(vkMapMemory) \
    X(vkUnmapMemory) \
    X(vkCreateCommandPool) \
    X(vkAllocateCommandBuffers) \
    X(vkCreateFence) \
    X(vkWaitForFences) \
    X(vkResetFences) \
    X(vkResetCommandBuffer) \
    X(vkBeginCommandBuffer) \
    X(vkCmdBeginRenderPass) \
    X(vkCmdBindPipeline) \
    X(vkCmdBindVertexBuffers) \
    X(vkCmdBindIndexBuffer) \
    X(vkCmdPushConstants) \
    X(vkCmdDrawIndexed) \
    X(vkCmdEndRenderPass) \
    X(vkEndCommandBuffer) \
    X(vkQueueSubmit) \
    X(vkDeviceWaitIdle)

static PFN_vkGetInstanceProcAddr pfn_vkGetInstanceProcAddr;
#define DECL_VK(fn) static PFN_##fn fn;
VK_GLOBAL_FUNCS(DECL_VK)
VK_INST_FUNCS(DECL_VK)
VK_DEV_FUNCS(DECL_VK)
#undef DECL_VK

static bool load_vk_global() {
    void *lib = dlopen("libvulkan.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!lib) lib = dlopen("libvulkan.so", RTLD_NOW | RTLD_LOCAL);
    if (!lib) return false;
    pfn_vkGetInstanceProcAddr = (PFN_vkGetInstanceProcAddr)dlsym(lib, "vkGetInstanceProcAddr");
    if (!pfn_vkGetInstanceProcAddr) return false;
#define LOAD_G(fn) fn = (PFN_##fn)pfn_vkGetInstanceProcAddr(VK_NULL_HANDLE, #fn); if (!fn) return false;
    VK_GLOBAL_FUNCS(LOAD_G)
#undef LOAD_G
    return true;
}

static bool load_vk_instance(VkInstance inst) {
#define LOAD_I(fn) fn = (PFN_##fn)pfn_vkGetInstanceProcAddr(inst, #fn); if (!fn) return false;
    VK_INST_FUNCS(LOAD_I)
#undef LOAD_I
    return true;
}

static bool load_vk_device(VkDevice dev) {
#define LOAD_D(fn) fn = (PFN_##fn)vkGetDeviceProcAddr(dev, #fn); if (!fn) return false;
    VK_DEV_FUNCS(LOAD_D)
#undef LOAD_D
    return true;
}

using namespace vr;

static volatile sig_atomic_t g_quit = 0;
static volatile sig_atomic_t g_recenter = 0;

static void on_sigterm(int) { g_quit = 1; }
static void on_sigusr1(int) { g_recenter = 1; }

// ---- Minimal 3D math ----
struct Vec3 {
    float x, y, z;
};
struct Mat4 {
    float m[16]; // column-major for Vulkan/GLSL
};

static Vec3 operator+(Vec3 a, Vec3 b) { return {a.x + b.x, a.y + b.y, a.z + b.z}; }
static Vec3 operator-(Vec3 a, Vec3 b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
static Vec3 operator*(Vec3 a, float s) { return {a.x * s, a.y * s, a.z * s}; }

static Vec3 cross(Vec3 a, Vec3 b) {
    return {a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x};
}
static Vec3 normalize(Vec3 v) {
    float l = std::sqrt(v.x * v.x + v.y * v.y + v.z * v.z);
    return l > 1e-6f ? Vec3{v.x / l, v.y / l, v.z / l} : Vec3{0, 1, 0};
}

static Mat4 mul(const Mat4 &a, const Mat4 &b) {
    Mat4 r{};
    for (int c = 0; c < 4; ++c)
        for (int row = 0; row < 4; ++row) {
            float s = 0;
            for (int k = 0; k < 4; ++k) s += a.m[k * 4 + row] * b.m[c * 4 + k];
            r.m[c * 4 + row] = s;
        }
    return r;
}

static Mat4 from_ovr44(const HmdMatrix44_t &h) {
    Mat4 r{};
    for (int row = 0; row < 4; ++row)
        for (int col = 0; col < 4; ++col) r.m[col * 4 + row] = h.m[row][col];
    return r;
}

static Mat4 from_ovr34(const HmdMatrix34_t &h) {
    Mat4 r{};
    for (int row = 0; row < 3; ++row)
        for (int col = 0; col < 4; ++col) r.m[col * 4 + row] = h.m[row][col];
    r.m[15] = 1.0f;
    return r;
}

static Mat4 invert_rigid(const Mat4 &a) {
    // Invert rigid-body transform [R t; 0 1]
    Mat4 r{};
    for (int i = 0; i < 3; ++i)
        for (int j = 0; j < 3; ++j) r.m[j * 4 + i] = a.m[i * 4 + j];
    float tx = a.m[12], ty = a.m[13], tz = a.m[14];
    r.m[12] = -(r.m[0] * tx + r.m[4] * ty + r.m[8] * tz);
    r.m[13] = -(r.m[1] * tx + r.m[5] * ty + r.m[9] * tz);
    r.m[14] = -(r.m[2] * tx + r.m[6] * ty + r.m[10] * tz);
    r.m[15] = 1.0f;
    return r;
}

// ---- Vertex & procedural cinema builder ----
struct Vertex {
    float px, py, pz;
    float nx, ny, nz;
    float cr, cg, cb;
    float emissive;
};

struct PushConstants {
    float mvp[16];
    float eye[4];
};

struct MeshBuilder {
    std::vector<Vertex> verts;
    std::vector<uint32_t> indices;

    void quad(Vec3 a, Vec3 b, Vec3 c, Vec3 d, Vec3 col, float emissive = 0.0f) {
        Vec3 n = normalize(cross(b - a, c - a));
        uint32_t base = (uint32_t)verts.size();
        for (Vec3 p : {a, b, c, d}) {
            verts.push_back({p.x, p.y, p.z, n.x, n.y, n.z, col.x, col.y, col.z, emissive});
        }
        indices.insert(indices.end(), {base, base + 1, base + 2, base, base + 2, base + 3});
    }

    void box(Vec3 lo, Vec3 hi, Vec3 col, float emissive = 0.0f) {
        float x0 = lo.x, y0 = lo.y, z0 = lo.z;
        float x1 = hi.x, y1 = hi.y, z1 = hi.z;
        // +Z front
        quad({x0, y0, z1}, {x1, y0, z1}, {x1, y1, z1}, {x0, y1, z1}, col, emissive);
        // -Z back
        quad({x1, y0, z0}, {x0, y0, z0}, {x0, y1, z0}, {x1, y1, z0}, col, emissive);
        // +X right
        quad({x1, y0, z1}, {x1, y0, z0}, {x1, y1, z0}, {x1, y1, z1}, col, emissive);
        // -X left
        quad({x0, y0, z0}, {x0, y0, z1}, {x0, y1, z1}, {x0, y1, z0}, col, emissive);
        // +Y top
        quad({x0, y1, z1}, {x1, y1, z1}, {x1, y1, z0}, {x0, y1, z0}, col, emissive);
        // -Y bottom
        quad({x0, y0, z0}, {x1, y0, z0}, {x1, y0, z1}, {x0, y0, z1}, col, emissive);
    }

    // Luxury red velvet cinema couch / loveseat (facing -Z)
    void luxury_couch(float cx, float floorY, float cz, float width) {
        const Vec3 redVelvet{0.56f, 0.055f, 0.075f};
        const Vec3 redDeep{0.42f, 0.035f, 0.055f};
        const Vec3 redBright{0.64f, 0.075f, 0.095f};
        const Vec3 leather{0.11f, 0.06f, 0.05f};
        const Vec3 metal{0.58f, 0.56f, 0.52f};

        float hw = width * 0.5f;
        // Base plinth
        box({cx - hw, floorY, cz - 0.36f}, {cx + hw, floorY + 0.16f, cz + 0.36f}, leather);
        // Plush footrest cushion (slightly extended forward)
        box({cx - hw + 0.08f, floorY + 0.08f, cz - 0.56f},
            {cx + hw - 0.08f, floorY + 0.24f, cz - 0.34f}, redDeep);
        // Main seat cushion (split into two plush tufted pillows if wide)
        int cushions = width > 1.15f ? 2 : 1;
        float cw = (width - 0.24f) / cushions;
        for (int i = 0; i < cushions; ++i) {
            float sx0 = cx - hw + 0.12f + i * cw + 0.015f;
            float sx1 = sx0 + cw - 0.03f;
            box({sx0, floorY + 0.16f, cz - 0.38f}, {sx1, floorY + 0.42f, cz + 0.26f}, redVelvet);
            // Tufted lower back bolster
            box({sx0, floorY + 0.42f, cz + 0.16f}, {sx1, floorY + 0.88f, cz + 0.38f}, redVelvet);
            // Plush headrest pillow
            box({sx0 + 0.03f, floorY + 0.86f, cz + 0.18f},
                {sx1 - 0.03f, floorY + 1.08f, cz + 0.40f}, redBright);
        }
        // Rear wooden/leather shell
        box({cx - hw, floorY + 0.16f, cz + 0.38f}, {cx + hw, floorY + 1.04f, cz + 0.44f}, leather);

        // Wide luxury armrests (left, right, and optional center console)
        auto armrest = [&](float ax) {
            box({ax - 0.075f, floorY + 0.16f, cz - 0.36f},
                {ax + 0.075f, floorY + 0.62f, cz + 0.34f}, redDeep);
            // Padded dark leather top pad
            box({ax - 0.082f, floorY + 0.60f, cz - 0.38f},
                {ax + 0.082f, floorY + 0.66f, cz + 0.34f}, leather);
            // Brushed metal cupholder rim
            box({ax - 0.042f, floorY + 0.655f, cz - 0.32f},
                {ax + 0.042f, floorY + 0.675f, cz - 0.23f}, metal);
        };
        armrest(cx - hw + 0.05f);
        armrest(cx + hw - 0.05f);
    }

    // Front tower cinema speaker flanking the screen
    void front_speaker(float cx, float floorY, float cz) {
        const Vec3 cab{0.065f, 0.065f, 0.075f};
        const Vec3 grille{0.035f, 0.038f, 0.045f};
        const Vec3 ring{0.42f, 0.44f, 0.48f};
        const Vec3 cone{0.11f, 0.11f, 0.13f};

        box({cx - 0.28f, floorY, cz - 0.24f}, {cx + 0.28f, floorY + 2.15f, cz + 0.24f}, cab);
        box({cx - 0.24f, floorY + 0.12f, cz + 0.235f},
            {cx + 0.24f, floorY + 2.02f, cz + 0.26f}, grille);
        // Dual woofers + horn tweeter on +Z face (facing the audience)
        for (float wy : {0.55f, 1.15f}) {
            box({cx - 0.16f, floorY + wy - 0.16f, cz + 0.255f},
                {cx + 0.16f, floorY + wy + 0.16f, cz + 0.275f}, ring);
            box({cx - 0.12f, floorY + wy - 0.12f, cz + 0.27f},
                {cx + 0.12f, floorY + wy + 0.12f, cz + 0.285f}, cone);
        }
        // High-frequency horn tweeter
        box({cx - 0.14f, floorY + 1.62f, cz + 0.255f},
            {cx + 0.14f, floorY + 1.84f, cz + 0.28f}, ring);
        box({cx - 0.10f, floorY + 1.66f, cz + 0.275f},
            {cx + 0.10f, floorY + 1.80f, cz + 0.29f}, grille);
    }

    // Side-wall surround speaker mounted along left (side = -1) or right (side = +1) wall
    void wall_speaker(float side, float y, float z) {
        const Vec3 cab{0.07f, 0.07f, 0.08f};
        const Vec3 grille{0.035f, 0.038f, 0.045f};
        const Vec3 ring{0.44f, 0.46f, 0.50f};
        const Vec3 bracket{0.18f, 0.18f, 0.20f};

        float wallX = side * 4.90f;
        float x0 = side < 0 ? wallX : wallX - 0.26f;
        float x1 = side < 0 ? wallX + 0.26f : wallX;
        // Mounting bracket
        box({side < 0 ? wallX - 0.02f : wallX - 0.08f, y - 0.06f, z - 0.08f},
            {side < 0 ? wallX + 0.08f : wallX + 0.02f, y + 0.06f, z + 0.08f}, bracket);
        // Speaker enclosure
        box({x0, y - 0.34f, z - 0.22f}, {x1, y + 0.34f, z + 0.22f}, cab);
        // Front face pointing into the room
        float fx0 = side < 0 ? x1 - 0.01f : x0 - 0.02f;
        float fx1 = side < 0 ? x1 + 0.02f : x0 + 0.01f;
        box({fx0, y - 0.28f, z - 0.18f}, {fx1, y + 0.28f, z + 0.18f}, grille);
        // Woofer & tweeter rings
        float rx0 = side < 0 ? fx1 - 0.005f : fx0 - 0.015f;
        float rx1 = side < 0 ? fx1 + 0.015f : fx0 + 0.005f;
        box({rx0, y - 0.20f, z - 0.10f}, {rx1, y - 0.00f, z + 0.10f}, ring);
        box({rx0, y + 0.08f, z - 0.07f}, {rx1, y + 0.22f, z + 0.07f}, ring);
    }

    // Glowing illuminated EXIT sign with crisp 3D blocky "E X I T" letters facing into auditorium
    void exit_sign(float side, float y, float z) {
        const Vec3 housing{0.08f, 0.08f, 0.09f};
        const Vec3 glowBg{0.16f, 0.02f, 0.02f};
        const Vec3 glowRed{1.0f, 0.14f, 0.10f};
        float wallX = side * 4.88f;
        float x0 = side < 0 ? wallX : wallX - 0.10f;
        float x1 = side < 0 ? wallX + 0.10f : wallX;
        // Sign casing
        box({x0, y - 0.13f, z - 0.34f}, {x1, y + 0.13f, z + 0.34f}, housing);
        // Glowing backing face
        float fx0 = side < 0 ? x1 - 0.005f : x0 - 0.015f;
        float fx1 = side < 0 ? x1 + 0.015f : x0 + 0.005f;
        box({fx0, y - 0.10f, z - 0.30f}, {fx1, y + 0.10f, z + 0.30f}, glowBg, 0.6f);

        // Helper to draw a letter stroke on the face (u along Z, v along Y)
        // Left wall (-1): reading left->right goes +Z -> -Z? Wait: facing -X wall, left is +Z, right is -Z.
        // Right wall (+1): facing +X wall, left is -Z, right is +Z.
        float dir = side < 0 ? -1.0f : 1.0f;
        float lx0 = side < 0 ? fx1 - 0.003f : fx0 - 0.012f;
        float lx1 = side < 0 ? fx1 + 0.012f : fx0 + 0.003f;
        auto stroke = [&](float u0, float v0, float u1, float v1) {
            float za = z + dir * u0, zb = z + dir * u1;
            box({lx0, y + v0, std::min(za, zb)}, {lx1, y + v1, std::max(za, zb)}, glowRed, 1.8f);
        };
        // E (u: -0.24 .. -0.14)
        stroke(-0.24f, -0.07f, -0.22f,  0.07f);
        stroke(-0.24f,  0.05f, -0.15f,  0.07f);
        stroke(-0.24f, -0.01f, -0.16f,  0.01f);
        stroke(-0.24f, -0.07f, -0.15f, -0.05f);
        // X (u: -0.10 .. 0.00)
        stroke(-0.10f,  0.03f, -0.07f,  0.07f);
        stroke(-0.03f,  0.03f,  0.00f,  0.07f);
        stroke(-0.07f, -0.03f, -0.03f,  0.03f);
        stroke(-0.10f, -0.07f, -0.07f, -0.03f);
        stroke(-0.03f, -0.07f,  0.00f, -0.03f);
        // I (u: +0.05 .. +0.11)
        stroke(0.05f,  0.05f, 0.11f,  0.07f);
        stroke(0.07f, -0.07f, 0.09f,  0.07f);
        stroke(0.05f, -0.07f, 0.11f, -0.05f);
        // T (u: +0.15 .. +0.25)
        stroke(0.15f,  0.05f, 0.25f,  0.07f);
        stroke(0.19f, -0.07f, 0.21f,  0.07f);
    }

    // Recessed carpeted side hallway + double acoustic exit doors with panic bars + EXIT sign
    void exit_hallway(float side, float floorY, float cz) {
        const Vec3 hallCarpet{0.20f, 0.045f, 0.06f};
        const Vec3 hallWall{0.11f, 0.10f, 0.13f};
        const Vec3 wainscot{0.16f, 0.10f, 0.07f};
        const Vec3 ceiling{0.07f, 0.07f, 0.09f};
        const Vec3 frame{0.14f, 0.09f, 0.06f};
        const Vec3 doorCol{0.19f, 0.08f, 0.07f};
        const Vec3 panicBar{0.68f, 0.70f, 0.74f};
        const Vec3 hallLight{1.0f, 0.80f, 0.50f};

        float wallX = side * 4.90f;
        float outX = side * 8.20f;
        float x0 = std::min(wallX, outX);
        float x1 = std::max(wallX, outX);
        float hw = 0.82f;
        float h = 2.48f;

        // Hallway floor, ceiling, side walls, and far end wall
        box({x0, floorY - 0.05f, cz - hw}, {x1, floorY, cz + hw}, hallCarpet);
        box({x0, floorY + h, cz - hw}, {x1, floorY + h + 0.08f, cz + hw}, ceiling);
        // Hallway side walls + wood wainscoting
        for (float sz : {-hw, hw}) {
            float z0 = sz < 0 ? cz + sz - 0.08f : cz + sz;
            float z1 = sz < 0 ? cz + sz : cz + sz + 0.08f;
            box({x0, floorY, z0}, {x1, floorY + 0.95f, z1}, wainscot);
            box({x0, floorY + 0.95f, z0}, {x1, floorY + h, z1}, hallWall);
        }
        // Far hallway back wall
        float fx0 = side < 0 ? outX - 0.08f : outX;
        float fx1 = side < 0 ? outX : outX + 0.08f;
        box({fx0, floorY, cz - hw}, {fx1, floorY + h, cz + hw}, hallWall);

        // Warm recessed hallway ceiling light fixture
        float lx = side * 6.35f;
        box({lx - 0.24f, floorY + h - 0.03f, cz - 0.24f},
            {lx + 0.24f, floorY + h + 0.01f, cz + 0.24f}, hallLight, 1.3f);

        // Door frame at auditorium entrance
        float dx0 = side < 0 ? wallX - 0.14f : wallX;
        float dx1 = side < 0 ? wallX : wallX + 0.14f;
        box({dx0, floorY, cz - hw - 0.06f}, {dx1, floorY + h + 0.06f, cz - hw + 0.04f}, frame);
        box({dx0, floorY, cz + hw - 0.04f}, {dx1, floorY + h + 0.06f, cz + hw + 0.06f}, frame);
        box({dx0, floorY + h - 0.04f, cz - hw - 0.06f}, {dx1, floorY + h + 0.08f, cz + hw + 0.06f}, frame);

        // Double acoustic exit doors set halfway down the corridor (so you see the hallway + doors!)
        float doorX = side * 6.85f;
        float d0 = doorX - 0.04f, d1 = doorX + 0.04f;
        // Left & right door leaves
        box({d0, floorY + 0.01f, cz - hw + 0.05f}, {d1, floorY + h - 0.06f, cz - 0.02f}, doorCol);
        box({d0, floorY + 0.01f, cz + 0.02f}, {d1, floorY + h - 0.06f, cz + hw - 0.05f}, doorCol);
        // Brushed-steel horizontal panic push-bars facing the auditorium
        float bx0 = side < 0 ? d1 : d0 - 0.05f;
        float bx1 = side < 0 ? d1 + 0.05f : d0;
        box({bx0, floorY + 0.96f, cz - hw + 0.14f}, {bx1, floorY + 1.03f, cz - 0.10f}, panicBar);
        box({bx0, floorY + 0.96f, cz + 0.10f}, {bx1, floorY + 1.03f, cz + hw - 0.14f}, panicBar);
        // Metal kick-plates
        box({bx0, floorY + 0.02f, cz - hw + 0.08f}, {bx1, floorY + 0.24f, cz - 0.04f}, panicBar * 0.65f);
        box({bx0, floorY + 0.02f, cz + 0.04f}, {bx1, floorY + 0.24f, cz + hw - 0.08f}, panicBar * 0.65f);

        // Glowing EXIT sign right above the auditorium doorway
        exit_sign(side, floorY + h + 0.20f, cz);
    }

    // Art-deco warm wall sconce
    void wall_sconce(float side, float y, float z) {
        const Vec3 brass{0.62f, 0.48f, 0.24f};
        const Vec3 glass{1.0f, 0.78f, 0.42f};
        float wallX = side * 4.86f;
        float x0 = side < 0 ? wallX : wallX - 0.14f;
        float x1 = side < 0 ? wallX + 0.14f : wallX;
        box({x0, y - 0.26f, z - 0.08f}, {x1, y - 0.18f, z + 0.08f}, brass);
        box({x0, y + 0.18f, z - 0.08f}, {x1, y + 0.26f, z + 0.08f}, brass);
        box({x0 + 0.01f, y - 0.18f, z - 0.065f}, {x1 - 0.01f, y + 0.18f, z + 0.065f}, glass, 1.4f);
    }
};

static void build_luxury_cinema(MeshBuilder &m) {
    const Vec3 carpet{0.24f, 0.038f, 0.058f};
    const Vec3 aisleCarpet{0.17f, 0.03f, 0.048f};
    const Vec3 walnut{0.14f, 0.085f, 0.055f};
    const Vec3 wallDark{0.085f, 0.09f, 0.115f};
    const Vec3 wallPanel{0.11f, 0.095f, 0.125f};
    const Vec3 ceilingCol{0.055f, 0.055f, 0.07f};
    const Vec3 beamCol{0.09f, 0.075f, 0.065f};
    const Vec3 curtainRed{0.46f, 0.038f, 0.06f};
    const Vec3 curtainDark{0.32f, 0.024f, 0.042f};
    const Vec3 screenBezel{0.025f, 0.025f, 0.03f};
    const Vec3 screenMatte{0.07f, 0.075f, 0.085f};
    const Vec3 amberLed{1.0f, 0.66f, 0.22f};

    // 1. Tiered stadium floors (Room spans X: -4.9..+4.9, Z: -5.6..+4.6, Y: 0..4.9)
    // Front flat floor (Z: -5.6 .. -1.2, Y = 0.0)
    m.box({-4.95f, -0.10f, -5.65f}, {4.95f, 0.0f, -1.15f}, carpet);
    // Middle VIP tier (Z: -1.15 .. +1.25, Y = 0.24)
    m.box({-4.95f, -0.10f, -1.15f}, {4.95f, 0.24f, 1.25f}, carpet);
    m.box({-4.95f, 0.0f, -1.18f}, {4.95f, 0.24f, -1.14f}, walnut);
    // Rear stadium tier (Z: +1.25 .. +4.65, Y = 0.52)
    m.box({-4.95f, -0.10f, 1.25f}, {4.95f, 0.52f, 4.65f}, carpet);
    m.box({-4.95f, 0.24f, 1.22f}, {4.95f, 0.52f, 1.26f}, walnut);

    // Side walkway carpets & glowing amber LED aisle step strips
    for (float sx : {-4.15f, 4.15f}) {
        m.box({sx - 0.55f, 0.002f, -4.6f}, {sx + 0.55f, 0.01f, -1.15f}, aisleCarpet);
        m.box({sx - 0.55f, 0.242f, -1.15f}, {sx + 0.55f, 0.25f, 1.25f}, aisleCarpet);
        m.box({sx - 0.55f, 0.522f, 1.25f}, {sx + 0.55f, 0.53f, 4.4f}, aisleCarpet);
        float ledX = sx < 0 ? sx + 0.52f : sx - 0.55f;
        m.box({ledX, 0.008f, -4.5f}, {ledX + 0.03f, 0.022f, -1.16f}, amberLed, 1.2f);
        m.box({ledX, 0.248f, -1.14f}, {ledX + 0.03f, 0.262f, 1.24f}, amberLed, 1.2f);
        m.box({ledX, 0.528f, 1.26f}, {ledX + 0.03f, 0.542f, 4.3f}, amberLed, 1.2f);
        // Step nose LEDs
        m.box({sx - 0.52f, 0.225f, -1.185f}, {sx + 0.52f, 0.245f, -1.16f}, amberLed, 1.3f);
        m.box({sx - 0.52f, 0.505f, 1.215f}, {sx + 0.52f, 0.525f, 1.24f}, amberLed, 1.3f);
    }

    // 2. Proscenium stage & giant cinema screen (Z = -5.45, center Y = 2.30, 6.0m x 3.375m)
    m.box({-4.90f, 0.0f, -5.60f}, {4.90f, 0.34f, -4.55f}, walnut);
    m.box({-4.88f, 0.34f, -5.58f}, {4.88f, 0.38f, -4.58f}, carpet);
    // Subtle warm stage footlight strip
    m.box({-3.20f, 0.37f, -4.64f}, {3.20f, 0.395f, -4.60f}, amberLed, 0.9f);

    // Front wall behind screen
    m.box({-4.95f, 0.0f, -5.70f}, {4.95f, 4.95f, -5.58f}, wallDark);
    // Giant matte-black screen bezel + matte screen backing (screen center: 0, 2.30, -5.45)
    m.box({-3.20f, 0.52f, -5.56f}, {3.20f, 4.08f, -5.46f}, screenBezel);
    m.box({-3.02f, 0.62f, -5.465f}, {3.02f, 3.98f, -5.455f}, screenMatte);

    // Pleated crimson velvet curtains flanking the screen
    for (float side : {-1.0f, 1.0f}) {
        for (int i = 0; i < 8; ++i) {
            float x = side * (3.24f + i * 0.21f);
            float depth = (i % 2 == 0) ? 0.14f : 0.06f;
            m.box({x - 0.105f, 0.38f, -5.54f}, {x + 0.105f, 4.65f, -5.54f + depth},
                  (i % 2 == 0) ? curtainRed : curtainDark);
        }
    }
    // Top velvet valance drape above screen
    m.box({-4.90f, 4.25f, -5.56f}, {4.90f, 4.88f, -5.36f}, curtainRed);

    // 3. Luxury Red Velvet Couches (3 stadium rows!)
    // Row 1 (front VIP row, Z = -2.45, floor Y = 0.0)
    m.luxury_couch(-2.20f, 0.0f, -2.45f, 1.75f);
    m.luxury_couch( 0.00f, 0.0f, -2.45f, 1.95f);
    m.luxury_couch( 2.20f, 0.0f, -2.45f, 1.75f);

    // Row 2 (your VIP center row, Z = 0.0, floor Y = 0.24)
    m.luxury_couch(-2.35f, 0.24f, 0.05f, 1.80f);
    m.luxury_couch( 0.00f, 0.24f, 0.15f, 2.00f); // center luxury couch you sit on
    m.luxury_couch( 2.35f, 0.24f, 0.05f, 1.80f);

    // Row 3 (rear stadium row, Z = +2.45, floor Y = 0.52)
    m.luxury_couch(-2.35f, 0.52f, 2.45f, 1.80f);
    m.luxury_couch( 0.00f, 0.52f, 2.45f, 2.00f);
    m.luxury_couch( 2.35f, 0.52f, 2.45f, 1.80f);

    // 4. Front tower speakers & 6 side-wall surround speakers
    m.front_speaker(-3.80f, 0.36f, -4.92f);
    m.front_speaker( 3.80f, 0.36f, -4.92f);
    for (float side : {-1.0f, 1.0f}) {
        m.wall_speaker(side, 2.35f, -2.45f);
        m.wall_speaker(side, 2.50f,  0.00f);
        m.wall_speaker(side, 2.68f,  2.10f);
    }

    // 5. Side walls with cutouts for the 4 recessed exit hallways (Z = -3.75 and Z = +3.25)
    // Wall spans Z: -5.6 .. +4.6, split into segments around doorway openings [-4.57..-2.93] and [2.43..4.07]
    for (float side : {-1.0f, 1.0f}) {
        float x0 = side < 0 ? -5.05f : 4.90f;
        float x1 = side < 0 ? -4.90f : 5.05f;
        // Solid wall segments
        m.box({x0, 0.0f, -5.65f}, {x1, 4.95f, -4.57f}, wallDark);
        m.box({x0, 0.0f, -2.93f}, {x1, 4.95f,  2.43f}, wallDark);
        m.box({x0, 0.0f,  4.07f}, {x1, 4.95f,  4.65f}, wallDark);
        // Header wall above the two exit doorways
        m.box({x0, 2.48f, -4.57f}, {x1, 4.95f, -2.93f}, wallDark);
        m.box({x0, 3.00f,  2.43f}, {x1, 4.95f,  4.07f}, wallDark);

        // Acoustic fabric panels & walnut pilasters along the main side wall
        float px0 = side < 0 ? -4.90f : 4.82f;
        float px1 = side < 0 ? -4.82f : 4.90f;
        for (float pz : {-2.6f, -1.3f, 0.0f, 1.3f, 2.3f}) {
            m.box({px0, 0.0f, pz - 0.11f}, {px1, 4.85f, pz + 0.11f}, walnut);
        }
        // Raised acoustic wall panels between pilasters
        float ax0 = side < 0 ? -4.90f : 4.85f;
        float ax1 = side < 0 ? -4.85f : 4.90f;
        for (float az : {-1.95f, -0.65f, 0.65f, 1.80f}) {
            m.box({ax0, 0.90f, az - 0.48f}, {ax1, 4.10f, az + 0.48f}, wallPanel);
        }
        // Warm golden art-deco wall sconces
        m.wall_sconce(side, 2.55f, -1.30f);
        m.wall_sconce(side, 2.65f,  1.30f);

        // Recessed exit hallways, double panic-bar doors & glowing EXIT signs
        m.exit_hallway(side, 0.0f,  -3.75f);
        m.exit_hallway(side, 0.52f,  3.25f);
    }

    // 6. Rear wall + raised projection booth window
    m.box({-4.95f, 0.0f, 4.60f}, {4.95f, 4.95f, 4.75f}, wallDark);
    m.box({-1.60f, 3.10f, 4.52f}, {1.60f, 4.05f, 4.62f}, walnut);
    m.box({-1.45f, 3.22f, 4.50f}, {1.45f, 3.92f, 4.56f}, {0.03f, 0.04f, 0.06f});
    // Subtle projector beam lens glow
    m.box({-0.14f, 3.46f, 4.48f}, {0.14f, 3.68f, 4.51f}, {0.65f, 0.80f, 1.0f}, 1.6f);

    // 7. Coffered dark acoustic ceiling with cross-beams & dim downlights
    m.box({-5.05f, 4.88f, -5.70f}, {5.05f, 5.05f, 4.75f}, ceilingCol);
    for (float bz : {-4.2f, -2.1f, 0.0f, 2.1f, 4.0f}) {
        m.box({-4.95f, 4.62f, bz - 0.14f}, {4.95f, 4.88f, bz + 0.14f}, beamCol);
    }
    for (float bx : {-3.0f, 0.0f, 3.0f}) {
        for (float bz : {-3.15f, -1.05f, 1.05f, 3.05f}) {
            m.box({bx - 0.09f, 4.84f, bz - 0.09f}, {bx + 0.09f, 4.89f, bz + 0.09f},
                  {0.95f, 0.78f, 0.50f}, 0.85f);
        }
    }
}

// ---- Vulkan helpers ----
static std::vector<char> read_spv(const char *path) {
    std::ifstream f(path, std::ios::ate | std::ios::binary);
    if (!f) return {};
    size_t sz = (size_t)f.tellg();
    std::vector<char> buf(sz);
    f.seekg(0);
    f.read(buf.data(), (std::streamsize)sz);
    return buf;
}

static uint32_t find_mem(VkPhysicalDevice gpu, uint32_t bits, VkMemoryPropertyFlags props) {
    VkPhysicalDeviceMemoryProperties mp{};
    vkGetPhysicalDeviceMemoryProperties(gpu, &mp);
    for (uint32_t i = 0; i < mp.memoryTypeCount; ++i)
        if ((bits & (1u << i)) && (mp.memoryTypes[i].propertyFlags & props) == props) return i;
    return 0;
}

static std::vector<std::string> split_exts(const std::string &s) {
    std::vector<std::string> out;
    std::istringstream iss(s);
    std::string tok;
    while (iss >> tok) out.push_back(tok);
    return out;
}

// Compute cinema-to-world transform anchored at the HMD's current position and horizontal yaw,
// placing the user comfortably in the center VIP luxury couch facing the front screen.
static void compute_anchor(const HmdMatrix34_t &hmd, Mat4 &cinemaToWorld, Mat4 &worldToCinema) {
    // HMD +Z points behind the user; align cinema +Z with HMD's horizontal +Z
    float fx = hmd.m[0][2], fz = hmd.m[2][2];
    float len = std::sqrt(fx * fx + fz * fz);
    if (len < 0.001f) {
        fx = 0.0f;
        fz = 1.0f;
    } else {
        fx /= len;
        fz /= len;
    }
    // Place VIP seat eye height (y = 1.32 in cinema space) at the user's current HMD height
    float seatEyeY = 1.32f;
    float ox = hmd.m[0][3];
    float oy = hmd.m[1][3] - seatEyeY;
    float oz = hmd.m[2][3];

    // Cinema local axes in world space: X = (fz, 0, -fx), Y = (0, 1, 0), Z = (fx, 0, fz)
    HmdMatrix34_t cw = {{{fz, 0, fx, ox}, {0, 1, 0, oy}, {-fx, 0, fz, oz}}};
    cinemaToWorld = from_ovr34(cw);
    worldToCinema = invert_rigid(cinemaToWorld);

    // Publish exact world pose of the front movie screen (local center: 0, 2.30, -5.40)
    float sx = ox + fx * (-5.40f);
    float sy = oy + 2.30f;
    float sz = oz + fz * (-5.40f);
    char tmp[96];
    snprintf(tmp, sizeof(tmp), "/tmp/q1-cinema-screen.pose.%d", (int)getpid());
    if (FILE *f = fopen(tmp, "w")) {
        fprintf(f, "%.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f %.6f 6.00 0.16\n",
                fz, 0.0f, fx, sx, 0.0f, 1.0f, 0.0f, sy, -fx, 0.0f, fz, sz);
        fclose(f);
        rename(tmp, "/tmp/q1-cinema-screen.pose");
    }
}

struct EyeTarget {
    VkImage colorImg{}, depthImg{};
    VkDeviceMemory colorMem{}, depthMem{};
    VkImageView colorView{}, depthView{};
    VkFramebuffer fb{};
};

int main() {
    std::signal(SIGTERM, on_sigterm);
    std::signal(SIGINT, on_sigterm);
    std::signal(SIGUSR1, on_sigusr1);

    EVRInitError vrErr = VRInitError_None;
    IVRSystem *vrSys = VR_Init(&vrErr, VRApplication_Scene);
    if (!vrSys || vrErr != VRInitError_None || !VRCompositor()) {
        fprintf(stderr, "q1-cinema: VR_Init failed (%d)\n", (int)vrErr);
        return 1;
    }

    // Required Vulkan instance extensions
    uint32_t instLen = VRCompositor()->GetVulkanInstanceExtensionsRequired(nullptr, 0);
    std::string instStr(instLen, '\0');
    VRCompositor()->GetVulkanInstanceExtensionsRequired(instStr.data(), instLen);
    auto instExtVec = split_exts(instStr);
    std::vector<const char *> instExts;
    for (auto &e : instExtVec) instExts.push_back(e.c_str());

    VkApplicationInfo appInfo{VK_STRUCTURE_TYPE_APPLICATION_INFO};
    appInfo.pApplicationName = "q1-cinema";
    appInfo.apiVersion = VK_API_VERSION_1_1;

    VkInstanceCreateInfo instCI{VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO};
    instCI.pApplicationInfo = &appInfo;
    instCI.enabledExtensionCount = (uint32_t)instExts.size();
    instCI.ppEnabledExtensionNames = instExts.data();

    if (!load_vk_global()) {
        fprintf(stderr, "q1-cinema: failed to load libvulkan.so.1\n");
        VR_Shutdown();
        return 1;
    }

    VkInstance instance{};
    if (vkCreateInstance(&instCI, nullptr, &instance) != VK_SUCCESS ||
        !load_vk_instance(instance)) {
        fprintf(stderr, "q1-cinema: vkCreateInstance failed\n");
        VR_Shutdown();
        return 1;
    }

    uint64_t gpuHandle = 0;
    vrSys->GetOutputDevice(&gpuHandle, TextureType_Vulkan, instance);
    VkPhysicalDevice gpu = (VkPhysicalDevice)gpuHandle;
    if (!gpu) {
        uint32_t n = 1;
        vkEnumeratePhysicalDevices(instance, &n, &gpu);
    }

    uint32_t qCount = 0;
    vkGetPhysicalDeviceQueueFamilyProperties(gpu, &qCount, nullptr);
    std::vector<VkQueueFamilyProperties> qProps(qCount);
    vkGetPhysicalDeviceQueueFamilyProperties(gpu, &qCount, qProps.data());
    uint32_t qFamily = 0;
    for (uint32_t i = 0; i < qCount; ++i) {
        if (qProps[i].queueFlags & VK_QUEUE_GRAPHICS_BIT) {
            qFamily = i;
            break;
        }
    }

    uint32_t devLen = VRCompositor()->GetVulkanDeviceExtensionsRequired(gpu, nullptr, 0);
    std::string devStr(devLen, '\0');
    VRCompositor()->GetVulkanDeviceExtensionsRequired(gpu, devStr.data(), devLen);
    auto devExtVec = split_exts(devStr);
    std::vector<const char *> devExts;
    for (auto &e : devExtVec) devExts.push_back(e.c_str());

    float qPrio = 1.0f;
    VkDeviceQueueCreateInfo qCI{VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO};
    qCI.queueFamilyIndex = qFamily;
    qCI.queueCount = 1;
    qCI.pQueuePriorities = &qPrio;

    VkDeviceCreateInfo devCI{VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO};
    devCI.queueCreateInfoCount = 1;
    devCI.pQueueCreateInfos = &qCI;
    devCI.enabledExtensionCount = (uint32_t)devExts.size();
    devCI.ppEnabledExtensionNames = devExts.data();

    VkDevice device{};
    if (vkCreateDevice(gpu, &devCI, nullptr, &device) != VK_SUCCESS ||
        !load_vk_device(device)) {
        fprintf(stderr, "q1-cinema: vkCreateDevice failed\n");
        vkDestroyInstance(instance, nullptr);
        VR_Shutdown();
        return 1;
    }
    VkQueue queue{};
    vkGetDeviceQueue(device, qFamily, 0, &queue);

    // Eye render target size (1024x1024: sharp on Quest 1 OLED and <1.2 ms GPU)
    const uint32_t eyeW = 1024, eyeH = 1024;
    const VkFormat colorFmt = VK_FORMAT_R8G8B8A8_SRGB;
    const VkFormat depthFmt = VK_FORMAT_D32_SFLOAT;

    // Render pass
    VkAttachmentDescription atts[2]{};
    atts[0].format = colorFmt;
    atts[0].samples = VK_SAMPLE_COUNT_1_BIT;
    atts[0].loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR;
    atts[0].storeOp = VK_ATTACHMENT_STORE_OP_STORE;
    atts[0].initialLayout = VK_IMAGE_LAYOUT_UNDEFINED;
    atts[0].finalLayout = VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL;

    atts[1].format = depthFmt;
    atts[1].samples = VK_SAMPLE_COUNT_1_BIT;
    atts[1].loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR;
    atts[1].storeOp = VK_ATTACHMENT_STORE_OP_DONT_CARE;
    atts[1].initialLayout = VK_IMAGE_LAYOUT_UNDEFINED;
    atts[1].finalLayout = VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL;

    VkAttachmentReference colorRef{0, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL};
    VkAttachmentReference depthRef{1, VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL};
    VkSubpassDescription sub{};
    sub.pipelineBindPoint = VK_PIPELINE_BIND_POINT_GRAPHICS;
    sub.colorAttachmentCount = 1;
    sub.pColorAttachments = &colorRef;
    sub.pDepthStencilAttachment = &depthRef;

    VkRenderPassCreateInfo rpCI{VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO};
    rpCI.attachmentCount = 2;
    rpCI.pAttachments = atts;
    rpCI.subpassCount = 1;
    rpCI.pSubpasses = &sub;
    VkRenderPass renderPass{};
    vkCreateRenderPass(device, &rpCI, nullptr, &renderPass);

    // Create left & right eye targets
    EyeTarget eyes[2]{};
    for (int e = 0; e < 2; ++e) {
        VkImageCreateInfo imgCI{VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO};
        imgCI.imageType = VK_IMAGE_TYPE_2D;
        imgCI.format = colorFmt;
        imgCI.extent = {eyeW, eyeH, 1};
        imgCI.mipLevels = 1;
        imgCI.arrayLayers = 1;
        imgCI.samples = VK_SAMPLE_COUNT_1_BIT;
        imgCI.tiling = VK_IMAGE_TILING_OPTIMAL;
        imgCI.usage = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT |
                      VK_IMAGE_USAGE_SAMPLED_BIT;
        vkCreateImage(device, &imgCI, nullptr, &eyes[e].colorImg);
        VkMemoryRequirements mr{};
        vkGetImageMemoryRequirements(device, eyes[e].colorImg, &mr);
        VkMemoryAllocateInfo mai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO};
        mai.allocationSize = mr.size;
        mai.memoryTypeIndex = find_mem(gpu, mr.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT);
        vkAllocateMemory(device, &mai, nullptr, &eyes[e].colorMem);
        vkBindImageMemory(device, eyes[e].colorImg, eyes[e].colorMem, 0);

        VkImageViewCreateInfo ivCI{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO};
        ivCI.image = eyes[e].colorImg;
        ivCI.viewType = VK_IMAGE_VIEW_TYPE_2D;
        ivCI.format = colorFmt;
        ivCI.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
        vkCreateImageView(device, &ivCI, nullptr, &eyes[e].colorView);

        imgCI.format = depthFmt;
        imgCI.usage = VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT;
        vkCreateImage(device, &imgCI, nullptr, &eyes[e].depthImg);
        vkGetImageMemoryRequirements(device, eyes[e].depthImg, &mr);
        mai.allocationSize = mr.size;
        mai.memoryTypeIndex = find_mem(gpu, mr.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT);
        vkAllocateMemory(device, &mai, nullptr, &eyes[e].depthMem);
        vkBindImageMemory(device, eyes[e].depthImg, eyes[e].depthMem, 0);

        ivCI.image = eyes[e].depthImg;
        ivCI.format = depthFmt;
        ivCI.subresourceRange = {VK_IMAGE_ASPECT_DEPTH_BIT, 0, 1, 0, 1};
        vkCreateImageView(device, &ivCI, nullptr, &eyes[e].depthView);

        VkImageView fbViews[2] = {eyes[e].colorView, eyes[e].depthView};
        VkFramebufferCreateInfo fbCI{VK_STRUCTURE_TYPE_FRAMEBUFFER_CREATE_INFO};
        fbCI.renderPass = renderPass;
        fbCI.attachmentCount = 2;
        fbCI.pAttachments = fbViews;
        fbCI.width = eyeW;
        fbCI.height = eyeH;
        fbCI.layers = 1;
        vkCreateFramebuffer(device, &fbCI, nullptr, &eyes[e].fb);
    }

    // Load SPIR-V shaders
    auto vertCode = read_spv("/usr/local/share/q1-cinema/cinema.vert.spv");
    auto fragCode = read_spv("/usr/local/share/q1-cinema/cinema.frag.spv");
    if (vertCode.empty() || fragCode.empty()) {
        fprintf(stderr, "q1-cinema: missing SPIR-V shaders in /usr/local/share/q1-cinema/\n");
        VR_Shutdown();
        return 1;
    }
    auto makeShader = [&](const std::vector<char> &code) {
        VkShaderModuleCreateInfo ci{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO};
        ci.codeSize = code.size();
        ci.pCode = reinterpret_cast<const uint32_t *>(code.data());
        VkShaderModule mod{};
        vkCreateShaderModule(device, &ci, nullptr, &mod);
        return mod;
    };
    VkShaderModule vertMod = makeShader(vertCode);
    VkShaderModule fragMod = makeShader(fragCode);

    // Graphics pipeline
    VkPushConstantRange pcr{};
    pcr.stageFlags = VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT;
    pcr.offset = 0;
    pcr.size = sizeof(PushConstants);

    VkPipelineLayoutCreateInfo plCI{VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO};
    plCI.pushConstantRangeCount = 1;
    plCI.pPushConstantRanges = &pcr;
    VkPipelineLayout pipeLayout{};
    vkCreatePipelineLayout(device, &plCI, nullptr, &pipeLayout);

    VkPipelineShaderStageCreateInfo stages[2]{};
    stages[0].sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO;
    stages[0].stage = VK_SHADER_STAGE_VERTEX_BIT;
    stages[0].module = vertMod;
    stages[0].pName = "main";
    stages[1].sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO;
    stages[1].stage = VK_SHADER_STAGE_FRAGMENT_BIT;
    stages[1].module = fragMod;
    stages[1].pName = "main";

    VkVertexInputBindingDescription vbind{0, sizeof(Vertex), VK_VERTEX_INPUT_RATE_VERTEX};
    VkVertexInputAttributeDescription vattrs[4] = {
        {0, 0, VK_FORMAT_R32G32B32_SFLOAT, 0},
        {1, 0, VK_FORMAT_R32G32B32_SFLOAT, 12},
        {2, 0, VK_FORMAT_R32G32B32_SFLOAT, 24},
        {3, 0, VK_FORMAT_R32_SFLOAT, 36},
    };
    VkPipelineVertexInputStateCreateInfo vi{VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO};
    vi.vertexBindingDescriptionCount = 1;
    vi.pVertexBindingDescriptions = &vbind;
    vi.vertexAttributeDescriptionCount = 4;
    vi.pVertexAttributeDescriptions = vattrs;

    VkPipelineInputAssemblyStateCreateInfo ia{VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO};
    ia.topology = VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST;

    VkViewport vp{0, 0, (float)eyeW, (float)eyeH, 0.0f, 1.0f};
    VkRect2D sc{{0, 0}, {eyeW, eyeH}};
    VkPipelineViewportStateCreateInfo vps{VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO};
    vps.viewportCount = 1;
    vps.pViewports = &vp;
    vps.scissorCount = 1;
    vps.pScissors = &sc;

    VkPipelineRasterizationStateCreateInfo rs{VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO};
    rs.polygonMode = VK_POLYGON_MODE_FILL;
    rs.cullMode = VK_CULL_MODE_BACK_BIT;
    rs.frontFace = VK_FRONT_FACE_COUNTER_CLOCKWISE;
    rs.lineWidth = 1.0f;

    VkPipelineMultisampleStateCreateInfo ms{VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO};
    ms.rasterizationSamples = VK_SAMPLE_COUNT_1_BIT;

    VkPipelineDepthStencilStateCreateInfo ds{VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO};
    ds.depthTestEnable = VK_TRUE;
    ds.depthWriteEnable = VK_TRUE;
    ds.depthCompareOp = VK_COMPARE_OP_LESS;

    VkPipelineColorBlendAttachmentState cba{};
    cba.colorWriteMask = 0xF;
    VkPipelineColorBlendStateCreateInfo cb{VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO};
    cb.attachmentCount = 1;
    cb.pAttachments = &cba;

    VkGraphicsPipelineCreateInfo gpCI{VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO};
    gpCI.stageCount = 2;
    gpCI.pStages = stages;
    gpCI.pVertexInputState = &vi;
    gpCI.pInputAssemblyState = &ia;
    gpCI.pViewportState = &vps;
    gpCI.pRasterizationState = &rs;
    gpCI.pMultisampleState = &ms;
    gpCI.pDepthStencilState = &ds;
    gpCI.pColorBlendState = &cb;
    gpCI.layout = pipeLayout;
    gpCI.renderPass = renderPass;
    VkPipeline pipeline{};
    vkCreateGraphicsPipelines(device, VK_NULL_HANDLE, 1, &gpCI, nullptr, &pipeline);

    // Build luxury cinema mesh & upload to host-visible buffers
    MeshBuilder mesh;
    build_luxury_cinema(mesh);
    fprintf(stderr, "q1-cinema: luxury cinema built (%zu verts, %zu tris)\n",
            mesh.verts.size(), mesh.indices.size() / 3);

    auto makeBuf = [&](VkDeviceSize sz, VkBufferUsageFlags usage, const void *data,
                       VkBuffer &buf, VkDeviceMemory &mem) {
        VkBufferCreateInfo bci{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO};
        bci.size = sz;
        bci.usage = usage;
        vkCreateBuffer(device, &bci, nullptr, &buf);
        VkMemoryRequirements mr{};
        vkGetBufferMemoryRequirements(device, buf, &mr);
        VkMemoryAllocateInfo mai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO};
        mai.allocationSize = mr.size;
        mai.memoryTypeIndex = find_mem(
            gpu, mr.memoryTypeBits,
            VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT);
        vkAllocateMemory(device, &mai, nullptr, &mem);
        vkBindBufferMemory(device, buf, mem, 0);
        void *mapped = nullptr;
        vkMapMemory(device, mem, 0, sz, 0, &mapped);
        memcpy(mapped, data, sz);
        vkUnmapMemory(device, mem);
    };

    VkBuffer vbuf{}, ibuf{};
    VkDeviceMemory vmem{}, imem{};
    makeBuf(mesh.verts.size() * sizeof(Vertex), VK_BUFFER_USAGE_VERTEX_BUFFER_BIT,
            mesh.verts.data(), vbuf, vmem);
    makeBuf(mesh.indices.size() * sizeof(uint32_t), VK_BUFFER_USAGE_INDEX_BUFFER_BIT,
            mesh.indices.data(), ibuf, imem);

    VkCommandPoolCreateInfo cpCI{VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO};
    cpCI.queueFamilyIndex = qFamily;
    cpCI.flags = VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT;
    VkCommandPool cmdPool{};
    vkCreateCommandPool(device, &cpCI, nullptr, &cmdPool);

    VkCommandBufferAllocateInfo cbAI{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO};
    cbAI.commandPool = cmdPool;
    cbAI.level = VK_COMMAND_BUFFER_LEVEL_PRIMARY;
    cbAI.commandBufferCount = 1;
    VkCommandBuffer cmd{};
    vkAllocateCommandBuffers(device, &cbAI, &cmd);

    VkFenceCreateInfo fCI{VK_STRUCTURE_TYPE_FENCE_CREATE_INFO};
    fCI.flags = VK_FENCE_CREATE_SIGNALED_BIT;
    VkFence fence{};
    vkCreateFence(device, &fCI, nullptr, &fence);

    // Precompute OpenVR eye projection & head-to-eye matrices (flip Y for Vulkan NDC)
    Mat4 proj[2], eyeFromHead[2];
    for (int e = 0; e < 2; ++e) {
        EVREye eye = e == 0 ? Eye_Left : Eye_Right;
        proj[e] = from_ovr44(vrSys->GetProjectionMatrix(eye, 0.08f, 35.0f));
        proj[e].m[5] = -proj[e].m[5]; // Vulkan clip-space Y points down
        eyeFromHead[e] = invert_rigid(from_ovr34(vrSys->GetEyeToHeadTransform(eye)));
    }

    Mat4 cinemaToWorld{}, worldToCinema{};
    bool anchored = false;

    while (!g_quit) {
        VREvent_t ev{};
        while (vrSys->PollNextEvent(&ev, sizeof(ev))) {
            if (ev.eventType == VREvent_Quit) {
                vrSys->AcknowledgeQuit_Exiting();
                g_quit = 1;
            }
        }
        if (g_quit) break;

        TrackedDevicePose_t poses[k_unMaxTrackedDeviceCount]{};
        VRCompositor()->WaitGetPoses(poses, k_unMaxTrackedDeviceCount, nullptr, 0);
        if (!poses[k_unTrackedDeviceIndex_Hmd].bPoseIsValid) continue;

        auto hmd = poses[k_unTrackedDeviceIndex_Hmd].mDeviceToAbsoluteTracking;
        if (!anchored || g_recenter) {
            compute_anchor(hmd, cinemaToWorld, worldToCinema);
            anchored = true;
            g_recenter = 0;
        }

        Mat4 headToWorld = from_ovr34(hmd);
        Mat4 headToCinema = mul(worldToCinema, headToWorld);
        Mat4 cinemaToHead = invert_rigid(headToCinema);

        vkWaitForFences(device, 1, &fence, VK_TRUE, UINT64_MAX);
        vkResetFences(device, 1, &fence);
        vkResetCommandBuffer(cmd, 0);

        VkCommandBufferBeginInfo bi{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
        vkBeginCommandBuffer(cmd, &bi);

        VkClearValue clears[2]{};
        clears[0].color = {{0.01f, 0.01f, 0.015f, 1.0f}};
        clears[1].depthStencil = {1.0f, 0};

        for (int e = 0; e < 2; ++e) {
            Mat4 view = mul(eyeFromHead[e], cinemaToHead);
            Mat4 mvp = mul(proj[e], view);
            PushConstants pc{};
            memcpy(pc.mvp, mvp.m, sizeof(pc.mvp));
            pc.eye[0] = headToCinema.m[12];
            pc.eye[1] = headToCinema.m[13];
            pc.eye[2] = headToCinema.m[14];
            pc.eye[3] = 1.0f;

            VkRenderPassBeginInfo rbi{VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO};
            rbi.renderPass = renderPass;
            rbi.framebuffer = eyes[e].fb;
            rbi.renderArea = {{0, 0}, {eyeW, eyeH}};
            rbi.clearValueCount = 2;
            rbi.pClearValues = clears;

            vkCmdBeginRenderPass(cmd, &rbi, VK_SUBPASS_CONTENTS_INLINE);
            vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, pipeline);
            VkDeviceSize off = 0;
            vkCmdBindVertexBuffers(cmd, 0, 1, &vbuf, &off);
            vkCmdBindIndexBuffer(cmd, ibuf, 0, VK_INDEX_TYPE_UINT32);
            vkCmdPushConstants(cmd, pipeLayout,
                               VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT,
                               0, sizeof(pc), &pc);
            vkCmdDrawIndexed(cmd, (uint32_t)mesh.indices.size(), 1, 0, 0, 0);
            vkCmdEndRenderPass(cmd);
        }

        vkEndCommandBuffer(cmd);
        VkSubmitInfo si{VK_STRUCTURE_TYPE_SUBMIT_INFO};
        si.commandBufferCount = 1;
        si.pCommandBuffers = &cmd;
        vkQueueSubmit(queue, 1, &si, fence);
        vkWaitForFences(device, 1, &fence, VK_TRUE, UINT64_MAX);

        for (int e = 0; e < 2; ++e) {
            VRVulkanTextureData_t vkTex{};
            vkTex.m_nImage = (uint64_t)eyes[e].colorImg;
            vkTex.m_pDevice = device;
            vkTex.m_pPhysicalDevice = gpu;
            vkTex.m_pInstance = instance;
            vkTex.m_pQueue = queue;
            vkTex.m_nQueueFamilyIndex = qFamily;
            vkTex.m_nWidth = eyeW;
            vkTex.m_nHeight = eyeH;
            vkTex.m_nFormat = (uint32_t)colorFmt;
            vkTex.m_nSampleCount = 1;
            Texture_t tex{&vkTex, TextureType_Vulkan, ColorSpace_Auto};
            VRCompositor()->Submit(e == 0 ? Eye_Left : Eye_Right, &tex);
        }
    }

    unlink("/tmp/q1-cinema-screen.pose");
    vkDeviceWaitIdle(device);
    VR_Shutdown();
    return 0;
}
