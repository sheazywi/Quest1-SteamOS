#include <cassert>
#include "overlay_frame.h"

int main()
{
	constexpr int stride = 672, size = 480 * stride;
	struct Fixture {
		q1cam_ring_header header;
		uint8_t pixels[2 * size];
	};
	static Fixture fixture = {};
	auto &h = fixture.header;
	h.header_size = sizeof(h);
	h.slot_count = 1;
	h.slot_bytes = sizeof(fixture.pixels);
	auto &s = h.slot[0];
	s.ncams = 2;
	s.frame_type = Q1CAM_FRAME_HEADSET;
	uint8_t lut[256];
	for (int i = 0; i < 256; i++)
		lut[i] = 255 - i;
	for (unsigned e = 0; e < 2; e++) {
		s.cam[e] = {1, 2 * e, 640, 480, stride, e * size, 0, 0};
		for (int i = 0; i < size; i++)
			fixture.pixels[e * size + i] = (i * 13 + e * 7) & 255;
	}
	OverlayFrame f;
	assert(f.pixels.capacity() == 0);
	for (bool raw : {true, false}) {
		assert(f.render(h, sizeof(fixture), 1, lut, raw));
		assert(f.pixels.size() == 960 * 640 * 4 + (raw ? 0 : 18));
		if (!raw)
			assert(f.pixels[2] == 2 && f.pixels[16] == 32 && f.pixels[17] == 8);
		for (int y = 0; y < 640; y++)
			for (int x = 0; x < 960; x++) {
				uint8_t v = lut[fixture.pixels[(x / 480) * size + (x % 480) * stride + 639 - y]];
				int at = (raw ? 0 : 18) + ((raw ? y : 639 - y) * 960 + x) * 4;
				for (int i = 0; i < 4; i++)
					assert(f.pixels[at + i] == (i == 3 ? 255 : v));
			}
	}
	s.seq = 1;
	assert(!f.render(h, sizeof(fixture), 1, lut, false));
	s.seq = 2;
	assert(!f.render(h, sizeof(fixture) - 1, 1, lut, false));
	s.cam[1].offset = UINT32_MAX;
	assert(!f.render(h, sizeof(fixture), 1, lut, false));
	s.ncams = 1;
	assert(!f.render(h, sizeof(fixture), 1, lut, false));
}
