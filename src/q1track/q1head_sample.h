// SPDX-License-Identifier: MIT
#pragma once
#include <stdint.h>
#include <string.h>

// 2026-12-11: libossdk can keep returning a valid prediction after the sensor
// sample stops advancing. Match Monado's Q1_META_STALE_MS before room or hand use.
static inline int q1_head_fresh(int64_t now, int64_t sample)
{
	return sample > 0 && sample <= now && now - sample <= 100000000LL;
}

static inline int q1_head_state_valid(const uint8_t *state, int64_t now)
{
	int64_t sample;
	memcpy(&sample, state + 0x60, sizeof(sample));
	return state[0xA0] && state[0] && q1_head_fresh(now, sample);
}
