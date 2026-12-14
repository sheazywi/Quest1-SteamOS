// gcc -Wall -Wextra test_streampad.c -o t && ./t
#include "quest1_streampad.h"
#include <assert.h>
#include <stdio.h>

int main(void)
{
	struct pad_state p = {0};
	long long t = 1000;
#define STEP(m, a, b, x, y) pad_update(&p, m, a, b, x, y, t += 10)
	STEP(0, 1, 0, 0, 0);
	assert(p.out[PAD_A] && !p.out[PAD_START]);
	STEP(1, 1, 0, 0, 0); // A held before Menu stays the game's
	assert(p.out[PAD_A] && !p.out[PAD_GUIDE] && !p.out[PAD_START] && !p.chord);
	STEP(0, 0, 0, 0, 0); // a short press of Menu: Start, 80 ms
	assert(p.out[PAD_START]);
	for (int i = 0; i < 9; i++)
		STEP(0, 0, 0, 0, 0);
	assert(!p.out[PAD_START]);
	STEP(1, 0, 0, 0, 0);
	STEP(1, 0, 1, 0, 0); // Menu + B: Back, B itself never reaches the game
	assert(p.out[PAD_BACK] && !p.out[PAD_B] && p.chord);
	STEP(0, 0, 1, 0, 0);
	assert(!p.out[PAD_BACK] && !p.out[PAD_B] && !p.out[PAD_START]);
	STEP(0, 0, 0, 0, 0);
	STEP(0, 0, 1, 0, 0);
	assert(p.out[PAD_B]);
	STEP(0, 0, 0, 0, 0);
	STEP(1, 0, 0, 0.1f, 0.9f); // Menu + stick: D-pad
	assert(p.out[PAD_UP] && !p.out[PAD_RIGHT] && p.stick_off);
	STEP(1, 0, 0, 0.7f, -0.7f);
	assert(p.out[PAD_RIGHT] && p.out[PAD_DOWN] && !p.out[PAD_UP]);
	STEP(0, 0, 0, 0.7f, 0);
	assert(p.stick_off && !p.out[PAD_RIGHT] && !p.out[PAD_START]);
	STEP(0, 0, 0, 0, 0);
	assert(!p.stick_off);
	STEP(1, 0, 0, 0, 0); // long press: the panel's, no Start
	t += 800;
	STEP(0, 0, 0, 0, 0);
	assert(!p.out[PAD_START]);
	puts("ok");
}
