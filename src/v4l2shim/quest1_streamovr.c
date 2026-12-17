// quest1_streamovr: lightweight libopenvr_api.so wrapper placed in /usr/local/lib/quest1-streamclient
// (only in streaming_client's LD_LIBRARY_PATH via quest1_streamclient.c).
//
// Why: libSDL3.so.0 (SDL_openvrvideo) creates streaming_client's "steamlink_openvr" screen via
// FnTable:IVROverlay_026[67] (CreateDashboardOverlay). With SteamVR's vrdashboard stopped to save
// ~665 MB RAM, dashboard overlays are never displayed and cannot be placed in world space; stale
// keys also cause VROverlayError_KeyInUse (17) on reconnect.
//
// This wrapper forwards all OpenVR entry points to Valve's real libopenvr_api.so and intercepts
// FnTable:IVROverlay_026 so CreateDashboardOverlay creates a normal world overlay (CreateOverlay),
// resolves KeyInUse (17) automatically, and publishes the active overlay key to
// /tmp/q1-stream-overlay-key for q1-panel and q1-cinema.
//
// It also makes the Touch controllers the game's gamepad (2026-12-14). SDL's OpenVR driver already attaches a virtual
// gamepad fed by SteamVR actions, and streaming_client sends it to the PC; but Valve's action manifest
// (resource/streaming_client/sdloverlay_actions.json) has bindings for the Index and Frame controllers only, so with
// Touch it never moved. FnTable:IVRInput_010 gets our manifest instead (streampad/), and the buttons Touch does not
// have come from holding Menu (quest1_streampad.h). SteamVR gives the actions only while no overlay takes the laser:
// q1-panel turns the stream's laser off in gamepad mode, and the pad rests by itself while the panel is open.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#include "quest1_streampad.h"

#define EXPORT __attribute__((visibility("default")))

#define OVR_ERR_NONE 0
#define OVR_ERR_KEY_IN_USE 17
#define OVR_HANDLE_INVALID 0ULL

// Verified against libSDL3.so.0 (SDL_openvrvideo) disassembly for FnTable:IVROverlay_026:
//   slot  0 (0x000): FindOverlay
//   slot  1 (0x008): CreateOverlay
//   slot  2 (0x010): DestroyOverlay
//   slot 41 (0x148): ShowOverlay
//   slot 67 (0x218): CreateDashboardOverlay
#define SLOT_FIND_OVERLAY 0
#define SLOT_CREATE_OVERLAY 1
#define SLOT_DESTROY_OVERLAY 2
#define SLOT_SHOW_OVERLAY 41
#define SLOT_CREATE_DASHBOARD_OVERLAY 67
#define OVR_TABLE_SLOTS 128

typedef uint64_t VROverlayHandle_t;
typedef int (*find_overlay_fn)(const char *, VROverlayHandle_t *);
typedef int (*create_overlay_fn)(const char *, const char *, VROverlayHandle_t *);
typedef int (*destroy_overlay_fn)(VROverlayHandle_t);
typedef int (*show_overlay_fn)(VROverlayHandle_t);

static void *real_lib;
static pthread_mutex_t init_lock = PTHREAD_MUTEX_INITIALIZER;
static void *patched_table[OVR_TABLE_SLOTS];
static int table_ready;
static unsigned int key_seq;

static find_overlay_fn real_find_overlay;
static create_overlay_fn real_create_overlay;
static destroy_overlay_fn real_destroy_overlay;
static show_overlay_fn real_show_overlay;

static void *get_real_lib(void)
{
	if (real_lib)
		return real_lib;
	pthread_mutex_lock(&init_lock);
	if (!real_lib) {
		const char *paths[] = {
			"/home/steamos/.local/share/Steam/steamrtarm64/libopenvr_api.so",
			"/opt/steamvr/bin/linuxarm64/libopenvr_api.so",
			NULL,
		};
		for (int i = 0; paths[i]; i++) {
			setenv("QUEST1_STREAMOVR_BYPASS", "1", 1);
			real_lib = dlopen(paths[i], RTLD_NOW | RTLD_LOCAL);
			unsetenv("QUEST1_STREAMOVR_BYPASS");
			if (real_lib)
				break;
		}
		if (!real_lib)
			fprintf(stderr, "quest1_streamovr: failed to dlopen real libopenvr_api.so: %s\n",
				dlerror());
	}
	pthread_mutex_unlock(&init_lock);
	return real_lib;
}

static void *(*glibc_dlsym)(void *, const char *);

