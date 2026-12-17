// Host regression test. Run from src/memtrim with glibc:
// gcc -O2 -o /tmp/q1-trim-test quest1_memtrim_test.c -ldl -pthread && /tmp/q1-trim-test
// Advance the production trim loop one interval per allocation phase.
#define _GNU_SOURCE
#include <fcntl.h>
#include <malloc.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <stdlib.h>

static int trims, pressure, tick;
static int mock_open(const char *path, int flags)
{
	if (strcmp(path, "/proc/meminfo"))
		return open(path, flags);
	int fds[2];
	if (pipe(fds))
		abort();
	int mb = pressure && tick >= 16 ? (tick % 2 ? 205 : 195) : 400;
	if (dprintf(fds[1], "MemAvailable:    %d kB\n", mb * 1024) < 0)
		abort();
	close(fds[1]);
	return fds[0];
}

static int counted_trim(size_t pad)
{
	trims++;
	return malloc_trim(pad);
}

static unsigned step(unsigned seconds);
#define sleep step
#define open mock_open
#define malloc_trim counted_trim
#include "quest1_memtrim.c"
#undef open
#undef malloc_trim
#undef sleep

static unsigned char *reserve(size_t mb)
{
	size_t bytes = mb << 20;
	unsigned char *p = malloc(bytes);
	if (!p)
		abort();
	for (size_t i = 0; i < bytes; i += 4096)
		((volatile unsigned char *)p)[i] = 0x55;
	return p;
}

static unsigned step(unsigned seconds)
{
	static unsigned char *page, *guard;
	static long before, after, reused;
	tick += seconds;
	int released = pressure ? 17 : 31;
	if (tick > 16 && tick < released && trims != 1)
		exit(5);
	if (tick != 1 && tick != 16 && (tick < released || (tick - released) % 15 != 0))
		return 0;
	static int phase;
	switch (++phase) {
	case 1: {
		unsigned char *startup = reserve(40);
		page = reserve(64);
		guard = reserve(40); // keep RSS above the threshold even at idle
		free(startup);
		break;
	}
	case 2:
		before = rss_mb();
		free(page); // the UI closes without any further RSS growth
		break;
	case 3:
		after = rss_mb();
		printf("simulated seconds to reclaim: %d\n", tick - 16);
		break;
	case 4:
		printf("after startup: %ld MiB, after close: %ld MiB, idle: %ld MiB\n", before, after, rss_mb());
		if (trims != 2 || before - after < 60)
			exit(1);
		page = reserve(8);
		free(page);
		break;
	case 5:
		if (trims != 2)
			exit(2); // small allocations must not cause a trim
		page = reserve(64);
		reused = rss_mb();
		free(page);
		break;
	case 6:
		printf("reused: %ld MiB, released: %ld MiB, total trims: %d\n", reused, rss_mb(), trims);
		if (trims != 3 || reused - rss_mb() < 60)
			exit(3);
		for (size_t i = 0; i < (40U << 20); i += 4096)
			if (guard[i] != 0x55)
				exit(4);
		exit(0);
	}
	return 0;
}

int main(int argc, char **argv)
{
	pressure = argc == 2 && !strcmp(argv[1], "pressure");
	mallopt(M_MMAP_MAX, 0);
	mallopt(M_TRIM_THRESHOLD, -1);
	trimmer(NULL);
}
