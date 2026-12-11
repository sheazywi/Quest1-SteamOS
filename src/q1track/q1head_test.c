// SPDX-License-Identifier: MIT
// Host test: gcc -O2 -ffunction-sections -Wl,--gc-sections q1head_test.c -lm -ldl -o /tmp/q1head_test
#define _GNU_SOURCE
#undef NDEBUG
#include <assert.h>
#include <time.h>
#include "q1track_shm.h"

static int64_t now = 3000000000LL;
static int test_clock(clockid_t clock, struct timespec *ts)
{
	assert(clock == CLOCK_MONOTONIC);
	ts->tv_sec = now / 1000000000;
	ts->tv_nsec = now % 1000000000;
	return 0;
}

#undef Q1TRACK_SHM_PATH
#define Q1TRACK_SHM_PATH "poses"
#define clock_gettime test_clock
// Keep the Android compatibility shim out of the host libc's symbol table.
#define pthread_cond_clockwait unused_android_cond_clockwait
#include "q1engines.c"

static void publish(float x, int version)
{
	struct q1track_shm m = {.magic = Q1TRACK_MAGIC, .version = version};
	m.head.valid = 1;
	m.head.orientation[3] = 1;
	m.head.position[0] = x;
	m.head.predicted_ns = m.head.sample_ns = now;
	int fd = open("new", O_CREAT | O_EXCL | O_WRONLY, 0600);
	assert(fd >= 0);
	assert(write(fd, &m, sizeof(m)) == sizeof(m));
	close(fd);
	assert(rename("new", Q1TRACK_SHM_PATH) == 0);
}

int main(void)
{
	char dir[] = "/tmp/q1head-XXXXXX";
	assert(mkdtemp(dir) && chdir(dir) == 0);
	uint8_t state[256] = {0};
	state[0] = state[0xa0] = 1;
	assert(!q1_head_state_valid(state, now));
	memcpy(state + 0x60, &now, sizeof(now));
	assert(q1_head_state_valid(state, now + 100000000));
	assert(!q1_head_state_valid(state, now + 100000001));
	assert(!q1_head_state_valid(state, now - 1));
	state[0xa0] = 0;
	assert(!q1_head_state_valid(state, now));

	publish(1, Q1TRACK_VERSION);
	assert(head_record(now).p[0] == 1);
	now += 150000000;
	assert(head_record(now).t_ns == -1);
	now += 1000000000;
	publish(2, Q1TRACK_VERSION);
	assert(head_record(now).p[0] == 2);
	now += 1000000000;
	publish(3, Q1TRACK_VERSION + 1);
	assert(head_record(now).t_ns == -1);
	assert(unlink(Q1TRACK_SHM_PATH) == 0);
	now += 1000000000;
	assert(head_record(now).t_ns == -1);
	assert(chdir("/") == 0 && rmdir(dir) == 0);
	puts("PASS head freshness and hand fallback remapping");
	return 0;
}