static void *real_sym(const char *name)
{
	void *lib = get_real_lib();
	if (!lib)
		return NULL;
	if (!glibc_dlsym) {
		glibc_dlsym = (void *(*)(void *, const char *))dlvsym(RTLD_NEXT, "dlsym", "GLIBC_2.34");
		if (!glibc_dlsym)
			glibc_dlsym = (void *(*)(void *, const char *))dlvsym(RTLD_NEXT, "dlsym", "GLIBC_2.17");
		if (!glibc_dlsym)
			glibc_dlsym = dlsym;
	}
	return glibc_dlsym(lib, name);
}

static void write_active_key(const char *key)
{
	char tmp[96];
	snprintf(tmp, sizeof(tmp), "/tmp/q1-stream-overlay-key.%d", (int)getpid());
	FILE *f = fopen(tmp, "w");
	if (!f)
		return;
	fprintf(f, "%s\n", key);
	fclose(f);
	rename(tmp, "/tmp/q1-stream-overlay-key");
}

static int create_unique_overlay(const char *key, const char *friendly, VROverlayHandle_t *out,
				 char *used_key, size_t used_len)
{
	if (!real_create_overlay || !key || !out)
		return 20; // VROverlayError_InvalidParameter
	int err = real_create_overlay(key, friendly, out);
	if (err == OVR_ERR_KEY_IN_USE && real_find_overlay && real_destroy_overlay) {
		VROverlayHandle_t stale = OVR_HANDLE_INVALID;
		if (real_find_overlay(key, &stale) == OVR_ERR_NONE && stale != OVR_HANDLE_INVALID) {
			real_destroy_overlay(stale);
			err = real_create_overlay(key, friendly, out);
		}
	}
	if (err == OVR_ERR_NONE) {
		if (used_key && used_len) {
			snprintf(used_key, used_len, "%s", key);
		}
		return OVR_ERR_NONE;
	}
	if (err == OVR_ERR_KEY_IN_USE) {
		char alt[128];
		unsigned int seq = __atomic_add_fetch(&key_seq, 1, __ATOMIC_RELAXED);
		snprintf(alt, sizeof(alt), "%.90s_%d_%u", key, (int)getpid(), seq);
		err = real_create_overlay(alt, friendly, out);
		if (err == OVR_ERR_NONE && used_key && used_len)
			snprintf(used_key, used_len, "%s", alt);
	}
	return err;
}

static int hook_create_overlay(const char *key, const char *friendly, VROverlayHandle_t *out)
{
	char used[128] = {0};
	int err = create_unique_overlay(key, friendly, out, used, sizeof(used));
	fprintf(stderr, "quest1_streamovr: CreateOverlay(%s) -> '%s' err=%d handle=%llu\n",
		key ? key : "", used, err, (unsigned long long)(out ? *out : 0));
	return err;
}

static int hook_create_dashboard_overlay(const char *key, const char *friendly,
					 VROverlayHandle_t *main_handle,
					 VROverlayHandle_t *thumb_handle)
{
	char used[128] = {0};
	int err = create_unique_overlay(key, friendly, main_handle, used, sizeof(used));
	if (err != OVR_ERR_NONE) {
		fprintf(stderr, "quest1_streamovr: CreateDashboardOverlay(%s) -> CreateOverlay err=%d\n",
			key ? key : "", err);
		return err;
	}
	if (thumb_handle) {
		char tkey[144];
		unsigned int seq = __atomic_add_fetch(&key_seq, 1, __ATOMIC_RELAXED);
		snprintf(tkey, sizeof(tkey), "%.96s_thumb_%d_%u", key ? key : "stream", (int)getpid(), seq);
		VROverlayHandle_t th = OVR_HANDLE_INVALID;
		if (real_create_overlay(tkey, friendly, &th) == OVR_ERR_NONE)
			*thumb_handle = th;
		else
			*thumb_handle = OVR_HANDLE_INVALID;
	}
	write_active_key(used);
	if (real_show_overlay && main_handle && *main_handle != OVR_HANDLE_INVALID)
		real_show_overlay(*main_handle);
	fprintf(stderr, "quest1_streamovr: redirected CreateDashboardOverlay(%s) -> world overlay '%s' handle=%llu\n",
		key ? key : "", used, (unsigned long long)(main_handle ? *main_handle : 0));
	return OVR_ERR_NONE;
}

// --- The gamepad: FnTable:IVRInput_010 ---------------------------------------------------------------
#define PAD_MANIFEST "/usr/local/share/quest1-streampad/actions.json"
// q1-panel's long press of the same button opens the panel: not after the button was held for the D-pad
#define PAD_CHORD_FILE "/tmp/q1-pad-chord"
#define INPUT_TABLE_SLOTS 64
enum { IN_SET_MANIFEST = 0, IN_GET_ACTION = 2, IN_UPDATE = 4, IN_DIGITAL = 5, IN_ANALOG = 6 };

