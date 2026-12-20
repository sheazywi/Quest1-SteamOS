#pragma once
#include <stdint.h>
#include <stdio.h>

static inline int q1_valid_period(int64_t ns)
{
	return (ns >= 9400000 && ns <= 9850000) || (ns >= 10800000 && ns <= 11400000) || (ns >= 12000000 && ns <= 16000000);
}

/* The bit clock a device-tree rate implies: 638 426 880 Hz at 72 Hz, scaled by rate / 72. */
static inline unsigned int q1_expected_bitclk(int rate)
{
	return (unsigned int)((uint64_t)638426880 * (unsigned int)rate / 72);
}

/* The rate the bit clock confirms: the device-tree rate when dynamic_bitclk is within 1 % of what that
 * rate implies (the band the 90 Hz rule was verified with: 790-806 MHz around 798 033 600), else 72. */
static inline int q1_clock_rate(int dt_rate, unsigned int bitclk)
{
	if (dt_rate != 72 && dt_rate != 90 && dt_rate != 104)
		return 72;
	unsigned int expected = q1_expected_bitclk(dt_rate);
	return bitclk >= expected - expected / 100 && bitclk <= expected + expected / 100 ? dt_rate : 72;
}

/* The rate the panel actually runs at: the device tree's framerate byte, confirmed by the DSI bit clock.
 * 72 when the tree is missing, malformed, or the clock does not match (warned once). */
static inline int q1_panel_rate(void)
{
	FILE *f = fopen("/proc/device-tree/soc/qcom,mdss_mdp@c900000/qcom,mdss_dsi_sdc_lightman_video/"
	                "qcom,mdss-dsi-panel-framerate", "rb");
	if (!f)
		return 72;
	unsigned char bytes[4];
	int got = fread(bytes, 1, 4, f) == 4 && !bytes[0] && !bytes[1] && !bytes[2];
	int rate = got ? (int)bytes[3] : 0;
	fclose(f);
	if (rate <= 0)
		return 72;
	f = fopen("/sys/class/graphics/fb0/dynamic_bitclk", "r");
	if (!f)
		return 72;
	unsigned int bitclk = 0;
	int ok = fscanf(f, "%u", &bitclk) == 1;
	fclose(f);
	int found = ok ? q1_clock_rate(rate, bitclk) : 72;
	static int warned;
	if (found != rate && !warned) {
		warned = 1;
		fprintf(stderr, "quest1: WARNING: the device tree says %d Hz but the DSI bit clock is %u Hz, "
		                "not %u MHz within 1 %%: pacing at 72 Hz\n",
		        rate, bitclk, q1_expected_bitclk(rate) / 1000000);
	}
	return found;
}
