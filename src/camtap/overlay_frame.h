#pragma once
#include "../steamvr-quest1/quest1_camera_ring.h"
#include <algorithm>
#include <vector>

struct OverlayFrame {
	static constexpr int W = 480, H = 640, OW = 2 * W;
	std::vector<uint8_t> pixels;

	bool render(const q1cam_ring_header &header, size_t mapped, uint32_t count, const uint8_t *lut, bool raw)
	{
		if (!count || !header.slot_count || header.slot_count > Q1CAM_RING_SLOTS ||
		    header.header_size < sizeof(header) || header.header_size > mapped ||
		    header.slot_bytes > (mapped - header.header_size) / header.slot_count)
			return false;
		unsigned index = (count - 1) % header.slot_count;
		auto &slot = header.slot[index];
		uint32_t seq = __atomic_load_n(&slot.seq, __ATOMIC_ACQUIRE);
		if ((seq & 1) || (slot.frame_type && slot.frame_type != Q1CAM_FRAME_HEADSET))
			return false;
		const uint8_t *base = reinterpret_cast<const uint8_t *>(&header) + header.header_size + size_t(index) * header.slot_bytes;
		q1cam_ring_cam eyes[2] = {};
		for (unsigned i = 0; i < slot.ncams && i < Q1CAM_MAX_CAMS; ++i) {
			auto c = slot.cam[i];
			if (c.present && (c.cam_id == 0 || c.cam_id == 2) && c.width == H && c.height == W &&
			    c.stride >= H && uint64_t(c.offset) + uint64_t(W - 1) * c.stride + H <= header.slot_bytes)
				eyes[c.cam_id / 2] = c;
		}
		if (!eyes[0].present || !eyes[1].present)
			return false;
		const int prefix = raw ? 0 : 18;
		if (pixels.size() != prefix + OW * H * 4) {
			pixels.assign(prefix + OW * H * 4, 255);
			if (!raw) {
				std::fill_n(pixels.begin(), 18, 0);
				pixels[2] = 2;
				pixels[12] = OW & 255;
				pixels[13] = OW >> 8;
				pixels[14] = H & 255;
				pixels[15] = H >> 8;
				pixels[16] = 32;
				pixels[17] = 8;
			}
		}
		for (int e = 0; e < 2; e++) {
			const auto &cam = eyes[e];
			for (int y = 0; y < H; y++) {
				const uint8_t *src = base + cam.offset + (raw ? H - 1 - y : y);
				uint8_t *dst = pixels.data() + prefix + (y * OW + e * W) * 4;
				for (int x = 0; x < W; x++) {
					uint8_t v = lut[src[size_t(x) * cam.stride]];
					dst[x * 4] = dst[x * 4 + 1] = dst[x * 4 + 2] = v;
				}
			}
		}
		__atomic_thread_fence(__ATOMIC_ACQUIRE);
		return __atomic_load_n(&slot.seq, __ATOMIC_RELAXED) == seq;
	}
};
