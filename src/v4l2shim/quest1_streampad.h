// The buttons a Touch controller does not have, for the gamepad of a streamed PC game (quest1_streamovr.c).
//
// Touch has no D-pad, no Back and no second menu button (the right Oculus button is the headset's). Menu alone is
// Start; held, the right hand gives the rest: stick = D-pad, B = Back, A = Guide (the Steam button). Start is sent when
// Menu is let go within 700 ms, since only then is it known to be one; past that the press opens our panel (q1-panel).
// What was pressed with Menu held stays away from the game until it is let go. Test: test_streampad.c.
#pragma once
#include <string.h>

enum { PAD_A, PAD_B, PAD_START, PAD_BACK, PAD_GUIDE, PAD_UP, PAD_DOWN, PAD_LEFT, PAD_RIGHT, PAD_BUTTONS };
#define PAD_HOLD_MS 700	// q1-panel's long press
#define PAD_START_MS 80 // a press games polling at 30 Hz can't miss

struct pad_state {
	long long since, start_until;
	int menu, chord; // Menu held; used for something else than Start
	int a_off, b_off, stick_off;
	unsigned char out[PAD_BUTTONS];
};

static inline void pad_update(struct pad_state *p, int menu, int a, int b, float x, float y, long long now)
{
	const float ax = x < 0 ? -x : x, ay = y < 0 ? -y : y;
	if (menu && !p->menu) {
		p->since = now;
		p->chord = 0;
	}
	if (!menu && p->menu && !p->chord && now - p->since < PAD_HOLD_MS)
		p->start_until = now + PAD_START_MS;
	// a button already down when Menu is pressed keeps going to the game
	if (menu && !p->out[PAD_A])
		p->a_off = 1;
	if (menu && !p->out[PAD_B])
		p->b_off = 1;
	if (menu)
		p->stick_off = 1;
	memset(p->out, 0, sizeof(p->out));
	if (menu) {
		p->out[PAD_GUIDE] = a && p->a_off;
		p->out[PAD_BACK] = b && p->b_off;
		// the larger axis, the other too when it is close to it (a diagonal)
		p->out[PAD_LEFT] = x < -0.5f && ax > ay * 0.5f;
		p->out[PAD_RIGHT] = x > 0.5f && ax > ay * 0.5f;
		p->out[PAD_UP] = y > 0.5f && ay > ax * 0.5f;
		p->out[PAD_DOWN] = y < -0.5f && ay > ax * 0.5f;
		for (int i = PAD_BACK; i <= PAD_RIGHT; i++)
			p->chord |= p->out[i];
	} else {
		p->chord = 0;
		p->a_off = p->a_off && a;
		p->b_off = p->b_off && b;
		p->stick_off = p->stick_off && (ax > 0.2f || ay > 0.2f);
	}
	p->out[PAD_A] = a && !p->a_off;
	p->out[PAD_B] = b && !p->b_off;
	p->out[PAD_START] = now < p->start_until;
	p->menu = menu;
}