// InputDigitalActionData_t and InputAnalogActionData_t
struct digital_data {
	uint8_t active;
	uint64_t origin;
	uint8_t state, changed;
	float update_time;
};
struct analog_data {
	uint8_t active;
	uint64_t origin;
	float x, y, z, dx, dy, dz, update_time;
};
static void *input_table[INPUT_TABLE_SLOTS];
static int input_ready, pad_ours;
static int (*real_set_manifest)(const char *);
static int (*real_get_action)(const char *, uint64_t *);
static int (*real_update)(void *, uint32_t, uint32_t);
static int (*real_digital)(uint64_t, struct digital_data *, uint32_t, uint64_t);
static int (*real_analog)(uint64_t, struct analog_data *, uint32_t, uint64_t);
static const char *const pad_names[PAD_BUTTONS] = {
	[PAD_A] = "a",	     [PAD_B] = "b",	      [PAD_START] = "start",	 [PAD_BACK] = "back",
	[PAD_GUIDE] = "guide", [PAD_UP] = "dpad_up", [PAD_DOWN] = "dpad_down", [PAD_LEFT] = "dpad_left",
	[PAD_RIGHT] = "dpad_right",
};
static uint64_t pad_handle[PAD_BUTTONS], pad_stick;
static struct pad_state pad;

static int hook_set_manifest(const char *path)
{
	if (access(PAD_MANIFEST, R_OK) == 0) {
		int err = real_set_manifest(PAD_MANIFEST);
		fprintf(stderr, "quest1_streamovr: gamepad of the Touch controllers (error %d)\n", err);
		if (err == 0) {
			pad_ours = 1;
			return 0;
		}
	}
	return real_set_manifest(path);
}

static int hook_get_action(const char *name, uint64_t *out)
{
	static const char in[] = "/actions/virtualgamepad/in/";
	int err = real_get_action(name, out);
	if (err == 0 && name && out && strncmp(name, in, sizeof(in) - 1) == 0) {
		name += sizeof(in) - 1;
		for (int i = 0; i < PAD_BUTTONS; i++)
			if (strcmp(name, pad_names[i]) == 0)
				pad_handle[i] = *out;
		if (strcmp(name, "stick_right") == 0)
			pad_stick = *out;
	}
	return err;
}

static int pad_digital(int button)
{
	struct digital_data d = {0};
	return real_digital(pad_handle[button], &d, sizeof(d), 0) == 0 && d.active && d.state;
}

static int hook_update(void *sets, uint32_t size, uint32_t count)
{
	int err = real_update(sets, size, count);
	if (err || !pad_ours)
		return err;
	struct analog_data s = {0};
	if (real_analog(pad_stick, &s, sizeof(s), 0) || !s.active)
		s.x = s.y = 0;
	struct timespec ts;
	clock_gettime(CLOCK_MONOTONIC, &ts);
	const int was = pad.chord;
	pad_update(&pad, pad_digital(PAD_START), pad_digital(PAD_A), pad_digital(PAD_B), s.x, s.y,
		   ts.tv_sec * 1000LL + ts.tv_nsec / 1000000);
	if (pad.chord && !was) {
		FILE *f = fopen(PAD_CHORD_FILE, "w");
		if (f)
			fclose(f);
	}
	return 0;
}

static int hook_digital(uint64_t action, struct digital_data *d, uint32_t size, uint64_t device)
{
	int err = real_digital(action, d, size, device);
	if (pad_ours && err == 0 && d && size >= sizeof(*d))
		for (int i = 0; i < PAD_BUTTONS; i++)
			if (action == pad_handle[i])
				d->state = pad.out[i];
	return err;
}

static int hook_analog(uint64_t action, struct analog_data *d, uint32_t size, uint64_t device)
{
	int err = real_analog(action, d, size, device);
	if (pad_ours && err == 0 && d && size >= sizeof(*d) && action == pad_stick && pad.stick_off)
		d->x = d->y = 0;
	return err;
}

static void *patch_input(void *iface)
{
	pthread_mutex_lock(&init_lock);
	if (!input_ready) {
		memcpy(input_table, iface, sizeof(input_table));
		real_set_manifest = (int (*)(const char *))input_table[IN_SET_MANIFEST];
		real_get_action = (int (*)(const char *, uint64_t *))input_table[IN_GET_ACTION];
		real_update = (int (*)(void *, uint32_t, uint32_t))input_table[IN_UPDATE];
		real_digital = (int (*)(uint64_t, struct digital_data *, uint32_t, uint64_t))input_table[IN_DIGITAL];
		real_analog = (int (*)(uint64_t, struct analog_data *, uint32_t, uint64_t))input_table[IN_ANALOG];
		input_table[IN_SET_MANIFEST] = (void *)hook_set_manifest;
		input_table[IN_GET_ACTION] = (void *)hook_get_action;
		input_table[IN_UPDATE] = (void *)hook_update;
		input_table[IN_DIGITAL] = (void *)hook_digital;
		input_table[IN_ANALOG] = (void *)hook_analog;
		input_ready = 1;
	}
	pthread_mutex_unlock(&init_lock);
	return input_table;
}

