#include "../../src/monado/src/xrt/compositor/main/quest1_refresh.h"
#include <assert.h>

int main(void)
{
	assert(q1_clock_rate(72, 638426880) == 72);
	assert(q1_clock_rate(72, 798033600) == 72);
	assert(q1_clock_rate(90, 638426880) == 72);
	assert(q1_clock_rate(90, 798033600) == 90);
	assert(q1_clock_rate(104, 638426880) == 72);
	assert(q1_clock_rate(104, 922172160) == 104);
	assert(q1_clock_rate(104, 798033600) == 72);
	assert(q1_clock_rate(104, 0) == 72);
	assert(q1_clock_rate(120, 1064044800) == 72);
	assert(q1_valid_period(1000000000 / 104));
	assert(!q1_valid_period(1000000000 / 120));
	assert(q1_valid_period(11111111));
	assert(q1_valid_period(13924000));
	assert(!q1_valid_period(10000000));
	assert(!q1_valid_period(11500000));
	assert(!q1_valid_period(27777778));
	printf("Startup rate %d Hz\n", q1_panel_rate());
	return 0;
}
