#pragma once
#include <stdint.h>
#include <stdio.h>

static inline int q1_valid_period(int64_t ns)
{
	return (ns >= 10800000 && ns <= 11400000) || (ns >= 12000000 && ns <= 16000000);
}

static inline int q1_clock_rate(unsigned int mode, unsigned int bitclk)
{
	return mode == 90 && bitclk >= 790000000 && bitclk <= 806000000 ? 90 : 72;
}

static inline int q1_panel_rate(void)
{
	FILE *f = fopen("/proc/device-tree/soc/qcom,mdss_mdp@c900000/qcom,mdss_dsi_sdc_lightman_video/"
	                "qcom,mdss-dsi-panel-framerate", "rb");
	if (!f)
		return 72;
	unsigned char bytes[4];
	int high = fread(bytes, 1, 4, f) == 4 && !bytes[0] && !bytes[1] && !bytes[2] && bytes[3] == 90;
	fclose(f);
	if (!high)
		return 72;
	f = fopen("/sys/class/graphics/fb0/dynamic_bitclk", "r");
	if (!f)
		return 72;
	unsigned int bitclk = 0;
	int ok = fscanf(f, "%u", &bitclk) == 1;
	fclose(f);
	static int warned;
	if ((!ok || q1_clock_rate(90, bitclk) != 90) && !warned) {
		warned = 1;
		fprintf(stderr, "quest1: WARNING: the device tree says 90 Hz but the DSI bit clock is %u Hz, "
		                "not 790-806 MHz: pacing at 72 Hz\n", bitclk);
	}
	return ok ? q1_clock_rate(90, bitclk) : 72;
}