EXPORT uint32_t VR_InitInternal(int *peError, int eType)
{
	typedef uint32_t (*fn_t)(int *, int);
	fn_t fn = (fn_t)real_sym("VR_InitInternal");
	if (!fn) {
		if (peError)
			*peError = 100;
		return 0;
	}
	return fn(peError, eType);
}

EXPORT uint32_t VR_InitInternal2(int *peError, int eType, const char *pStartupInfo)
{
	typedef uint32_t (*fn_t)(int *, int, const char *);
	fn_t fn = (fn_t)real_sym("VR_InitInternal2");
	if (!fn)
		return VR_InitInternal(peError, eType);
	return fn(peError, eType, pStartupInfo);
}

EXPORT void VR_ShutdownInternal(void)
{
	typedef void (*fn_t)(void);
	fn_t fn = (fn_t)real_sym("VR_ShutdownInternal");
	if (fn)
		fn();
}

EXPORT int VR_IsHmdPresent(void)
{
	typedef int (*fn_t)(void);
	fn_t fn = (fn_t)real_sym("VR_IsHmdPresent");
	return fn ? fn() : 0;
}

EXPORT uint32_t VR_GetInitToken(void)
{
	typedef uint32_t (*fn_t)(void);
	fn_t fn = (fn_t)real_sym("VR_GetInitToken");
	return fn ? fn() : 0;
}

EXPORT int VR_IsInterfaceVersionValid(const char *pchInterfaceVersion)
{
	typedef int (*fn_t)(const char *);
	fn_t fn = (fn_t)real_sym("VR_IsInterfaceVersionValid");
	return fn ? fn(pchInterfaceVersion) : 0;
}

EXPORT const char *VR_GetVRInitErrorAsSymbol(int error)
{
	typedef const char *(*fn_t)(int);
	fn_t fn = (fn_t)real_sym("VR_GetVRInitErrorAsSymbol");
	return fn ? fn(error) : "VRInitError_Unknown";
}

EXPORT const char *VR_GetVRInitErrorAsEnglishDescription(int error)
{
	typedef const char *(*fn_t)(int);
	fn_t fn = (fn_t)real_sym("VR_GetVRInitErrorAsEnglishDescription");
	return fn ? fn(error) : "Unknown OpenVR error";
}

EXPORT void *VR_GetGenericInterface(const char *pchInterfaceVersion, int *peError)
{
	typedef void *(*fn_t)(const char *, int *);
	fn_t fn = (fn_t)real_sym("VR_GetGenericInterface");
	if (!fn) {
		if (peError)
			*peError = 105;
		return NULL;
	}
	void *iface = fn(pchInterfaceVersion, peError);
	fprintf(stderr, "quest1_streamovr: VR_GetGenericInterface(%s) -> %p (err=%d)\n",
		pchInterfaceVersion ? pchInterfaceVersion : "(null)", iface, peError ? *peError : 0);
	if (iface && pchInterfaceVersion && strcmp(pchInterfaceVersion, "FnTable:IVROverlay_026") == 0) {
		pthread_mutex_lock(&init_lock);
		if (!table_ready) {
			memcpy(patched_table, iface, sizeof(patched_table));
			real_find_overlay = (find_overlay_fn)patched_table[SLOT_FIND_OVERLAY];
			real_create_overlay = (create_overlay_fn)patched_table[SLOT_CREATE_OVERLAY];
			real_destroy_overlay = (destroy_overlay_fn)patched_table[SLOT_DESTROY_OVERLAY];
			real_show_overlay = (show_overlay_fn)patched_table[SLOT_SHOW_OVERLAY];
			patched_table[SLOT_CREATE_OVERLAY] = (void *)hook_create_overlay;
			patched_table[SLOT_CREATE_DASHBOARD_OVERLAY] = (void *)hook_create_dashboard_overlay;
			table_ready = 1;
		}
		pthread_mutex_unlock(&init_lock);
		return patched_table;
	}
	if (iface && pchInterfaceVersion && strcmp(pchInterfaceVersion, "FnTable:IVRInput_010") == 0)
		return patch_input(iface);
	return iface;
}
